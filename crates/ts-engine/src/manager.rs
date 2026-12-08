//! The set of collections: load from the store, create, look up (with aliases), list and drop
//! (v31 `CollectionManager`, src/collection_manager.cpp).

use crate::collection::Collection;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use ts_schema::collection::validate_create_request;
use ts_schema::{ApiError, ApiResult, CollectionSchema, SchemaContext};
use ts_store::{Batch, Store, keys};

/// v31 `CollectionManager::REFERENCED_INS`.
pub const REFERENCED_INS: &str = "$REFERENCED_INS";

/// v31 sends the writes the server makes on its own (analytics counters, conversation history, expired
/// conversations) to `get_leader_url()` as requests with the bootstrap key, so they go through raft like any
/// write. In a cluster the server sets this; alone, the manager writes directly.
pub trait InternalWrites: Send + Sync {
    /// A write request to the leader (`path_and_query` encoded): its status and body.
    fn send(&self, method: &str, path_and_query: &str, body: &[u8]) -> (u16, String);
    fn is_leader(&self) -> bool;
}

/// Percent-encoding of a path segment or query value (RFC 3986 unreserved characters kept).
pub fn url_encode(s: &str) -> String {
    ts_json::encode::percent(s, ts_json::encode::unreserved, false)
}

pub struct CollectionManager {
    store: Arc<Store>,
    collections: RwLock<HashMap<String, Arc<Collection>>>,
    symlinks: RwLock<HashMap<String, String>>,
    /// v31 `preset_configs` (`$PS_<name>`): search presets by name.
    presets: RwLock<std::collections::BTreeMap<String, Value>>,
    /// v31 `StopwordsManager::stopword_configs` (`$SW_<name>`).
    stopwords: RwLock<std::collections::BTreeMap<String, crate::stopwords::StopwordSet>>,
    /// v31 `SynonymIndexManager` (`$SI_<name>`, `$NCY_<name>_<id>`).
    synonyms: crate::synonyms::SynonymSets,
    /// v31 `CurationIndexManager` (`$OISET_<name>`, `$OI_<name>_<id>`).
    curations: crate::curation::CurationSets,
    /// v31 `StemmerManager`'s stemming dictionaries (`$SD_<name>`).
    stemming: Arc<crate::stemming::StemDictionaries>,
    /// v31 `AnalyticsManager` (`$NAR_<name>` rules).
    analytics: Arc<crate::analytics::Analytics>,
    /// v31 `NaturalLanguageSearchModelManager`.
    nl_search: Arc<crate::nl_search::NlSearch>,
    /// v31 `ConversationModelManager` and `ConversationManager`.
    conversations: Arc<crate::conversation::Conversations>,
    /// v31 `HttpProxy`: `/proxy` and the remote model calls share it (and its cache).
    proxy: RwLock<Arc<crate::http_proxy::Proxy>>,
    /// In a cluster: where the writes the server makes on its own go (the leader).
    internal_writes: RwLock<Option<Arc<dyn InternalWrites>>>,
    /// The search limits of v31's `Config`.
    limits: RwLock<crate::limits::Limits>,
    next_collection_id: Mutex<u32>,
    embedders: crate::embedders::Embedders,
    /// v31 `PersonalizationModelManager`.
    personalization: crate::personalization::PersonalizationModels,
    /// v31 `VQModelManager`.
    voice: ts_embed::voice::VoiceModels,
    /// Where vector fields keep their f32 vectors (`<data-dir>/vectors/<collection id>/`).
    vectors_dir: Option<std::path::PathBuf>,
    /// Where index snapshots go (`<data-dir>/index/<collection id>.idx`).
    index_dir: Option<std::path::PathBuf>,
    data_dir: Option<PathBuf>,
    /// An on-demand snapshot (`POST /operations/snapshot`) is running.
    on_demand: AtomicBool,
}

/// What [`CollectionManager::checkpoint_into`] linked: the collections whose index snapshots went in, each with
/// its vector slots held until [`CollectionManager::copy_vectors`] has copied their f32 files (or this drops).
pub struct Checkpoint {
    linked: Vec<crate::collection::VectorSlotsHeld>,
}

/// Why `POST /operations/snapshot` did not snapshot.
#[derive(Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// v31: 409 "Another snapshot is in progress."
    InProgress,
    /// The snapshot path cannot take a snapshot (not in v31, which copies over whatever is there).
    BadPath(String),
    /// v31: 500 `{"success": false, "error": …}`.
    Failed(String),
}

/// Changes after which a collection's index is snapshotted again, whatever its size: a restart replays at most about
/// that many (plus a minute's writes), and searches wait for the replay. A share of the documents (2%) let a 9M-document
/// collection go to 180,000 changes: 122 s of replay at 0.7 ms a change.
const SNAPSHOT_CHANGES: u64 = 20_000;

/// Heap bytes of sealed segments not in files that start an index snapshot (which writes them out and maps them).
const UNFILED_SNAPSHOT_BYTES: usize = 256 << 20;

/// Whether a collection's index is due a snapshot: something changed since its last one (`changes`, `age` since it
/// was cut, None without one) and either `interval` passed (v31 `snapshot-interval-seconds`: its raft snapshot timer,
/// raft_server.cpp:1261, bounds a restart's log replay to that), it has none yet, or the changes reached
/// `SNAPSHOT_CHANGES`; or merges left `unfiled` bytes of sealed segments in the heap (a background merge's output
/// stays there until a snapshot writes it, changes or not).
fn snapshot_due(changes: u64, age: Option<std::time::Duration>, unfiled: usize, interval: std::time::Duration) -> bool {
    unfiled >= UNFILED_SNAPSHOT_BYTES
        || changes > 0 && (changes >= SNAPSHOT_CHANGES || age.is_none_or(|a| a >= interval))
}

struct Ctx<'a>(&'a CollectionManager);

impl SchemaContext for Ctx<'_> {
    fn resolve_symlink(&self, name: &str) -> Option<String> {
        self.0.symlinks.read().expect("symlinks").get(name).cloned()
    }
    fn synonym_set_exists(&self, name: &str) -> bool {
        self.0.synonyms.exists(name)
    }
    fn curation_set_exists(&self, name: &str) -> bool {
        self.0.curations.exists(name)
    }
    /// v31 `EmbedderManager::validate_and_init_model`: a local model's dimensions are the model's own, a
    /// remote model is called once for them; a personalization field's model is not one of these
    /// (embedder_manager.cpp:17), its dimensions stay.
    fn init_embed_model(&self, model_config: &Value, num_dim: usize) -> ApiResult<usize> {
        if model_config.get("personalization_type").is_some() {
            return Ok(num_dim);
        }
        self.0.embedders.init_model(model_config, num_dim, &self.0.proxy())
    }
    /// v31 `init_collection` (collection_manager.cpp:247): a stored remote field with its dimensions is not
    /// called again; it is sent `dimensions` only when they were asked of the model (typesense#3123).
    fn load_embed_model(&self, model_config: &Value, num_dim: usize, custom_dims: bool) -> ApiResult<usize> {
        let name = model_config.get("model_name").and_then(Value::as_str).unwrap_or("");
        if num_dim > 0 && ts_embed::models::is_remote(name) {
            self.0.embedders.init_remote_without_validation(model_config, num_dim, custom_dims)?;
            return Ok(num_dim);
        }
        self.init_embed_model(model_config, num_dim)
    }
    fn validate_personalization_model(&self, model_config: &Value, _num_dim: usize) -> ApiResult<usize> {
        self.0.personalization.validate_config(model_config)
    }
    /// v31 `VQModelManager::validate_and_init_model`.
    fn init_voice_query_model(&self, model_name: &str) -> ApiResult<()> {
        self.0.init_voice_model(model_name)
    }
}

impl CollectionManager {
    /// Opens the store and loads every collection (v31 `CollectionManager::load`). With a data dir, local
    /// embedding models live in `<data-dir>/models` (as in v31) and vector fields keep their f32 vectors in
    /// `<data-dir>/vectors`; without one, both stay in memory.
    pub fn open(store: Arc<Store>, data_dir: Option<&std::path::Path>) -> Result<Self> {
        let m = Self::new(store, data_dir)?;
        m.load_collections()?;
        Ok(m)
    }

    /// The manager with its aliases but no collection yet (`load_collections` loads them; the server
    /// answers meanwhile, as v31 does while it loads).
    pub fn new(store: Arc<Store>, data_dir: Option<&std::path::Path>) -> Result<Self> {
        let next_id = store.get_string(keys::NEXT_COLLECTION_ID_KEY)?.and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let m = CollectionManager {
            store: store.clone(),
            collections: RwLock::new(HashMap::new()),
            symlinks: RwLock::new(HashMap::new()),
            presets: RwLock::new(std::collections::BTreeMap::new()),
            stopwords: RwLock::new(std::collections::BTreeMap::new()),
            synonyms: crate::synonyms::SynonymSets::new(Some(store.clone())),
            curations: crate::curation::CurationSets::new(Some(store.clone())),
            // v31 loads them before the collections (collection_manager.cpp:670).
            stemming: Arc::new(
                crate::stemming::StemDictionaries::open(store.clone()).map_err(|e| anyhow::anyhow!(e.message))?,
            ),
            analytics: Arc::new(crate::analytics::Analytics::new(Some(store.clone()))),
            nl_search: Arc::new(crate::nl_search::NlSearch::new()),
            conversations: Arc::new(crate::conversation::Conversations::new()),
            proxy: RwLock::new(Arc::new(crate::http_proxy::Proxy::new("", 1000, false))),
            internal_writes: RwLock::new(None),
            limits: RwLock::new(crate::limits::Limits::default()),
            next_collection_id: Mutex::new(next_id),
            embedders: data_dir.map_or_default(|d| crate::embedders::Embedders::new(d.join("models"))),
            personalization: crate::personalization::PersonalizationModels::new(Some(store.clone())),
            voice: ts_embed::voice::VoiceModels::default(),
            vectors_dir: data_dir.map(|d| d.join("vectors")),
            index_dir: data_dir.map(|d| d.join("index")),
            data_dir: data_dir.map(Path::to_path_buf),
            on_demand: AtomicBool::new(false),
        };
        for kv in store.scan_prefix(format!("{}_", keys::SYMLINK_PREFIX)) {
            let (k, v) = kv?;
            let name = String::from_utf8_lossy(&k[keys::SYMLINK_PREFIX.len() + 1..]).into_owned();
            m.symlinks.write().expect("symlinks").insert(name, String::from_utf8_lossy(&v).into_owned());
        }
        // v31 `CollectionManager::load` (collection_manager.cpp:762): presets whose value is an object.
        for kv in store.scan_prefix(format!("{}_", keys::PRESET_PREFIX)) {
            let (k, v) = kv?;
            let name = String::from_utf8_lossy(&k[keys::PRESET_PREFIX.len() + 1..]).into_owned();
            match serde_json::from_slice::<Value>(&v) {
                Ok(v @ Value::Object(_)) => {
                    m.presets.write().expect("presets").insert(name, v);
                }
                _ => eprintln!("Invalid value for preset {name}"),
            }
        }
        // v31 (collection_manager.cpp:783): stopword sets, through `upsert_stopword` without the store write.
        for kv in store.scan_prefix(format!("{}_", crate::stopwords::PREFIX)) {
            let (k, v) = kv?;
            let name = String::from_utf8_lossy(&k[crate::stopwords::PREFIX.len() + 1..]).into_owned();
            match serde_json::from_slice::<Value>(&v)
                .ok()
                .filter(Value::is_object)
                .map(|b| crate::stopwords::StopwordSet::parse(&name, &b))
            {
                Some(Ok(set)) => {
                    m.stopwords.write().expect("stopwords").insert(name, set);
                }
                _ => eprintln!("Invalid value for stopword set {name}"),
            }
        }
        // v31 (collection_manager.cpp:689): the synonym and curation sets.
        m.curations.set_stemming(m.stemming.clone());
        m.synonyms.load()?;
        m.curations.load()?;
        // v31 (collection_manager.cpp:696): the natural-language search models, without calling them.
        m.nl_search.init(store);
        // v31 `PersonalizationModelManager::init` (raft_server.cpp:725), before the collections whose fields
        // embed with them.
        m.personalization.load(m.embedders.models_dir().as_deref());
        Ok(m)
    }

    /// v31 `CollectionManager::do_search` (collection_manager.cpp:3277) up to `Collection::search`: the scoped
    /// key's parameters, the preset, the collection (by name or alias), then the search.
    pub fn do_search(
        &self,
        mut params: std::collections::BTreeMap<String, String>,
        embedded: &serde_json::Map<String, Value>,
    ) -> ApiResult<Value> {
        let mut policy = self.prepare_search_params(&mut params, embedded)?;
        self.do_search_prepared(&params, embedded, &mut policy)
    }

    /// v31 `do_search` on the caller's `req_params`, left as v31 leaves them: the scoped key's and the preset's
    /// params applied, and the `q`, `facet_query` and `sort_by` that `collection_search_args_t::init` reads with
    /// `operator[]` (collection.cpp:9726, 10026, 10040) there, empty, once the search got that far (past the
    /// stopword set and collection lookups). The natural-language search reports them (`augmented_params`).
    pub fn do_search_in_place(
        &self,
        params: &mut std::collections::BTreeMap<String, String>,
        embedded: &serde_json::Map<String, Value>,
    ) -> ApiResult<Value> {
        let mut policy = self.prepare_search_params(params, embedded)?;
        let r = self.do_search_prepared(params, embedded, &mut policy);
        let before_init = r.as_ref().is_err_and(|e| {
            e.code == 404
                && (e.message == "Collection not found" || e.message.starts_with("Could not find the stopword set"))
        });
        if !before_init {
            for k in ["q", "facet_query", "sort_by"] {
                params.entry(k.to_string()).or_default();
            }
        }
        r
    }

    /// The first part of v31 `do_search`, which rewrites the caller's `req_params`: under an API key's join
    /// policy the caller's parameters checked against it (collection_manager.cpp:3294), then the scoped key's
    /// embedded parameters (its `filter_by` ANDed), the preset, the scoped filter over curated hits. Returns
    /// the join-policy state the search goes on with.
    pub fn prepare_search_params(
        &self,
        params: &mut std::collections::BTreeMap<String, String>,
        embedded: &serde_json::Map<String, Value>,
    ) -> ApiResult<crate::join_policy::SearchPolicy> {
        use ts_query::params::{
            AUTH_JOIN_POLICY_PARAM, AUTH_RESOLVED_COLLECTION_PARAM, apply_embedded_params, apply_preset_into,
            enforce_scoped_filter_for_curated_hits,
        };
        let mut policy = crate::join_policy::SearchPolicy::default();
        if embedded.contains_key(AUTH_JOIN_POLICY_PARAM) {
            let name = match embedded.get(AUTH_RESOLVED_COLLECTION_PARAM) {
                Some(Value::String(s)) => s.clone(),
                _ => params.get("collection").cloned().unwrap_or_default(),
            };
            if let Some(c) = self.get(&name) {
                crate::join_policy::enforce_for_params(embedded, &c, params, &mut policy.ctx, self)?;
            }
        }
        apply_embedded_params(embedded, params)?;
        apply_preset_into(params, |name| self.presets().get(name).cloned(), Some(&mut policy.preset_params))?;
        enforce_scoped_filter_for_curated_hits(embedded, params);
        Ok(policy)
    }

    /// The search of v31 `do_search` once `prepare_search_params` ran; with search analytics, the search
    /// queued for the capturing rules (collection_manager.cpp:3361).
    pub fn do_search_prepared(
        &self,
        params: &std::collections::BTreeMap<String, String>,
        embedded: &serde_json::Map<String, Value>,
        policy: &mut crate::join_policy::SearchPolicy,
    ) -> ApiResult<Value> {
        let name = params.get("collection").cloned().unwrap_or_default();
        let Some(c) = self.get(&name) else {
            return Err(ApiError::not_found("Collection not found"));
        };
        let (result, args) = crate::search::do_search_args_policy(&c, params, self, Some((embedded, policy)))?;
        let limits = *self.limits.read().expect("limits");
        if limits.search_analytics
            && args.enable_analytics
            && let Some(found) = result.get("found").and_then(Value::as_u64)
        {
            let q = crate::limits::truncate_chars(&args.raw_query, limits.max_query_len);
            let mut ev = crate::analytics::InternalEvent {
                type_: crate::analytics::LOG,
                collection: name,
                q: crate::analytics::normalize_query(q),
                expanded_q: String::new(),
                user_id: params.get("x-typesense-user-id").cloned().unwrap_or_default(),
                filter_by: args.filter_query.clone(),
                analytics_tag: args.analytics_tag.clone(),
            };
            if found != 0 {
                let first_q = result.pointer("/request_params/first_q").and_then(Value::as_str).unwrap_or("");
                ev.expanded_q = crate::analytics::normalize_query(first_q);
                self.analytics.add_internal_event(&ev);
                ev.type_ = crate::analytics::POPULAR_QUERIES;
            } else {
                // No hits, so no expanded query: the query itself (a no-hits rule with `expand_query` recorded an
                // empty one: typesense#3122).
                ev.expanded_q = ev.q.clone();
                self.analytics.add_internal_event(&ev);
                ev.type_ = crate::analytics::NOHITS_QUERIES;
            }
            self.analytics.add_internal_event(&ev);
        }
        Ok(result)
    }

    /// v31 `ConversationModelManager` / `ConversationManager`.
    pub fn conversations(&self) -> &Arc<crate::conversation::Conversations> {
        &self.conversations
    }

    /// The server's `HttpProxy` (the remote model calls go through it).
    pub fn proxy(&self) -> Arc<crate::http_proxy::Proxy> {
        self.proxy.read().expect("proxy").clone()
    }

    pub fn set_proxy(&self, proxy: Arc<crate::http_proxy::Proxy>) {
        *self.proxy.write().expect("proxy") = proxy;
    }

    /// In a cluster, the writes the server makes on its own go through the leader (see [`InternalWrites`]).
    pub fn set_internal_writes(&self, w: Arc<dyn InternalWrites>) {
        *self.internal_writes.write().expect("internal writes") = Some(w);
    }

    pub fn internal_writes(&self) -> Option<Arc<dyn InternalWrites>> {
        self.internal_writes.read().expect("internal writes").clone()
    }

    /// v31 `NaturalLanguageSearchModelManager`.
    pub fn nl_search(&self) -> &Arc<crate::nl_search::NlSearch> {
        &self.nl_search
    }

    /// v31 `AnalyticsManager`.
    pub fn analytics(&self) -> &Arc<crate::analytics::Analytics> {
        &self.analytics
    }

    /// v31 `persist_analytics_db_events` + `persist_db_events` (analytics_manager.cpp:11, 125): the logged
    /// events into the events store, the document counters into their collections (`update`), the query
    /// counters (`emplace`, then the destination cut to the rule's `limit` by `count`). A scheduled flush with
    /// more than 4 rules spreads the writes over the flush interval (`pause` between them).
    pub fn persist_analytics(&self, pause: &dyn Fn(usize)) {
        let work = self.analytics.take_flush_work();
        let writes = self.internal_writes();
        for payload in &work.log_payloads {
            // In a cluster the events go through the leader to every node's events store (v31 posts them to
            // the leader's `/analytics/aggregate_events`).
            if let Some(w) = &writes {
                let (status, res) =
                    w.send("POST", "/analytics/aggregate_events", ts_json::to_string(payload).as_bytes());
                if status != 200 {
                    eprintln!("Error while sending  log events to leader. Status code: {status}, response: {res}");
                }
            } else if !self.analytics.write_to_db(payload) {
                eprintln!("Error while sending log events to the analytics store.");
            }
        }
        let import = |collection: &str, lines: &[String], operation: crate::IndexOperation| {
            if let Some(w) = &writes {
                let action = if operation == crate::IndexOperation::Update { "update" } else { "emplace" };
                let path = format!("/collections/{}/documents/import?action={action}", url_encode(collection));
                let (status, res) = w.send("POST", &path, lines.join("\n").as_bytes());
                if status != 200 {
                    eprintln!(
                        "Error while sending update_counter_events to leader. Collection: {collection}, operation: {action}Status code: {status}, response: {res}"
                    );
                }
                return;
            }
            let Some(c) = self.get(collection) else {
                eprintln!("Error while sending update_counter_events: collection {collection} not found.");
                return;
            };
            let mut lines = lines.to_vec();
            let opts = crate::ImportOptions::new(operation);
            c.add_many(&mut lines, "", &opts, self);
        };
        let n = work.doc_counters.len() + work.search_counters.len();
        for (collection, lines) in &work.doc_counters {
            import(collection, lines, crate::IndexOperation::Update);
            pause(n);
        }
        for (collection, lines, limit) in &work.search_counters {
            import(collection, lines, crate::IndexOperation::Emplace);
            if let Some(w) = &writes {
                let path = format!(
                    "/collections/{}/documents?top_k_by={}",
                    url_encode(collection),
                    url_encode(&format!("count:{limit}"))
                );
                let (status, res) = w.send("DELETE", &path, b"");
                if status != 200 {
                    eprintln!(
                        "Error while limit_to_top_k for collection: {collection}Status code: {status}, response: {res}"
                    );
                }
            } else if let Some(c) = self.get(collection)
                && let Err(e) = c.truncate_after_top_k("count", *limit as usize, self)
            {
                eprintln!("Error while limit_to_top_k for collection: {collection}: {}", e.message);
            }
            pause(n);
        }
        let _ = work.num_rules;
    }

    /// Sets the search limits (v31 `Config` setters).
    pub fn set_limits(&self, limits: crate::limits::Limits) {
        *self.limits.write().expect("limits") = limits;
    }

    /// The curation sets (v31 `CurationIndexManager`).
    pub fn curation_sets(&self) -> &crate::curation::CurationSets {
        &self.curations
    }

    /// v31 `update_collection_curation_sets`.
    pub fn update_collection_curation_sets(
        &self,
        collection: &str,
        sets: Vec<String>,
        is_live_req: bool,
    ) -> ApiResult<()> {
        let Some(c) = self.get(collection) else {
            return Err(ApiError::bad_request("failed to get collection."));
        };
        if is_live_req {
            for n in &sets {
                if !self.curations.exists(n) {
                    return Err(ApiError::not_found(format!("Curation set `{n}` not found.")));
                }
            }
        }
        c.set_curation_sets(sets);
        Ok(())
    }

    /// What schema parsing needs from this server (models, sets, aliases): v31's singletons.
    pub fn schema_context(&self) -> impl SchemaContext + '_ {
        Ctx(self)
    }

    /// v31 `update_collection_metadata` (collection_manager.cpp:4519).
    pub fn update_collection_metadata(&self, collection: &str, metadata: Value) -> ApiResult<()> {
        let Some(c) = self.get(collection) else {
            return Err(ApiError::bad_request("failed to get collection."));
        };
        c.set_metadata(metadata)
    }

    /// v31 `Collection::alter` through the manager (its schema context and the other collections).
    pub fn alter_collection(&self, collection: &str, payload: &mut Value) -> ApiResult<()> {
        let Some(c) = self.get(collection) else {
            return Err(ApiError::not_found("Collection not found"));
        };
        let r = c.alter(payload, &Ctx(self), self);
        self.persist_referenced_ins();
        // The index as altered is written out before the answer: an alter that rebuilds a field without changing its
        // definition (drop and add it again, to index it anew) leaves the schema's fingerprint as it was, so the
        // snapshot from before would still load at the next start and bring the old field back; one that changes
        // the schema would make the next start rebuild the whole collection from the store. (A change of `metadata`
        // or of the synonym and curation sets is outside the index and its fingerprint: no snapshot needed.)
        if r.is_ok() {
            self.snapshot_collection(&c);
        }
        r
    }

    /// The stemming dictionaries (v31 `StemmerManager`).
    pub fn stemming(&self) -> &Arc<crate::stemming::StemDictionaries> {
        &self.stemming
    }

    /// The synonym sets (v31 `SynonymIndexManager`).
    pub fn synonym_sets(&self) -> &crate::synonyms::SynonymSets {
        &self.synonyms
    }

    /// v31 `update_collection_synonym_sets`: a live request checks that every set exists.
    pub fn update_collection_synonym_sets(
        &self,
        collection: &str,
        sets: Vec<String>,
        is_live_req: bool,
    ) -> ApiResult<()> {
        let Some(c) = self.get(collection) else {
            return Err(ApiError::bad_request("failed to get collection."));
        };
        if is_live_req {
            for n in &sets {
                if !self.synonyms.exists(n) {
                    return Err(ApiError::not_found(format!("Synonym set `{n}` not found.")));
                }
            }
        }
        c.set_synonym_sets(sets);
        Ok(())
    }

    /// The stopword sets (v31 lists them in hash order; here by name).
    pub fn stopword_sets(&self) -> Vec<crate::stopwords::StopwordSet> {
        self.stopwords.read().expect("stopwords").values().cloned().collect()
    }

    /// v31 `get_stopword`: 404 "Stopword `name` not found." when there is none.
    pub fn stopword_set(&self, name: &str) -> ApiResult<crate::stopwords::StopwordSet> {
        self.stopwords
            .read()
            .expect("stopwords")
            .get(name)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("Stopword `{name}` not found.")))
    }

    /// v31 `upsert_stopword`: the body is checked and stored as sent.
    pub fn upsert_stopword_set(&self, name: &str, body: &Value) -> ApiResult<()> {
        let set = crate::stopwords::StopwordSet::parse(name, body)?;
        let mut sets = self.stopwords.write().expect("stopwords");
        self.store
            .insert(crate::stopwords::key(name), ts_json::to_string(body))
            .map_err(|_| ApiError::new(500, "Unable to insert into store."))?;
        sets.insert(name.to_string(), set);
        Ok(())
    }

    /// v31 `delete_stopword`.
    pub fn delete_stopword_set(&self, name: &str) -> ApiResult<()> {
        let mut sets = self.stopwords.write().expect("stopwords");
        if !sets.contains_key(name) {
            return Err(ApiError::not_found(format!("Stopword `{name}` not found.")));
        }
        sets.remove(name);
        self.store
            .remove(crate::stopwords::key(name))
            .map_err(|_| ApiError::new(500, "Unable to delete from store."))?;
        Ok(())
    }

    /// The presets (v31 lists them in hash order; here by name).
    pub fn presets(&self) -> std::sync::RwLockReadGuard<'_, std::collections::BTreeMap<String, Value>> {
        self.presets.read().expect("presets")
    }

    /// v31 `upsert_preset`. Deviation: the value must be an object (v31 stores anything, then drops a
    /// non-object at the next start, and searches cannot use one).
    pub fn upsert_preset(&self, name: &str, value: Value) -> ApiResult<()> {
        if !value.is_object() {
            return Err(ApiError::bad_request("Parameter `value` must be an object."));
        }
        let mut presets = self.presets.write().expect("presets");
        self.store
            .insert(keys::preset_key(name), ts_json::to_string(&value))
            .map_err(|_| ApiError::new(500, "Unable to insert into store."))?;
        presets.insert(name.to_string(), value);
        Ok(())
    }

    /// v31 `delete_preset`: the removed value, 404 "Not found." when there is none.
    pub fn delete_preset(&self, name: &str) -> ApiResult<Value> {
        let mut presets = self.presets.write().expect("presets");
        if !presets.contains_key(name) {
            return Err(ApiError::not_found("Not found."));
        }
        self.store.remove(keys::preset_key(name)).map_err(|_| ApiError::new(500, "Unable to delete from store."))?;
        Ok(presets.remove(name).unwrap_or(Value::Null))
    }

    /// The aliases (v31 lists them in hash order; here by name).
    pub fn symlinks(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> =
            self.symlinks.read().expect("symlinks").iter().map(|(a, c)| (a.clone(), c.clone())).collect();
        all.sort();
        all
    }

    /// v31 `resolve_symlink`: the collection an alias names.
    pub fn resolve_symlink(&self, name: &str) -> Option<String> {
        self.symlinks.read().expect("symlinks").get(name).cloned()
    }

    /// v31 `upsert_symlink` (collection_manager.cpp:1337): an alias may not take a collection's name; the
    /// collection it names need not exist. When it does, the reference fields naming the alias are checked
    /// against it (`validate_deferred_references_for_symlink`, `resolve_deferred_references_for_symlink`,
    /// `rebind_references_for_symlink_target_swap`) and their async helpers backfilled; a failure puts the alias
    /// back as it was.
    pub fn upsert_symlink(&self, name: &str, collection: &str) -> ApiResult<()> {
        if self.collections.read().expect("collections").contains_key(name) {
            return Err(ApiError::new(500, format!("Name `{name}` conflicts with an existing collection name.")));
        }
        let target = self.get(collection);
        if let Some(t) = &target {
            self.check_alias_mutual_references(name, t)?;
        }
        let previous = {
            let mut symlinks = self.symlinks.write().expect("symlinks");
            self.store
                .insert(keys::symlink_key(name), collection)
                .map_err(|_| ApiError::new(500, "Unable to insert into store."))?;
            symlinks.insert(name.to_string(), collection.to_string())
        };
        let Some(target) = target else {
            self.persist_referenced_ins();
            return Ok(());
        };
        if let Err(e) = self.bind_references_to(&target, &[name.to_string()], true) {
            let mut symlinks = self.symlinks.write().expect("symlinks");
            match previous {
                Some(p) => {
                    let _ = self.store.insert(keys::symlink_key(name), &p);
                    symlinks.insert(name.to_string(), p);
                }
                None => {
                    let _ = self.store.remove(keys::symlink_key(name));
                    symlinks.remove(name);
                }
            }
            return Err(e);
        }
        self.persist_referenced_ins();
        Ok(())
    }

    /// v31 `CollectionManager::REFERENCED_INS`.
    pub const REFERENCED_INS: &'static str = REFERENCED_INS;

    /// v31 `CollectionManager::NEXT_COLLECTION_ID_KEY`.
    pub const NEXT_COLLECTION_ID_KEY: &'static str = keys::NEXT_COLLECTION_ID_KEY;

    /// v31 `get_preset_key(name)`.
    pub fn get_preset_key(name: impl AsRef<str>) -> String {
        keys::preset_key(name.as_ref())
    }

    /// v31 `get_symlink_key(name)`: `$SL_<name>`.
    pub fn get_symlink_key(name: impl AsRef<str>) -> String {
        keys::symlink_key(name.as_ref())
    }

    /// v31 `_populate_referenced_ins(collection_meta_jsons, referenced_ins)` (collection_manager.cpp:506): the
    /// references among stored collection metas, each referenced field as its collection's meta has it.
    pub fn populate_referenced_ins(
        metas: &[Value],
    ) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, Value>> {
        use ts_schema::parse::field_to_json_field;
        let fields_of = |name: &str| -> Option<&Vec<Value>> {
            metas
                .iter()
                .find(|m| m.get("name").and_then(Value::as_str) == Some(name))
                .and_then(|m| m.get("fields"))
                .and_then(Value::as_array)
        };
        let mut out: std::collections::BTreeMap<String, std::collections::BTreeMap<String, Value>> = Default::default();
        for meta in metas {
            let name = meta.get("name").and_then(Value::as_str).unwrap_or_default();
            for f in meta.get("fields").and_then(Value::as_array).into_iter().flatten() {
                let Some((coll, field)) = f.get("reference").and_then(Value::as_str).and_then(|r| r.split_once('.'))
                else {
                    continue;
                };
                let referenced_field = fields_of(coll)
                    .and_then(|fs| fs.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(field)))
                    .map_or_else(
                        || field_to_json_field(&ts_schema::Field::new("", "", false)),
                        |x| field_to_json_field(&ts_schema::parse::field_from_json(x)),
                    );
                let is_array = f.get("type").and_then(Value::as_str).is_some_and(|t| t.ends_with("[]"));
                out.entry(coll.to_string()).or_default().entry(name.to_string()).or_insert_with(|| {
                    json!({
                        "collection": name,
                        "field": f.get("name").cloned().unwrap_or(Value::Null),
                        "is_async": f.get("async_reference").and_then(Value::as_bool).unwrap_or(false),
                        "is_array": is_array,
                        "referenced_field_name": field,
                        "referenced_field": referenced_field,
                    })
                });
            }
        }
        out
    }

    /// v31 `referenced_ins`: referenced collection → referencing collection → the reference
    /// (`reference_info_t::to_json`). A reference to a collection not created yet is kept under the name it was
    /// written with; a collection's first reference to a collection is the one kept (v31's map is keyed by the
    /// referencing collection).
    ///
    /// Deviation: v31 keys such a reference by its history (moved to the alias's target when the alias is
    /// created or moved after the reference, even to a collection that does not exist yet); here it stays
    /// under the alias until the target exists.
    pub fn referenced_ins(&self) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, Value>> {
        use ts_schema::parse::field_to_json_field;
        let mut out: std::collections::BTreeMap<String, std::collections::BTreeMap<String, Value>> = Default::default();
        for c in self.list() {
            let st = c.state();
            for f in st.search_fields.iter().filter(|f| !f.reference.is_empty()) {
                let Some((coll, field)) = f.reference.split_once('.') else { continue };
                let target = self.get(coll);
                let referenced_field = match &target {
                    Some(t) if field == "id" => {
                        field_to_json_field(&ts_schema::Field::new("id", ts_schema::field::types::STRING, false))
                    }
                    Some(t) => t.state().search_field(field).map_or_else(
                        || field_to_json_field(&ts_schema::Field::new("", "", false)),
                        field_to_json_field,
                    ),
                    None => field_to_json_field(&ts_schema::Field::new("", "", false)),
                };
                let key = target.map_or_else(|| coll.to_string(), |t| t.name());
                out.entry(key).or_default().entry(c.name()).or_insert_with(|| {
                    json!({
                        "collection": c.name(),
                        "field": f.name,
                        "is_async": f.is_async_reference,
                        "is_array": f.is_array(),
                        "referenced_field_name": field,
                        "referenced_field": referenced_field,
                    })
                });
            }
        }
        out
    }

    /// v31 `persist_referenced_ins`: the `$REFERENCED_INS` key (`[{"referenced_coll_name", "referenced_infos"}]`),
    /// written when it changed. The engine reads references from the schemas; the key keeps the store as v31
    /// lays it out (a v31 server opening this data dir reads it).
    pub fn persist_referenced_ins(&self) {
        let arr: Vec<Value> = self
            .referenced_ins()
            .into_iter()
            .map(|(k, infos)| json!({"referenced_coll_name": k, "referenced_infos": infos.into_values().collect::<Vec<_>>()}))
            .collect();
        let s = ts_json::to_string(&Value::Array(arr));
        if self.store.get(REFERENCED_INS).ok().flatten().as_deref() != Some(s.as_bytes())
            && self.store.insert(REFERENCED_INS, &s).is_err()
        {
            eprintln!("Could not persist referenced_ins to store.");
        }
    }

    /// The reference fields of every collection whose reference names one of `names` (as written: a
    /// collection or an alias), with the referenced field.
    fn fields_referencing(&self, names: &[String]) -> Vec<(Arc<Collection>, ts_schema::Field, String)> {
        let mut out = Vec::new();
        for c in self.list() {
            let st = c.state();
            for f in st.search_fields.iter().filter(|f| !f.reference.is_empty()) {
                if let Some((coll, field)) = f.reference.split_once('.')
                    && names.iter().any(|n| n == coll)
                {
                    out.push((c.clone(), f.clone(), field.to_string()));
                }
            }
        }
        out.sort_by(|a, b| a.0.name().cmp(&b.0.name()).then_with(|| a.1.name.cmp(&b.1.name)));
        out
    }

    /// v31 `validate_deferred_references_for_symlink`: the alias's target may not reference a collection that
    /// references the alias.
    fn check_alias_mutual_references(&self, alias: &str, target: &Collection) -> ApiResult<()> {
        let ts = target.state();
        for (c, _, _) in self.fields_referencing(&[alias.to_string()]) {
            let referencing = c.name();
            for f in ts.search_fields.iter().filter(|f| !f.reference.is_empty()) {
                let coll = f.reference.split_once('.').map_or(f.reference.as_str(), |(c, _)| c);
                if coll == referencing || self.resolve(coll) == referencing {
                    return Err(ApiError::bad_request(format!(
                        "Collections having reference to each other are not allowed. `{referencing}` collection is referenced by `{}` collection's `{}` field.",
                        target.name(),
                        f.name
                    )));
                }
            }
        }
        Ok(())
    }

    /// The reference fields naming `names` now point at `target`: with `check`, each referenced field must be
    /// in it ("Referenced field `x` not found in the collection `y`."); the async ones are backfilled from
    /// its documents (`crate::async_backfill`), all or none.
    fn bind_references_to(&self, target: &Arc<Collection>, names: &[String], check: bool) -> ApiResult<()> {
        if check {
            self.check_referenced_fields(target, names)?;
        }
        let mut staged = Vec::new();
        self.stage_references_to(target, names, &mut staged)?;
        crate::async_backfill::apply(&staged, self)
    }

    /// Each reference field naming `names` references a field `target` has ("Referenced field `x` not found in
    /// the collection `y`.").
    fn check_referenced_fields(&self, target: &Arc<Collection>, names: &[String]) -> ApiResult<()> {
        let ts = target.state();
        for (_, _, rf) in self.fields_referencing(names) {
            if rf != "id" && ts.search_field(&rf).is_none() {
                return Err(ApiError::bad_request(format!(
                    "Referenced field `{rf}` not found in the collection `{}`.",
                    target.name()
                )));
            }
        }
        Ok(())
    }

    /// The async reference fields naming `names`, backfilled from `target`'s documents (staged only).
    fn stage_references_to(
        &self,
        target: &Arc<Collection>,
        names: &[String],
        staged: &mut Vec<crate::async_backfill::Staged>,
    ) -> ApiResult<()> {
        let target_name = target.name();
        for (c, f, rf) in
            self.fields_referencing(names).iter().filter(|(c, f, _)| f.is_async_reference && c.name() != target_name)
        {
            crate::async_backfill::stage(target, rf, c, f, self, staged)?;
        }
        Ok(())
    }

    /// v31 `delete_symlink`: the collection the alias named, 404 "Collection not found" when there is none.
    pub fn delete_symlink(&self, name: &str) -> ApiResult<String> {
        let mut symlinks = self.symlinks.write().expect("symlinks");
        let Some(collection) = symlinks.get(name).cloned() else {
            return Err(ApiError::not_found("Collection not found"));
        };
        self.store.remove(keys::symlink_key(name)).map_err(|_| ApiError::new(500, "Unable to delete from store."))?;
        symlinks.remove(name);
        drop(symlinks);
        self.persist_referenced_ins();
        Ok(collection)
    }

    /// v31 `CollectionManager::load`: every stored collection, from its index snapshot when it fits, else
    /// indexed from the store (and snapshotted).
    pub fn load_collections(&self) -> Result<()> {
        let (m, store) = (self, &self.store);
        let metas: Vec<Value> = store
            .scan_prefix(format!("{}_", keys::COLLECTION_META_PREFIX))
            .filter_map(std::result::Result::ok)
            .filter_map(|(_, v)| serde_json::from_slice(&v).ok())
            .collect();
        for meta in metas {
            let name = meta.get("name").and_then(Value::as_str).unwrap_or_default();
            let next_seq = store.get(keys::next_seq_id_key(name))?.map_or(0, |b| keys::deserialize_u32(&b));
            let c = m.init_collection(&meta, next_seq).map_err(|e| anyhow::anyhow!(e))?;
            let schema = c.state().schema.clone();
            // v31 `init_collection` (collection_manager.cpp:306): the voice query model loads; a failure is
            // logged and the collection loads without it.
            if let Some(vq) = &schema.voice_query_model
                && let Err(e) = m.init_voice_model(vq)
            {
                eprintln!("Error while loading voice query model: {}", e.message);
            }
            let vectors_dir = m.collection_vectors_dir(c.id);
            let t = std::time::Instant::now();
            let from_snapshot = match m.snapshot_path(c.id) {
                Some(p) if p.exists() => match c.load_snapshot(&p, vectors_dir.as_deref()) {
                    Ok(_) => true,
                    Err(e) => {
                        eprintln!("collection {}: index snapshot not used ({e}); rebuilding", schema.name);
                        false
                    }
                },
                _ => false,
            };
            if !from_snapshot {
                c.load_index(vectors_dir.as_deref());
                if let Some(p) = m.snapshot_path(c.id)
                    && let Err(e) = c.snapshot_index(&p)
                {
                    eprintln!("collection {}: index snapshot failed: {e}", schema.name);
                }
            }
            let how = if from_snapshot {
                format!("loaded from the index snapshot ({} replayed from the store)", c.changes_since_snapshot())
            } else {
                "indexed".to_string()
            };
            eprintln!(
                "collection {}: {} documents {how} in {:.1}s",
                schema.name,
                c.num_documents(),
                t.elapsed().as_secs_f64()
            );
            // What the index holds in the heap, its biggest parts (for sizing the machine and `TYPESENSE_MEMORY_LIMIT`).
            let parts = c.index().heap_report();
            let total: usize = parts.iter().map(|p| p.1).sum();
            if total >= 64 << 20 {
                let top: Vec<String> = parts.iter().take(12).map(|(n, b)| format!("{n} {} MiB", b >> 20)).collect();
                eprintln!("collection {}: index heap ~{} MiB: {}", schema.name, total >> 20, top.join(", "));
            }
            // v31 `load_collection` (collection_manager.cpp:3975): a pre-v30 collection's own synonyms become
            // its set `<name>_synonyms_index`. Deviation: the link is stored in the meta (v31 bug 9).
            if let Some(set) = m.synonyms.migrate_collection(&schema.name)? {
                c.set_synonym_sets(vec![set]);
            }
            if let Some(set) = m.curations.migrate_collection(&schema.name)? {
                c.set_curation_sets(vec![set]);
            }
            m.collections.write().expect("collections").insert(schema.name, c);
        }
        // v31 (collection_manager.cpp:639): `$REFERENCED_INS` populated when missing (a store from an older
        // version), kept current otherwise.
        m.persist_referenced_ins();
        // v31 restores the analytics rules after the collections (collection_manager.cpp:803).
        m.analytics.load_rules();
        // v31 `ReplicationState::init_db` (raft_server.cpp:707): the conversation models, with their history
        // collections loaded.
        m.conversations.init(m);
        Ok(())
    }

    fn snapshot_path(&self, id: u32) -> Option<std::path::PathBuf> {
        self.index_dir.as_ref().map(|d| d.join(format!("{id}.idx")))
    }

    /// Snapshots every collection's index that changed since its snapshot (at shutdown).
    pub fn snapshot_all(&self) {
        for c in self.list() {
            if !self.snapshot_path(c.id).is_some_and(|p| c.snapshot_is_current(&p)) {
                self.snapshot_collection(&c);
            }
        }
    }

    /// v31 `POST /operations/snapshot` (`ReplicationState::do_snapshot`, src/raft_server.cpp:1060; the copy
    /// to `snapshot_path`, :1360). Snapshots the indexes changed since their snapshot (v31 snapshots its raft
    /// state); with `target`, also writes there a data dir a server starts from as is: `db/` (a checkpoint
    /// of the store, v31's `db_snapshot`), `index/` (the index snapshots that go with that checkpoint) and
    /// `vectors/`. v31 copies into `<snapshot_path>/state` over whatever is there; here `target` must be
    /// new or empty, so a snapshot never mixes with older files or lands on a live data dir.
    pub fn snapshot_on_demand(&self, target: Option<&Path>) -> std::result::Result<(), SnapshotError> {
        if self.on_demand.swap(true, Ordering::AcqRel) {
            return Err(SnapshotError::InProgress);
        }
        struct Running<'a>(&'a AtomicBool);
        impl Drop for Running<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _running = Running(&self.on_demand);
        let staging = self.data_dir.as_ref().map(|d| d.join("snapshot-staging"));
        if let (Some(t), Some(s)) = (target, &staging)
            && std::path::absolute(t).is_ok_and(|t| std::path::absolute(s).is_ok_and(|s| t.starts_with(s)))
        {
            return Err(SnapshotError::BadPath(
                "The snapshot path cannot be inside the server's staging directory.".into(),
            ));
        }
        let existed = match target.map(|t| std::fs::read_dir(t).map(|mut entries| entries.next().is_none())) {
            None => false,
            Some(Ok(true)) => true,
            Some(Ok(false)) => {
                return Err(SnapshotError::BadPath("The snapshot path must be a new or empty directory.".into()));
            }
            Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => false,
            Some(Err(e)) => return Err(SnapshotError::BadPath(format!("The snapshot path cannot be used: {e}."))),
        };
        self.snapshot_all();
        let Some(target) = target else { return Ok(()) };
        let t = std::time::Instant::now();
        let r = self.copy_to(target, staging.as_deref());
        if let Some(s) = &staging {
            let _ = std::fs::remove_dir_all(s);
        }
        match r {
            Ok(()) => {
                eprintln!("snapshot written to {} in {:.1}s", target.display(), t.elapsed().as_secs_f64());
                Ok(())
            }
            Err(e) => {
                eprintln!("snapshot to {} failed: {e}", target.display());
                // Nothing half-written stays behind (`target` was new or empty).
                if existed {
                    for part in ["db", "index", "vectors"] {
                        let _ = std::fs::remove_dir_all(target.join(part));
                    }
                } else {
                    let _ = std::fs::remove_dir_all(target);
                }
                Err(SnapshotError::Failed(e))
            }
        }
    }

    /// The copy for `snapshot_on_demand`. With every collection's writes held for a moment, the store is
    /// checkpointed and each index snapshot hard-linked, both into `staging` (in the data dir, so both are
    /// links, however big): the checkpoint then holds exactly the pre-images and new documents the index
    /// snapshots need to catch up. Writes go on while everything moves to `target` and the f32 vectors are
    /// copied: once a field has its graph its file is only appended to (it is replaced only before, when the
    /// index snapshot covers none of it), so a later copy still starts with the vectors the snapshots cover.
    fn copy_to(&self, target: &Path, staging: Option<&Path>) -> std::result::Result<(), String> {
        let Some(staging) = staging else { return Err("The server has no data dir.".into()) };
        let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
        let _ = std::fs::remove_dir_all(staging);
        let checkpoint = self.checkpoint_into(staging)?;
        std::fs::create_dir_all(target).map_err(|e| io("snapshot path", e))?;
        let parts: Vec<(PathBuf, PathBuf)> =
            ["db", "index"].iter().map(|p| (staging.join(p), target.join(p))).collect();
        move_dirs(&parts).map_err(|e| io("db and index", e))?;
        self.copy_vectors(checkpoint, target)
    }

    /// The part of a copy of the data dir made with writes held: every collection's index snapshot hard-linked
    /// into `target/index` and the store checkpointed into `target/db` (`target` on the data dir's file system,
    /// so both are links, however big): the checkpoint then holds exactly the pre-images and new documents the
    /// index snapshots need to catch up. Answers the collections whose vectors [`Self::copy_vectors`] copies,
    /// with their vector slots held (no vector written in place) until that copy is done.
    pub fn checkpoint_into(&self, target: &Path) -> std::result::Result<Checkpoint, String> {
        let Some(index_dir) = &self.index_dir else { return Err("The server has no data dir.".into()) };
        let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
        std::fs::create_dir_all(target.join("index")).map_err(|e| io("snapshot dir", e))?;
        let mut cols = self.list();
        cols.sort_by_key(|c| c.id);
        let mut linked = Vec::new();
        // No index snapshot writes its files meanwhile (they are linked below), and no write runs.
        let _snapshots: Vec<_> = cols.iter().map(|c| c.pause_snapshots()).collect();
        let _paused: Vec<_> = cols.iter().map(|c| c.pause_writes()).collect();
        for c in &cols {
            let name = format!("{}.idx", c.id);
            let (from, to) = (index_dir.join(&name), target.join("index").join(&name));
            // A file system without hard links gets a copy (as the RocksDB checkpoint does); the snapshot's segment
            // files go along (they are never changed either).
            let link = |from: &Path, to: &Path| {
                std::fs::hard_link(from, to).or_else(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => Err(e),
                    _ => std::fs::copy(from, to).map(|_| ()),
                })
            };
            let segs = |from: &Path, to: &Path| -> std::io::Result<()> {
                let entries = match std::fs::read_dir(from) {
                    Ok(e) => e,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                    Err(e) => return Err(e),
                };
                std::fs::create_dir_all(to)?;
                for e in entries {
                    let e = e?;
                    if e.path().extension().is_some_and(|x| x == "tseg" || x == "nseg" || x == "tdict") {
                        link(&e.path(), &to.join(e.file_name()))?;
                    }
                }
                Ok(())
            };
            match link(&from, &to).and_then(|()| segs(&crate::snapshot::seg_dir(&from), &crate::snapshot::seg_dir(&to)))
            {
                Ok(()) => linked.push(c.hold_vector_slots()),
                // No snapshot (or the collection was dropped): a start from `target` indexes it.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(io("index snapshot", e)),
            }
        }
        self.store.checkpoint(&target.join("db")).map_err(|e| format!("{e:#}"))?;
        Ok(Checkpoint { linked })
    }

    /// The f32 vectors of the collections [`Self::checkpoint_into`] linked, copied to `target/vectors` with
    /// writes going on: once a field has its graph its file is only appended to (it is replaced only before,
    /// when the index snapshot covers none of it), so a later copy still starts with the vectors the snapshots
    /// cover.
    pub fn copy_vectors(&self, checkpoint: Checkpoint, target: &Path) -> std::result::Result<(), String> {
        let Some(vectors_dir) = &self.vectors_dir else { return Err("The server has no data dir.".into()) };
        for id in checkpoint.linked.iter().map(super::collection::VectorSlotsHeld::collection_id) {
            match copy_dir(&vectors_dir.join(id.to_string()), &target.join("vectors").join(id.to_string())) {
                // No vector field, or dropped since (the vectors a start from `target` needs are there).
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                r => r.map_err(|e| format!("vectors: {e}"))?,
            }
        }
        Ok(())
    }

    /// One background merge in each collection that has one due; false when none had.
    pub fn merge_step(&self) -> bool {
        let mut any = false;
        for c in self.list() {
            any |= c.merge_step();
        }
        any
    }

    /// Snapshots the collections due one (`snapshot_due`), `interval` being `snapshot-interval-seconds`.
    pub fn snapshot_if_needed(&self, interval: std::time::Duration) {
        for c in self.list() {
            if snapshot_due(c.changes_since_snapshot(), c.snapshot_age(), c.index().unfiled_segment_bytes(), interval) {
                self.snapshot_collection(&c);
            }
        }
    }

    fn snapshot_collection(&self, c: &Collection) {
        if let Some(p) = self.snapshot_path(c.id) {
            let t = std::time::Instant::now();
            match c.snapshot_index(&p) {
                Ok(()) => {
                    eprintln!("collection {}: index snapshot written in {:.1}s", c.name(), t.elapsed().as_secs_f64());
                }
                Err(e) => eprintln!("collection {}: index snapshot failed: {e}", c.name()),
            }
        }
    }

    fn collection_vectors_dir(&self, id: u32) -> Option<std::path::PathBuf> {
        self.vectors_dir.as_ref().map(|d| d.join(id.to_string()))
    }

    fn resolve(&self, name: &str) -> String {
        if self.collections.read().expect("collections").contains_key(name) {
            return name.to_string();
        }
        self.symlinks.read().expect("symlinks").get(name).cloned().unwrap_or_else(|| name.to_string())
    }

    /// v31 `CollectionManager::init_collection` (collection_manager.cpp:120): a collection from its stored meta
    /// and next sequence id, not indexed nor added to the manager (`add_to_collections`).
    pub fn init_collection(&self, meta: &Value, next_seq_id: u32) -> ApiResult<Arc<Collection>> {
        let schema = CollectionSchema::from_meta(meta, &Ctx(self))?;
        Ok(Arc::new(Collection::with_stemming(schema, self.store.clone(), next_seq_id, 0, Some(self.stemming.clone()))))
    }

    /// v31 `add_to_collections`.
    pub fn add_to_collections(&self, c: Arc<Collection>) {
        self.collections.write().expect("collections").insert(c.name(), c);
    }

    /// v31 `get_collection_with_id`.
    pub fn get_collection_with_id(&self, id: u32) -> Option<Arc<Collection>> {
        self.collections.read().expect("collections").values().find(|c| c.id == id).cloned()
    }

    /// v31 `get_collections(limit, offset, api_key_collections)`: newest first; with a limit or an offset, a page
    /// of them. An API key's collections (names or patterns) narrow them.
    ///
    /// Deviation: a page is taken in name order from the collections the key allows (v31 pages over its hash
    /// map's order, then drops what the key does not allow, so a page can come back short).
    pub fn get_collections(&self, limit: usize, offset: usize, allowed: &[String]) -> ApiResult<Vec<Arc<Collection>>> {
        let mut all: Vec<Arc<Collection>> =
            self.list().into_iter().filter(|c| key_allows_collection(allowed, &c.name())).collect();
        if offset > 0 || limit > 0 {
            all.sort_by_key(|c| c.name());
            if offset > 0 && offset >= all.len() {
                return Err(ApiError::bad_request("Invalid offset param."));
            }
            let end = if limit > 0 && offset + limit < all.len() { offset + limit } else { all.len() };
            all = all[offset..end].to_vec();
        }
        Ok(all)
    }

    /// v31 `get_collection_summaries(limit, offset, exclude_fields, api_key_collections)`.
    pub fn get_collection_summaries(
        &self,
        limit: usize,
        offset: usize,
        exclude_fields: &[String],
        allowed: &[String],
    ) -> ApiResult<Value> {
        let arr: Vec<Value> = self
            .get_collections(limit, offset, allowed)?
            .iter()
            .map(|c| {
                let mut s = c.summary_json();
                if let Value::Object(m) = &mut s {
                    for f in exclude_fields {
                        m.remove(f);
                    }
                }
                s
            })
            .collect();
        Ok(Value::Array(arr))
    }

    /// v31 `get_collection`: by name, then by alias.
    pub fn get(&self, name: &str) -> Option<Arc<Collection>> {
        let actual = self.resolve(name);
        self.collections.read().expect("collections").get(&actual).cloned()
    }

    /// The collections a write to `name` (a collection or an alias) can touch or depend on: those its
    /// collection is connected to through reference fields, either way and transitively (a document resolves
    /// its references, a cascade delete runs through the referencing ones). None when there is no such
    /// collection. Writes to disjoint sets do not interact, so a cluster applies them side by side.
    pub fn reference_component(&self, name: &str) -> Option<BTreeSet<String>> {
        let start = self.get(name)?.name();
        let cols = self.list();
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        for c in &cols {
            let cn = c.name();
            for target in c.reference_targets() {
                let t = self.resolve(&target);
                adj.entry(cn.clone()).or_default().push(t.clone());
                adj.entry(t).or_default().push(cn.clone());
            }
        }
        let mut seen = BTreeSet::from([start.clone()]);
        let mut todo = vec![start];
        while let Some(n) = todo.pop() {
            for m in adj.get(&n).into_iter().flatten() {
                if seen.insert(m.clone()) {
                    todo.push(m.clone());
                }
            }
        }
        Some(seen)
    }

    /// v31 `get_collections` without pagination: newest collection id first.
    pub fn list(&self) -> Vec<Arc<Collection>> {
        let mut v: Vec<Arc<Collection>> = self.collections.read().expect("collections").values().cloned().collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.id));
        v
    }

    /// v31 `CollectionManager::create_collection(req_json)` then `create_collection(name, ...)`.
    pub fn create(&self, mut req: Value) -> ApiResult<Arc<Collection>> {
        let created_at = crate::clock::now_secs();
        let validated = validate_create_request(&mut req, &Ctx(self), created_at)?;
        let schema = validated.schema;
        // v31 (collection_manager.cpp:1072): a collection referenced by the one it references is refused.
        for f in schema.fields.iter().filter(|f| !f.reference.is_empty()) {
            let target = f.reference.split_once('.').map_or(f.reference.as_str(), |(c, _)| c);
            // A back reference through an alias is checked once the collection exists, as v31's deferred
            // references are (`validate_deferred_references_for_symlink`).
            if let Some(other) = self.get(target)
                && let Some(back) = crate::references::reference_field_to(&other.state(), &schema.name, self)
                && back.reference.split_once('.').is_some_and(|(c, _)| c == schema.name)
            {
                return Err(ApiError::bad_request(format!(
                    "Collections having reference to each other are not allowed. `{}` collection is referenced by `{}` collection's `{}` field.",
                    schema.name,
                    other.name(),
                    back.name
                )));
            }
        }
        self.create_with_schema(schema)
    }

    /// v31 `CollectionManager::create_collection(name, num_memory_shards, std::vector<field>, …)`
    /// (collection_manager.cpp:886): a collection from its fields as given, checked by `fields_to_json_fields`
    /// only (a create request's checks are `json_field_to_field`'s). The engine API the C++ tests use.
    pub fn create_from_fields(&self, schema: CollectionSchema) -> ApiResult<Arc<Collection>> {
        self.create_with_schema(schema)
    }

    /// v31 `CollectionManager::clone_collection` (`POST /collections?src_name=`, collection_manager.cpp): a new
    /// collection named by `req["name"]` with the source's fields, settings and sets (its metadata left out),
    /// and with `copy_documents` the source's stored documents imported (`create`, `coerce_or_drop`) in batches
    /// of 1,000.
    pub fn clone_collection(&self, existing: &str, req: &Value, copy_documents: bool) -> ApiResult<Arc<Collection>> {
        let Some(src) = self.collections.read().expect("collections").get(existing).cloned() else {
            return Err(ApiError::bad_request(format!("Collection with name `{existing}` not found.")));
        };
        let Some(new_name) = req.get("name").and_then(Value::as_str) else {
            return Err(ApiError::bad_request("Collection name must be provided."));
        };
        if self.collections.read().expect("collections").contains_key(new_name) {
            return Err(ApiError::bad_request(format!("Collection with name `{new_name}` already exists.")));
        }
        let s = src.schema();
        let created_at = crate::clock::now_secs();
        let schema = CollectionSchema {
            name: new_name.to_string(),
            id: 0,
            fields: s.fields.clone(),
            default_sorting_field: s.default_sorting_field.clone(),
            created_at,
            num_memory_shards: 4,
            fallback_field_type: s.fallback_field_type.clone(),
            symbols_to_index: s.symbols_to_index.clone(),
            token_separators: s.token_separators.clone(),
            enable_nested_fields: s.enable_nested_fields,
            synonym_sets: s.synonym_sets.clone(),
            curation_sets: s.curation_sets.clone(),
            metadata: Value::Null,
            voice_query_model: s.voice_query_model,
        };
        let new_coll = self.create_with_schema(schema)?;
        if copy_documents {
            let opts = crate::ImportOptions {
                operation: crate::IndexOperation::Create,
                dirty_values: "coerce_or_drop".into(),
                return_doc: false,
                return_id: false,
                remote: Default::default(),
            };
            let mut batch: Vec<String> = Vec::new();
            let mut batch_bytes = 0usize;
            let mut docs = src.scan_documents_whole().peekable();
            while let Some(doc) = docs.next() {
                let Ok(doc) = doc else { continue };
                let line = ts_json::to_string(&Value::Object(doc));
                batch_bytes += line.len();
                batch.push(line);
                let last = docs.peek().is_none();
                if batch_bytes * 7 > 250 * 1024 * 1024 || batch.len() >= 1000 || last {
                    new_coll.add_many(&mut batch, "", &opts, self);
                    batch.clear();
                    batch_bytes = 0;
                }
            }
        }
        Ok(new_coll)
    }

    /// The name taken (409), the fallback type and the fields checked, the meta written, the collection made.
    fn create_with_schema(&self, mut schema: CollectionSchema) -> ApiResult<Arc<Collection>> {
        let mut next_id = self.next_collection_id.lock().expect("collection id");
        // A name still loaded is taken too: a drop takes the collection out of memory before its meta (typesense#2936).
        if self.collections.read().expect("collections").contains_key(&schema.name)
            || self.store.contains(keys::meta_key(&schema.name)).unwrap_or(false)
        {
            return Err(ApiError::new(409, format!("A collection with name `{}` already exists.", schema.name)));
        }
        let fields_json = schema.finish_create()?;
        schema.id = *next_id;
        *next_id += 1;
        let meta = schema.meta_json(fields_json);
        let mut batch = Batch::default();
        batch.put(keys::next_seq_id_key(&schema.name), keys::serialize_u32(0));
        batch.put(keys::meta_key(&schema.name), ts_json::to_string(&meta));
        batch.put(keys::NEXT_COLLECTION_ID_KEY, next_id.to_string());
        self.store.write(batch).map_err(|_| ApiError::new(500, "Could not write to on-disk storage."))?;
        drop(next_id);
        let c =
            Arc::new(Collection::with_stemming(schema.clone(), self.store.clone(), 0, 0, Some(self.stemming.clone())));
        let dir = self.collection_vectors_dir(c.id);
        let fields = c.state().search_fields.clone();
        c.update_index(|ix| {
            ix.set_vector_dir(dir);
            ix.add_fields(&fields);
        });
        self.collections.write().expect("collections").insert(schema.name.clone(), c.clone());
        // v31 (collection_manager.cpp:976): the references waiting for this name, directly or through an alias
        // that names it, now point at it; a failure drops the new collection.
        let aliases: Vec<String> = self
            .symlinks
            .read()
            .expect("symlinks")
            .iter()
            .filter(|(_, t)| **t == schema.name)
            .map(|(a, _)| a.clone())
            .collect();
        let bound = (|| {
            for a in &aliases {
                self.check_alias_mutual_references(a, &c)?;
            }
            let mut staged = Vec::new();
            self.stage_references_to(&c, &[schema.name.clone()], &mut staged)?;
            self.check_referenced_fields(&c, &aliases)?;
            self.stage_references_to(&c, &aliases, &mut staged)?;
            crate::async_backfill::apply(&staged, self)
        })();
        if let Err(e) = bound {
            let _ = self.drop_collection(&schema.name);
            return Err(e);
        }
        self.persist_referenced_ins();
        Ok(c)
    }

    /// v31 `drop_collection` (collection_manager.cpp:1258): returns the summary taken before dropping.
    pub fn drop_collection(&self, name: &str) -> ApiResult<Value> {
        let Some(c) = self.get(name) else {
            return Err(ApiError::not_found(format!("No collection with name `{name}` found.")));
        };
        let actual = c.name();
        // Out of memory first, and only by the drop that finds it there: until its meta goes too, a create of the
        // name is refused, and a create after that is not taken out by this drop (typesense#2936: v31 removed the
        // meta first, so a create in between was made and then dropped from memory with its meta kept).
        {
            let mut collections = self.collections.write().expect("collections");
            if !collections.get(&actual).is_some_and(|x| Arc::ptr_eq(x, &c)) {
                return Err(ApiError::not_found(format!("No collection with name `{name}` found.")));
            }
            collections.remove(&actual);
        }
        // No write of the collection (nor a snapshot of it) runs while it goes.
        let _snapshots = c.pause_snapshots();
        let _paused = c.pause_writes();
        let summary = c.summary_json();
        let from = format!("{}_", c.id);
        let to = format!("{}`", c.id);
        let stored = self.store.any_in_range(from.as_bytes(), to.as_bytes());
        let _ = self.store.delete_range(from.as_bytes(), to.as_bytes());
        // Deviation (v31 issue #831): the collection's files are given back now, in the background (those wholly its
        // own, and the rest when it is big: `reclaim_range`); v31 leaves the range tombstone to a compaction that runs
        // only when a level overflows, so create / drop cycles grew the data dir (here 4 cycles of 100k documents:
        // 967 MB of `db/` with every collection gone, 360 MB compacted).
        // A collection with nothing stored has nothing to give back (compacting its empty range rewrote the files
        // around it: 134 ms of CPU for an empty collection next to 100k documents).
        if stored {
            let store = self.store.clone();
            let _ = std::thread::Builder::new()
                .name("compact-dropped".into())
                .spawn(move || store.reclaim_range(from.as_bytes(), to.as_bytes()));
        }
        let _ = self.store.remove(keys::next_seq_id_key(&actual));
        let _ = self.store.remove(keys::meta_key(&actual));
        // v31 (collection_manager.cpp:1303): the models of its embedding fields, when nothing else uses them.
        let models: Vec<String> = {
            let st = c.state();
            st.embedding_fields
                .iter()
                .filter_map(|n| st.search_field(n))
                .filter_map(|f| f.embed["model_config"]["model_name"].as_str().map(str::to_string))
                .collect()
        };
        for m in models {
            self.process_embedding_field_delete(&m);
        }
        // v31 `~Collection` (collection.cpp:183): the voice query model leaves memory with its last collection.
        if let Some(vq) = c.state().schema.voice_query_model.clone()
            && !self.list().iter().any(|o| o.state().schema.voice_query_model.as_deref() == Some(vq.as_str()))
        {
            self.voice.unload(&vq);
        }
        if let Some(dir) = self.collection_vectors_dir(c.id) {
            let _ = std::fs::remove_dir_all(dir);
        }
        if let Some(p) = self.snapshot_path(c.id) {
            let _ = std::fs::remove_dir_all(crate::snapshot::seg_dir(&p));
            let _ = std::fs::remove_file(p);
        }
        self.persist_referenced_ins();
        Ok(summary)
    }

    /// v31 `get_collection_alter_status` (collection_manager.cpp:4543): the schema changes running. Err when
    /// there is no collection, as v31.
    pub fn alter_status(&self) -> ApiResult<Value> {
        let collections = self.collections.read().expect("collections");
        if collections.is_empty() {
            return Err(ApiError::bad_request("No collections are added."));
        }
        Ok(Value::Array(collections.values().filter_map(|c| c.get_alter_schema_status().ok()).collect()))
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// v31 `EmbedderManager::set_model_dir` (the server keeps models in `<data-dir>/models`).
    pub fn set_model_dir(&self, dir: &std::path::Path) {
        self.embedders.set_model_dir(dir.to_path_buf());
    }

    /// v31 `VQModelManager::validate_and_init_model`: the voice query model, downloaded and loaded unless it is
    /// in memory.
    pub fn init_voice_model(&self, model_name: &str) -> ApiResult<()> {
        let dir = self.model_dir().unwrap_or_else(|| PathBuf::from("models"));
        self.voice.init(&dir, model_name).map(|_| ()).map_err(|e| ApiError::new(e.code, e.message))
    }

    /// v31 `VQModelManager`.
    pub fn voice_models(&self) -> &ts_embed::voice::VoiceModels {
        &self.voice
    }

    /// v31 `get_next_collection_id`: the id the next collection gets.
    pub fn next_collection_id(&self) -> u32 {
        *self.next_collection_id.lock().expect("collection id")
    }

    /// v31 `process_embedding_field_delete` (collection_manager.cpp:4418): the model is unloaded unless an
    /// embedding field of some collection still uses it.
    pub fn process_embedding_field_delete(&self, model_name: &str) {
        let used = self.list().iter().any(|c| {
            let st = c.state();
            st.embedding_fields
                .iter()
                .filter_map(|n| st.search_field(n))
                .any(|f| f.embed["model_config"]["model_name"].as_str() == Some(model_name))
        });
        if !used {
            self.embedders.unload(model_name);
        }
    }

    /// v31 `EmbedderManager`.
    pub fn embedders(&self) -> &crate::embedders::Embedders {
        &self.embedders
    }

    /// The models in memory (v31 `EmbedderManager::_get_text_embedders`).
    pub fn loaded_embedders(&self) -> Vec<String> {
        self.embedders.loaded_names()
    }

    /// v31 `EmbedderManager::get_model_dir`.
    pub fn model_dir(&self) -> Option<PathBuf> {
        self.embedders.models_dir()
    }

    /// v31 `PersonalizationModelManager`.
    pub fn personalization(&self) -> &crate::personalization::PersonalizationModels {
        &self.personalization
    }

    /// v31 `PersonalizationModelManager::add_model` in the models directory.
    pub fn add_personalization_model(
        &self,
        model_json: &mut Value,
        id: &str,
        write_to_disk: bool,
        data: &[u8],
    ) -> ApiResult<Value> {
        self.personalization.add_model(self.model_dir().as_deref(), model_json, id, write_to_disk, data)
    }

    /// v31 `PersonalizationModelManager::update_model`.
    pub fn update_personalization_model(&self, id: &str, patch: &Value, data: &[u8]) -> ApiResult<Value> {
        self.personalization.update_model(self.model_dir().as_deref(), id, patch, data)
    }

    /// v31 `PersonalizationModelManager::delete_model`.
    pub fn delete_personalization_model(&self, id: &str) -> ApiResult<Value> {
        self.personalization.delete_model(self.model_dir().as_deref(), id)
    }

    pub fn summaries(&self) -> Value {
        json!(self.list().iter().map(|c| c.summary_json()).collect::<Vec<_>>())
    }
}

impl crate::references::Peers for CollectionManager {
    fn collection(&self, name: &str) -> Option<Arc<Collection>> {
        self.get(name).or_else(|| {
            let field = crate::references::join_field(name, self)?;
            self.get(&name[..name.len() - field.len() - 1])
        })
    }

    fn collection_exact(&self, name: &str) -> Option<Arc<Collection>> {
        self.get(name)
    }

    fn collections(&self) -> Vec<Arc<Collection>> {
        self.list()
    }

    fn embedder(&self, model_config: &Value, num_dim: usize) -> ApiResult<crate::embedders::Embedder> {
        self.embedders.text_embedder(model_config, num_dim, &self.proxy())
    }

    fn resolve(&self, name: &str) -> String {
        CollectionManager::resolve(self, name)
    }

    fn embedding_model_released(&self, model_name: &str) {
        self.process_embedding_field_delete(model_name);
    }

    fn update_remote_api_key(&self, model_config: &Value, api_key: &str, num_dim: usize) -> ApiResult<()> {
        self.embedders.update_remote_api_key(model_config, api_key, num_dim)
    }

    fn personalization_model(&self, id: &str) -> ApiResult<Value> {
        self.personalization.get_model(id)
    }

    fn personalization_embedder(&self, id: &str) -> Option<Arc<ts_embed::personalization::PersonalizationModel>> {
        self.personalization.embedder(id)
    }

    fn voice_model(&self, name: &str) -> Option<Arc<dyn ts_embed::voice::VoiceModel>> {
        self.voice.get(name)
    }

    fn user_events(&self, user_id: &str, name: &str, n: usize) -> ApiResult<Value> {
        self.analytics.get_events(user_id, name, u32::try_from(n).unwrap_or(u32::MAX))
    }

    fn limits(&self) -> crate::limits::Limits {
        *self.limits.read().expect("limits")
    }

    fn stopwords(&self, name: &str) -> Option<std::collections::BTreeSet<String>> {
        self.stopwords.read().expect("stopwords").get(name).map(|s| s.match_forms.clone())
    }

    fn synonym_set(&self, name: &str) -> ApiResult<Arc<crate::synonyms::SynonymIndex>> {
        self.synonyms.get(name)
    }

    fn curation_set(&self, name: &str) -> ApiResult<Arc<crate::curation::CurationIndex>> {
        self.curations.get(name)
    }
}

/// Moves directories (renamed, or copied and removed when on another file system): those copied go together, their
/// files on every core (the store's biggest file copied alongside the index's segments, not before them).
fn move_dirs(dirs: &[(PathBuf, PathBuf)]) -> std::io::Result<()> {
    use rayon::prelude::*;
    let mut files = Vec::new();
    let mut copied = Vec::new();
    for (from, to) in dirs {
        if std::fs::rename(from, to).is_ok() {
            continue;
        }
        gather_files(from, to, &mut files)?;
        copied.push(from);
    }
    files.par_iter().try_for_each(|(src, dst)| copy_file(src, dst))?;
    for from in copied {
        std::fs::remove_dir_all(from)?;
    }
    Ok(())
}

/// The files of `from` (recursively, `.tmp` files left out) with their places under `to`, whose directories it makes.
fn gather_files(from: &Path, to: &Path, files: &mut Vec<(PathBuf, PathBuf)>) -> std::io::Result<()> {
    let entries = std::fs::read_dir(from)?;
    std::fs::create_dir_all(to)?;
    for e in entries {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_dir() {
            gather_files(&src, &dst, files)?;
        } else if src.extension().is_none_or(|x| x != "tmp") {
            files.push((src, dst));
        }
    }
    Ok(())
}

/// Copies the files of `from` (recursively) into `to`, skipping `.tmp` files: the directories made first, then the
/// files copied on every core (a snapshot to another file system copied the store's files one after the other).
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    use rayon::prelude::*;
    let mut files = Vec::new();
    gather_files(from, to, &mut files)?;
    files.par_iter().try_for_each(|(src, dst)| copy_file(src, dst))
}

/// `std::fs::copy`, a big file in 4 MiB blocks on every core (a snapshot's biggest store file, copied by one thread,
/// was the copy's length). A block is copied by the kernel where it can (`copy_range`), else through a buffer each
/// thread keeps: a new zeroed buffer per block cost its zeroing and a page fault per 4 KiB, more than the copy
/// (an on-demand snapshot to another file system: 171 ms of CPU, v31's 44).
fn copy_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    use rayon::prelude::*;
    const BLOCK: u64 = 4 << 20;
    let len = std::fs::metadata(src)?.len();
    if len < 4 * BLOCK {
        return std::fs::copy(src, dst).map(|_| ());
    }
    let from = std::fs::File::open(src)?;
    let to = std::fs::File::create(dst)?;
    to.set_len(len)?;
    (0..len.div_ceil(BLOCK)).into_par_iter().try_for_each_init(Vec::new, |buf, b| {
        let at = b * BLOCK;
        copy_range(&from, &to, at, BLOCK.min(len - at), buf)
    })?;
    to.set_permissions(std::fs::metadata(src)?.permissions())
}

/// `len` bytes at `at` of `from` to the same place in `to`: by `copy_file_range` on Linux (the kernel moves them, or
/// shares them on a file system that can), else, or when the kernel cannot between these file systems (tmpfs to an
/// overlay), through `buf`.
fn copy_range(from: &std::fs::File, to: &std::fs::File, at: u64, len: u64, buf: &mut Vec<u8>) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let (mut off_in, mut off_out) = (at as libc::loff_t, at as libc::loff_t);
        let mut left = len as usize;
        while left > 0 {
            // SAFETY: both descriptors are open files owned by the caller for the call; the offsets are locals the
            // kernel updates; no memory of ours is read or written.
            let n = unsafe {
                libc::copy_file_range(from.as_raw_fd(), &raw mut off_in, to.as_raw_fd(), &raw mut off_out, left, 0)
            };
            if n > 0 {
                left -= n as usize;
                continue;
            }
            if n == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            let e = std::io::Error::last_os_error();
            match e.raw_os_error() {
                Some(libc::EXDEV | libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP | libc::EPERM)
                    if left == len as usize =>
                {
                    break;
                }
                _ => return Err(e),
            }
        }
        if left == 0 {
            return Ok(());
        }
    }
    // In pieces through a small buffer: a whole block's buffer per thread held 4 MiB per core for the copy.
    const PIECE: u64 = 256 << 10;
    buf.resize(PIECE as usize, 0);
    let mut done = 0;
    while done < len {
        let n = PIECE.min(len - done) as usize;
        from.read_exact_at(&mut buf[..n], at + done)?;
        to.write_all_at(&buf[..n], at + done)?;
        done += n as u64;
    }
    Ok(())
}

/// v31 `is_valid_api_key_collection`: no collections (any), `*`, or a name or pattern matching the collection.
pub fn key_allows_collection(allowed: &[String], name: &str) -> bool {
    allowed.is_empty()
        || allowed
            .iter()
            .any(|p| p == "*" || regex::Regex::new(&format!("^(?:{p})$")).is_ok_and(|re| re.is_match(name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportOptions, IndexOperation};
    use serde_json::json;

    /// earth's restart of 2026-12-08: news_articles at 9,015,277 documents had 173,609 changes since its snapshot,
    /// under the 2% (180,305) that started one, and the hourly timer did not exist: due on both counts now.
    #[test]
    fn an_index_is_snapshotted_an_interval_after_its_last_snapshot_or_after_a_fixed_count_of_changes() {
        let (min, hour) = (std::time::Duration::from_secs(60), std::time::Duration::from_secs(3600));
        assert!(snapshot_due(173_609, Some(30 * hour), 0, hour));
        assert!(snapshot_due(173_609, Some(10 * min), 0, hour));
        // The interval since the last snapshot.
        assert!(snapshot_due(1, Some(hour), 0, hour));
        assert!(!snapshot_due(1, Some(59 * min), 0, hour));
        assert!(!snapshot_due(0, Some(30 * hour), 0, hour));
        // A fixed count, whatever the collection's size: a burst (the nightly delete of old articles) is in the next
        // minute's snapshot.
        assert!(snapshot_due(SNAPSHOT_CHANGES, Some(min), 0, hour));
        assert!(!snapshot_due(SNAPSHOT_CHANGES - 1, Some(min), 0, hour));
        // No snapshot yet: the first change makes one (a restart would index the whole collection from the store).
        assert!(snapshot_due(1, None, 0, hour));
        assert!(!snapshot_due(0, None, 0, hour));
        // `snapshot-interval-seconds` 0: every check that finds a change.
        assert!(snapshot_due(1, Some(std::time::Duration::ZERO), 0, std::time::Duration::ZERO));
        // Merged segments left in the heap, changes or not.
        assert!(snapshot_due(0, Some(min), UNFILED_SNAPSHOT_BYTES, hour));
    }

    #[test]
    fn a_server_starts_from_an_on_demand_snapshot_as_of_that_moment() {
        let root = std::env::temp_dir().join(format!("ts-engine-on-demand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (live, target) = (root.join("live"), root.join("snap"));
        let open = |dir: &Path| {
            let store = Arc::new(Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(dir)).expect("open")
        };
        let doc = |i: u32, title: &str| {
            json!({"id": i.to_string(), "title": title, "n": i % 9, "v": [f64::from(i % 7) + 1.0, f64::from(i % 5), f64::from(i % 3)]})
                .to_string()
        };
        let canonical = |m: &CollectionManager| {
            let c = m.get("c").expect("collection");
            (c.num_documents(), c.index().canonical())
        };
        // Enough vectors for a graph, so the snapshot needs the f32 file.
        let n = ts_index::vectors::GRAPH_MIN as u32 + 300;
        let at_snapshot = {
            let m = open(&live);
            m.create(json!({"name": "c", "fields": [
                {"name": "title", "type": "string"},
                {"name": "n", "type": "int32", "facet": true},
                {"name": "v", "type": "float[]", "num_dim": 3}]}))
                .expect("create");
            let c = m.get("c").expect("collection");
            let import = |lines: Vec<String>, action: &str| {
                let mut lines = lines;
                let opts = ImportOptions::new(IndexOperation::parse(action));
                c.add_many(&mut lines, "", &opts, &m);
                assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{:?}", lines.first());
            };
            import((0..n).map(|i| doc(i, &format!("story {i} about rates"))).collect(), "create");
            m.snapshot_all();
            import((0..n).step_by(17).map(|i| doc(i, &format!("revised {i} pears"))).collect(), "upsert");
            for i in (0..n).step_by(29) {
                c.remove(&i.to_string(), &m).expect("remove");
            }
            import((n..n + 50).map(|i| doc(i, &format!("new {i}"))).collect(), "create");
            let full = root.join("full");
            std::fs::create_dir_all(&full).expect("dir");
            std::fs::write(full.join("x"), b"x").expect("file");
            assert!(matches!(m.snapshot_on_demand(Some(&full)), Err(SnapshotError::BadPath(_))));
            assert!(matches!(
                m.snapshot_on_demand(Some(&live.join("snapshot-staging/x"))),
                Err(SnapshotError::BadPath(_))
            ));
            let at_snapshot = canonical(&m);
            m.snapshot_on_demand(Some(&target)).expect("snapshot");
            assert!(target.join("vectors").join(c.id.to_string()).join(ts_index::vectors::file_name("v")).exists());
            // Changes after it are not in it.
            import((0..n).step_by(13).map(|i| doc(i, &format!("later {i} plums"))).collect(), "upsert");
            import((n + 50..n + 90).map(|i| doc(i, &format!("later {i}"))).collect(), "create");
            assert!(matches!(m.snapshot_on_demand(Some(&target)), Err(SnapshotError::BadPath(_))), "the path is taken");
            assert_ne!(canonical(&m), at_snapshot);
            at_snapshot
        };
        let idx = target.join("index").join(format!("{}.idx", open(&target).get("c").expect("collection").id));
        let epoch = crate::snapshot::read_header(&idx).expect("index snapshot").epoch;
        assert!(epoch > 1, "the live index snapshot was copied (a rebuild writes epoch 1)");
        let from_snapshot = canonical(&open(&target));
        assert_eq!(crate::snapshot::read_header(&idx).expect("index snapshot").epoch, epoch, "loaded, not rebuilt");
        assert_eq!(from_snapshot.0, at_snapshot.0);
        assert!(from_snapshot == at_snapshot, "the snapshot differs from the index when it was taken");
        // The snapshot's store indexed from scratch agrees.
        std::fs::remove_dir_all(target.join("index")).expect("drop the index snapshots");
        assert!(canonical(&open(&target)) == at_snapshot);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// Writes that land between the checkpoint and the copy of the f32 files would take hidden vector slots and
    /// write them in place; the checkpoint holds the slots, so the copy still matches the index snapshot.
    #[test]
    fn vectors_written_while_a_snapshot_copies_its_files_stay_out_of_it() {
        let root = std::env::temp_dir().join(format!("ts-engine-slot-hold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (live, target) = (root.join("live"), root.join("snap"));
        let open = |dir: &Path| {
            let store = Arc::new(Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(dir)).expect("open")
        };
        let doc = |i: u32, k: u32| {
            json!({"id": i.to_string(), "v": [f64::from((i * 7 + k) % 11) + 1.0, f64::from((i + k) % 5), f64::from((i * 3 + k) % 13)]})
                .to_string()
        };
        let canonical = |m: &CollectionManager| m.get("c").expect("collection").index().canonical();
        let n = ts_index::vectors::GRAPH_MIN as u32 + 200;
        let m = open(&live);
        m.create(json!({"name": "c", "fields": [{"name": "v", "type": "float[]", "num_dim": 3}]})).expect("create");
        let c = m.get("c").expect("collection");
        let import = |lines: Vec<String>, action: &str| {
            let mut lines = lines;
            let opts = ImportOptions::new(IndexOperation::parse(action));
            c.add_many(&mut lines, "", &opts, &m);
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{:?}", lines.first());
        };
        import((0..n).map(|i| doc(i, 0)).collect(), "create");
        // Hidden slots: deleted documents.
        for i in (0..n).step_by(31) {
            c.remove(&i.to_string(), &m).expect("remove");
        }
        // The index snapshot the checkpoint links: the target starts from it and the copied f32 file.
        m.snapshot_all();
        let at_checkpoint = canonical(&m);
        let staging = live.join("snapshot-staging");
        let checkpoint = m.checkpoint_into(&staging).expect("checkpoint");
        // Updates and new documents while the copy has not run: without the hold they would be written in place.
        import((1..n).step_by(17).map(|i| doc(i, 1)).collect(), "upsert");
        import((n..n + 40).map(|i| doc(i, 2)).collect(), "create");
        std::fs::create_dir_all(&target).expect("target");
        for part in ["db", "index"] {
            std::fs::rename(staging.join(part), target.join(part)).expect("move");
        }
        m.copy_vectors(checkpoint, &target).expect("copy vectors");
        assert_ne!(canonical(&m), at_checkpoint);
        assert!(canonical(&open(&target)) == at_checkpoint, "the snapshot holds vectors written after its checkpoint");
        // Once the copy is done, a write takes hidden slots again.
        let before = c.index().vectors["v"].store_len();
        import((n + 40..n + 45).map(|i| doc(i, 3)).collect(), "create");
        assert_eq!(c.index().vectors["v"].store_len(), before, "the new vectors took hidden slots");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// D1: a search keeps the index version it started with while writes publish new ones, and never waits for them
    /// (with one lock over the index, a write would wait here for the version held below, on this same thread).
    #[test]
    fn a_held_index_version_stays_as_it_was_while_writes_go_on() {
        let root = std::env::temp_dir().join(format!("ts-engine-versions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}, {"name": "n", "type": "int32", "facet": true}]}))
            .expect("create");
        let c = m.get("c").expect("collection");
        let import = |lines: Vec<String>, action: &str| {
            let mut lines = lines;
            let opts = ImportOptions::new(IndexOperation::parse(action));
            c.add_many(&mut lines, "", &opts, &m);
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{:?}", lines.first());
        };
        let doc = |i: u32, word: &str| {
            json!({"id": i.to_string(), "title": format!("{word} story {i}"), "n": i % 3}).to_string()
        };
        import((0..300).map(|i| doc(i, "pears")).collect(), "create");
        let held = c.index();
        let before = held.canonical();
        // Updates, deletes and new documents, each published as a new version while `held` is in use.
        import((0..300).step_by(7).map(|i| doc(i, "plums")).collect(), "upsert");
        for i in (1..300).step_by(11) {
            c.remove(&i.to_string(), &m).expect("remove");
        }
        import((300..340).map(|i| doc(i, "rates")).collect(), "create");
        assert!(held.canonical() == before, "the held version changed");
        let now = c.index();
        assert_eq!(held.text["title"].get("pears").map(|p| p.len()), Some(300));
        let pears = (0..300u32).filter(|i| i % 7 != 0 && (i % 11 != 1)).count();
        assert_eq!(now.text["title"].get("pears").map(|p| p.len()), Some(pears));
        assert_eq!(now.text["title"].get("rates").map(|p| p.len()), Some(40));
        assert!(!now.num["n"].get(0).is_empty() && held.facets["n"].num_docs() == 300);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// D1: an index snapshot writes each sealed text segment to a file once (later snapshots refer to it) and the
    /// index then reads it from the file, mapped, instead of the heap; a restart reads the same index back.
    #[test]
    fn snapshots_write_each_text_segment_once_and_the_index_maps_it() {
        let root = std::env::temp_dir().join(format!("ts-engine-segfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let open = |dir: &Path| {
            let store = Arc::new(Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(dir)).expect("open")
        };
        let m = open(&root);
        m.create(
            json!({"name": "c", "fields": [{"name": "title", "type": "string"}, {"name": "at", "type": "int64"}]}),
        )
        .expect("create");
        let c = m.get("c").expect("collection");
        let import = |lines: Vec<String>, action: &str| {
            let mut lines = lines;
            let opts = ImportOptions::new(IndexOperation::parse(action));
            c.add_many(&mut lines, "", &opts, &m);
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{:?}", lines.first());
        };
        let doc = |i: u32, w: &str| {
            json!({"id": i.to_string(), "title": format!("{w} story number {i} about things"), "at": 1_700_000_000 + i64::from(i) * 37}).to_string()
        };
        // Four batches the merge policy makes one segment of, above the level small writes merge at.
        import((0..4000).map(|i| doc(i, "pears")).collect(), "create");
        let seg_dir = root.join("index").join(format!("{}.seg", c.id));
        let files = || -> std::collections::BTreeSet<String> {
            std::fs::read_dir(&seg_dir).map_or_default(|d| {
                d.filter_map(std::result::Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
            })
        };
        let heap_before = c.index().text["title"].heap_bytes();
        m.snapshot_all();
        let first = files();
        assert!(
            !first.is_empty()
                && first.iter().all(|f| f.ends_with(".tseg") || f.ends_with(".nseg") || f.ends_with(".tdict")),
            "{first:?}"
        );
        let ix = c.index();
        let tf = &ix.text["title"];
        assert_eq!(tf.segments_in_files(), tf.num_segments(), "every segment is read from its file");
        assert!(
            tf.heap_bytes() < heap_before,
            "its posting blocks left the heap: {} vs {heap_before} bytes",
            tf.heap_bytes()
        );
        drop(ix);
        // More writes: the next snapshot writes the new segments only, and keeps referring to the first ones.
        import((4000..4100).map(|i| doc(i, "rates")).collect(), "create");
        import((0..4000).step_by(97).map(|i| doc(i, "plums")).collect(), "upsert");
        m.snapshot_all();
        let second = files();
        assert!(first.is_subset(&second) && second.len() > first.len(), "{first:?} then {second:?}");
        let ix = c.index();
        assert!(first.iter().any(|f| f.ends_with(".nseg")), "numeric segments have files too: {first:?}");
        assert_eq!(ix.num["at"].segments_in_files(), ix.num["at"].num_segments());
        assert_eq!(
            ix.num["at"]
                .range(std::ops::Bound::Included(1_700_000_000), std::ops::Bound::Excluded(1_700_000_000 + 37 * 10))
                .len(),
            10
        );
        drop(ix);
        let canonical = c.index().canonical();
        drop(c);
        drop(m);
        let again = open(&root);
        assert!(again.get("c").expect("collection").index().canonical() == canonical);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A rejected document leaves none of its new keys in the schema (deviation: v31 keeps them; its own
    /// `DISABLED_SchemaUpdateShouldBeAtomicForAllFields` asks for this); a key another document of the batch brings
    /// in stays.
    #[test]
    fn a_rejected_document_adds_no_field_to_the_schema() {
        let root = std::env::temp_dir().join(format!("ts-engine-atomic-schema-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "c", "fields": [{"name": ".*", "type": "auto"}]})).expect("create");
        let c = m.get("c").expect("collection");
        let import = |lines: Vec<String>| {
            let mut lines = lines;
            let opts = ImportOptions {
                operation: IndexOperation::parse("create"),
                dirty_values: "coerce_or_reject".into(),
                return_doc: false,
                return_id: false,
                remote: Default::default(),
            };
            c.add_many(&mut lines, "", &opts, &m);
            lines
        };
        let names = || -> Vec<String> { c.state().schema.fields.iter().map(|f| f.name.clone()).collect() };
        assert!(import(vec![json!({"id": "1", "int_2": 200}).to_string()])[0].contains("\"success\":true"));
        let out = import(vec![json!({"id": "2", "int_1": 100, "int_2": [{}], "int_3": 300}).to_string()]);
        assert!(out[0].contains("\"success\":false"), "{out:?}");
        assert_eq!(names(), vec![".*", "int_2"]);
        assert!(!c.index().num.contains_key("int_1"));
        // In one batch: the failing document brings `a` and `b`, a good one `b` too: `b` stays, `a` goes.
        let out = import(vec![
            json!({"id": "3", "a": 1, "b": 2, "int_2": "x"}).to_string(),
            json!({"id": "4", "b": 5}).to_string(),
        ]);
        assert!(out[0].contains("\"success\":false") && out[1].contains("\"success\":true"), "{out:?}");
        assert_eq!(names(), vec![".*", "int_2", "b"]);
        assert!(import(vec![json!({"id": "5", "int_1": 7}).to_string()])[0].contains("\"success\":true"));
        assert_eq!(names(), vec![".*", "int_2", "b", "int_1"]);
        drop(c);
        drop(m);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let again = CollectionManager::open(store, Some(&root)).expect("reopen");
        let fields: Vec<String> =
            again.get("c").expect("collection").state().schema.fields.iter().map(|f| f.name.clone()).collect();
        assert_eq!(fields, vec![".*", "int_2", "b", "int_1"], "the schema as stored");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A file copied in blocks on every core (`copy_file`, above 16 MiB) is the same bytes, the last block short.
    #[test]
    fn a_big_file_copied_in_blocks_is_the_same() {
        let root = std::env::temp_dir().join(format!("ts-engine-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("dir");
        let data: Vec<u8> = (0..(20u32 << 20) + 12_345).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        std::fs::write(root.join("a"), &data).expect("write");
        super::copy_file(&root.join("a"), &root.join("b")).expect("copy");
        assert!(std::fs::read(root.join("b")).expect("read") == data);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// v31 CollectionFilteringTest's cases from upstream 816078a9 (#3187, after rc25): each value of a list with a
    /// phrase keeps its own comparator, and a repeated token needs its own position (`South, South Building` is not
    /// `South, North Building`), exact, prefix and in an array element.
    #[test]
    fn string_filters_follow_upstream_816078a9() {
        let root = std::env::temp_dir().join(format!("ts-engine-816078a9-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        let load = |name: &str, fields: Value, docs: Vec<Value>| {
            m.create(json!({"name": name, "fields": fields})).expect("create");
            let mut lines: Vec<String> = docs.iter().map(Value::to_string).collect();
            m.get(name).expect("collection").add_many(&mut lines, "", &opts, &m);
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{lines:?}");
        };
        let ids = |name: &str, q: &str, filter: &str| -> Vec<String> {
            let mut p: std::collections::BTreeMap<String, String> =
                [("collection", name), ("q", q), ("query_by", "title"), ("filter_by", filter), ("prefix", "false")]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
            let r = m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search");
            let mut v: Vec<String> = r["hits"]
                .as_array()
                .expect("hits")
                .iter()
                .map(|h| h["document"]["id"].as_str().expect("id").to_string())
                .collect();
            v.sort();
            v
        };
        load(
            "mixed",
            json!([{"name": "title", "type": "string"}, {"name": "text", "type": "string"}]),
            vec![
                json!({"id": "0", "title": "travel", "text": "paris"}),
                json!({"id": "1", "title": "travel", "text": "visit new york"}),
                json!({"id": "2", "title": "travel", "text": "new york city"}),
                json!({"id": "3", "title": "travel", "text": "visit paris"}),
            ],
        );
        for q in ["*", "travel"] {
            assert_eq!(ids("mixed", q, r#"text:[paris, "new york"]"#), vec!["0", "1", "2"]);
            assert_eq!(ids("mixed", q, r#"text:["new york", paris]"#), vec!["0", "1", "2"]);
        }
        let building = |i: usize| if i < 2 { "South, South Building" } else { "South, North Building" };
        load(
            "b",
            json!([{"name": "title", "type": "string"}, {"name": "building", "type": "string", "facet": true}]),
            (0..4).map(|i| json!({"id": i.to_string(), "title": "artwork", "building": building(i)})).collect(),
        );
        let arrays = [
            vec!["South, North Building", "South, South Building"],
            vec!["South, South Building"],
            vec!["South, North Building"],
            vec!["South, South Building Annex"],
        ];
        load(
            "ba",
            json!([{"name": "title", "type": "string"}, {"name": "building", "type": "string[]", "facet": true}]),
            arrays
                .iter()
                .enumerate()
                .map(|(i, b)| json!({"id": i.to_string(), "title": "artwork", "building": b}))
                .collect(),
        );
        for q in ["*", "artwork"] {
            assert_eq!(ids("b", q, "building:=[`South, South Building`]"), vec!["0", "1"]);
            assert_eq!(ids("b", q, "building:=[`South, South Bu*`]"), vec!["0", "1"]);
            assert_eq!(ids("ba", q, "building:=[`South, South Building`]"), vec!["0", "1"]);
        }
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// Typesense issues v31 still has, fixed here (deviations): #2351 a facet query tokenized with the field's own
    /// `symbols_to_index`; #1051 `query_by` an object field no document has written yet; #1815 / #2828 each field
    /// searched with the query as its own settings tokenize it; #2374 infix with several tokens needing them all
    /// under `drop_tokens_threshold: 0`; #2145 a join's references not dropping a result an `||` matched without them.
    #[test]
    fn open_issues_fixed_2026_11_25() {
        let root = std::env::temp_dir().join(format!("ts-engine-issues-1125-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        let load = |schema: Value, docs: Vec<Value>| {
            let name = schema["name"].as_str().expect("name").to_string();
            m.create(schema).expect("create");
            let mut lines: Vec<String> = docs.iter().map(Value::to_string).collect();
            m.get(&name).expect("collection").add_many(&mut lines, "", &opts, &m);
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{lines:?}");
        };
        let search = |params: &[(&str, &str)]| -> Value {
            let mut p: std::collections::BTreeMap<String, String> =
                params.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search")
        };
        let ids = |params: &[(&str, &str)]| -> Vec<String> {
            let mut v: Vec<String> = search(params)["hits"]
                .as_array()
                .expect("hits")
                .iter()
                .map(|h| h["document"]["id"].as_str().expect("id").to_string())
                .collect();
            v.sort();
            v
        };

        // #2351
        load(
            json!({"name": "langs", "fields": [{"name": "name", "type": "string", "facet": true, "symbols_to_index": ["+"]}], "token_separators": ["-"]}),
            vec![json!({"id": "1", "name": "C++"}), json!({"id": "2", "name": "C"}), json!({"id": "3", "name": "C#"})],
        );
        let r = search(&[
            ("collection", "langs"),
            ("q", "*"),
            ("query_by", "name"),
            ("facet_by", "name"),
            ("facet_query", "name:C++"),
        ]);
        let values: Vec<&str> = r["facet_counts"][0]["counts"]
            .as_array()
            .expect("counts")
            .iter()
            .map(|c| c["value"].as_str().expect("value"))
            .collect();
        assert_eq!(values, vec!["C++"]);

        // #1051
        load(
            json!({"name": "objs", "enable_nested_fields": true, "fields": [{"name": "metadata", "type": "object[]", "optional": true}]}),
            vec![],
        );
        for q in ["*", "foo"] {
            assert_eq!(search(&[("collection", "objs"), ("q", q), ("query_by", "metadata")])["found"], json!(0));
        }
        let mut p: std::collections::BTreeMap<String, String> =
            [("collection", "objs"), ("q", "foo"), ("query_by", "nothing")]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
        assert_eq!(m.do_search_in_place(&mut p, &serde_json::Map::new()).expect_err("unknown field").code, 404);

        // #1815, #2828
        load(
            json!({"name": "zoo", "fields": [{"name": "name", "type": "string", "stem": true, "locale": "en"}, {"name": "category", "type": "string"}]}),
            vec![
                json!({"id": "1", "name": "Wild animals", "category": "zoo"}),
                json!({"id": "2", "name": "Garden", "category": "animals"}),
            ],
        );
        for qb in ["name,category", "category,name"] {
            assert_eq!(
                ids(&[
                    ("collection", "zoo"),
                    ("q", "animals"),
                    ("query_by", qb),
                    ("prefix", "false"),
                    ("num_typos", "0"),
                    ("drop_tokens_threshold", "0")
                ]),
                vec!["1", "2"],
                "{qb}"
            );
        }
        load(
            json!({"name": "skus", "fields": [{"name": "sku", "type": "string", "symbols_to_index": ["-"]}, {"name": "title", "type": "string", "token_separators": ["-"]}]}),
            vec![
                json!({"id": "1", "sku": "ABC-1234", "title": "Vintage Wooden Chair"}),
                json!({"id": "2", "sku": "XYZ-5678", "title": "Mid-Century Modern Steel Desk"}),
            ],
        );
        for (q, qb, want) in [("mid-century", "sku,title", "2"), ("abc-1234", "title,sku", "1")] {
            assert_eq!(
                ids(&[
                    ("collection", "skus"),
                    ("q", q),
                    ("query_by", qb),
                    ("prefix", "false"),
                    ("num_typos", "0"),
                    ("drop_tokens_threshold", "0")
                ]),
                vec![want],
                "{q} {qb}"
            );
        }

        // #2374
        load(
            json!({"name": "employees", "default_sorting_field": "email", "fields": [{"name": "firstname", "type": "string", "infix": true},
            {"name": "lastname", "type": "string", "infix": true, "sort": true}, {"name": "email", "type": "string", "infix": true, "sort": true}]}),
            vec![
                json!({"id": "124", "firstname": "Thomas", "lastname": "Name", "email": "t.name@email.com"}),
                json!({"id": "125", "firstname": "Thomas", "lastname": "Longname", "email": "t.name2@email.com"}),
                json!({"id": "126", "firstname": "Thomas", "lastname": "Smith", "email": "thomas.smith@externalemail.com"}),
            ],
        );
        for infix in ["off,always,always", "always"] {
            let got = ids(&[
                ("collection", "employees"),
                ("q", "thomas name"),
                ("query_by", "firstname,lastname,email"),
                ("infix", infix),
                ("drop_tokens_threshold", "0"),
            ]);
            assert_eq!(got, vec!["124", "125"], "{infix}");
        }

        // #2145
        load(
            json!({"name": "docs", "fields": [{"name": "content", "type": "string"}]}),
            vec![
                json!({"id": "D1", "content": "apple"}),
                json!({"id": "D2", "content": "banana"}),
                json!({"id": "D3", "content": "carrot"}),
            ],
        );
        load(
            json!({"name": "uda", "fields": [{"name": "user_id", "type": "string"}, {"name": "doc_id", "type": "string", "reference": "docs.id"}]}),
            vec![
                json!({"user_id": "user_a", "doc_id": "D1"}),
                json!({"user_id": "user_b", "doc_id": "D1"}),
                json!({"user_id": "user_a", "doc_id": "D2"}),
                json!({"user_id": "user_b", "doc_id": "D3"}),
            ],
        );
        let joined = |filter: &str| ids(&[("collection", "docs"), ("q", "*"), ("filter_by", filter)]);
        assert_eq!(joined("(id:=D1 || $uda(user_id:=user_b)) && $uda(user_id:=user_a)"), vec!["D1"]);
        assert_eq!(joined("(id:* || $uda(user_id:=user_b)) && $uda(user_id:=user_a)"), vec!["D1", "D2"]);
        // One `uda` document has to match both, as in v31 (collection_join_test.cpp:2571).
        assert_eq!(joined("$uda(user_id:=user_a) && $uda(user_id:=user_b)"), Vec::<String>::new());
        let r = search(&[
            ("collection", "docs"),
            ("q", "*"),
            ("filter_by", "(id:=D1 || $uda(user_id:=user_b)) && $uda(user_id:=user_a)"),
            ("include_fields", "id,$uda(user_id)"),
        ]);
        assert_eq!(r["hits"][0]["document"]["uda"], json!({"user_id": "user_a"}));
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A number filter evaluated only among the query's own documents (`lazy_universe`, #858) answers as the whole
    /// filter (forced here by `&& id:*`, which is not a number leaf): random queries with typos, prefixes, dropped
    /// tokens, phrases, exclusions, a stemmed field searched with its own tokens, group_by and sorts.
    #[test]
    fn a_lazy_filter_answers_as_the_whole_one() {
        let root = std::env::temp_dir().join(format!("ts-engine-lazy-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        let mut seed = 0x51_7cc1_b727_220au64;
        let mut rnd = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let words = [
            "bank",
            "banks",
            "banking",
            "bunk",
            "rates",
            "rate",
            "rated",
            "market",
            "markets",
            "marker",
            "contoso",
            "contosos",
            "outage",
            "budget",
            "budgets",
            "election",
            "elections",
            "elect",
            "housing",
            "house",
            "houses",
            "mining",
            "miner",
            "zebra",
            "finch",
        ];
        m.create(json!({"name": "lz", "fields": [{"name": "title", "type": "string"}, {"name": "body", "type": "string", "stem": true},
            {"name": "n", "type": "int32"}, {"name": "f", "type": "float"}, {"name": "flag", "type": "bool"}, {"name": "cat", "type": "string", "facet": true},
            {"name": "ts", "type": "int64", "optional": true}]})).expect("create");
        let mut lines: Vec<String> = (0..3000)
            .map(|i| {
                let t: Vec<&str> = (0..2 + rnd(5)).map(|_| words[rnd(words.len() as u64) as usize]).collect();
                let b: Vec<&str> = (0..3 + rnd(8)).map(|_| words[rnd(words.len() as u64) as usize]).collect();
                let mut d = json!({"id": i.to_string(), "title": t.join(" "), "body": b.join(" "), "n": rnd(1000), "f": rnd(10_000) as f64 / 7.0,
                                   "flag": rnd(3) == 0, "cat": format!("c{}", rnd(6))});
                if rnd(4) > 0 {
                    d["ts"] = json!(1_700_000_000 + rnd(1_000_000));
                }
                d.to_string()
            })
            .collect();
        m.get("lz").expect("collection").add_many(&mut lines, "", &opts, &m);
        assert!(lines.iter().all(|l| l.contains("\"success\":true")));
        let filters = [
            "n:>10",
            "n:[0..990] && flag:false",
            "f:<1400.5 || n:=7",
            "n:!=5",
            "ts:>1700000000",
            "n:>=0 && f:>0",
            "flag:true",
            "n:[10..20, 500..990]",
            "n:<3",
            "n:[3,7,11,500,999]",
            "n:=[1,2,3] && ts:>1700500000",
            "n:[10..20, 7, 990] || flag:true",
            "n:[0..999, 5]",
            "f:=[0,1000]",
        ];
        let queries = [
            "bank",
            "banks rates",
            "bnak",
            "markt",
            "contoso outage",
            "zebra finch",
            "\"bank rates\"",
            "rates -outage",
            "electin houses",
            "minr",
            "housing market budget",
            "ban",
            "tel",
            "zzzz",
            "finch zebra bank",
        ];
        let sorts = ["", "n:desc", "_text_match:desc,f:asc", "ts:desc"];
        let strip = |mut v: Value| {
            if let Some(o) = v.as_object_mut() {
                o.remove("search_time_ms");
                o.remove("request_params");
                o.remove("search_cutoff");
            }
            v
        };
        let mut compared = 0;
        for q in queries {
            for f in filters {
                for qb in ["title", "title,body", "body,title"] {
                    let sort = sorts[rnd(sorts.len() as u64) as usize];
                    let group = rnd(5) == 0;
                    let run = |filter: String| {
                        let mut p: std::collections::BTreeMap<String, String> =
                            [("collection", "lz"), ("q", q), ("query_by", qb), ("per_page", "25")]
                                .iter()
                                .map(|(k, v)| (k.to_string(), v.to_string()))
                                .collect();
                        p.insert("filter_by".into(), filter);
                        if !sort.is_empty() {
                            p.insert("sort_by".into(), sort.into());
                        }
                        if group {
                            p.insert("group_by".into(), "cat".into());
                        }
                        m.do_search_in_place(&mut p, &serde_json::Map::new()).map(strip).map_err(|e| e.message)
                    };
                    let lazy = run(f.to_string());
                    let whole = run(format!("({f}) && id:*"));
                    assert_eq!(lazy, whole, "q={q} filter={f} query_by={qb} sort={sort} group={group}");
                    compared += 1;
                }
            }
        }
        assert_eq!(compared, queries.len() * filters.len() * 3);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A filtered export in small batches is read ahead and written on every core (`export::batches_ahead`), and sent
    /// as v31 sends it: one chunk per batch of `batch_size` documents, the same documents in the same order whatever
    /// the batch size, no newline after the last.
    #[test]
    fn an_export_in_small_batches_sends_each_batch_as_one_chunk() {
        let root = std::env::temp_dir().join(format!("ts-engine-export-ahead-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "ex", "fields": [{"name": "t", "type": "string"}, {"name": "n", "type": "int32"}]}))
            .expect("create");
        let n = 3000;
        let mut lines: Vec<String> =
            (0..n).map(|i| json!({"id": i.to_string(), "t": format!("doc {i}"), "n": i}).to_string()).collect();
        let c = m.get("ex").expect("collection");
        c.add_many(&mut lines, "", &ImportOptions::new(IndexOperation::parse("create")), &m);
        let export = |batch: usize, exclude: &[&str]| -> Vec<String> {
            let f = c.filter("n:>=0", &m, true).expect("filter").expect("a filter");
            let mut st = crate::export::ExportState::new(f);
            st.exclude_fields = exclude.iter().map(ToString::to_string).collect();
            let mut chunks = Vec::new();
            loop {
                let done = crate::export::stateful_export_docs(&m, &c, &mut st, batch);
                chunks.push(std::mem::take(&mut st.res_body));
                if done {
                    return chunks;
                }
            }
        };
        for exclude in [&[][..], &["n"][..]] {
            let whole = export(n, exclude);
            assert_eq!(whole.len(), 1);
            assert_eq!(whole[0].lines().count(), n);
            for batch in [1, 7, 100, 1000, 1024, n - 1] {
                let chunks = export(batch, exclude);
                assert_eq!(chunks.len(), n.div_ceil(batch), "batch {batch}");
                assert!(chunks.iter().all(|c| c.lines().count() == batch || c == chunks.last().unwrap()));
                assert!(chunks[..chunks.len() - 1].iter().all(|c| c.ends_with('\n')));
                assert_eq!(chunks.concat(), whole[0], "batch {batch}");
            }
        }
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// `PATCH …/documents?filter_by=` answers as v31 31.0.rc25 does: a body that does not parse gets nlohmann's own
    /// text after "Bad JSON: ", one that is not an object (nor null) gets "Bad request." when a document matches
    /// and changes nothing, and with no match the body is not looked at.
    #[test]
    fn a_filtered_update_answers_bad_bodies_as_v31() {
        let root = std::env::temp_dir().join(format!("ts-engine-update-bad-body-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "c", "fields": [{"name": "t", "type": "string"}, {"name": "n", "type": "int32"}]}))
            .expect("create");
        let c = m.get("c").expect("collection");
        let mut lines =
            vec![json!({"id": "1", "t": "x", "n": 1}).to_string(), json!({"id": "2", "t": "y", "n": 2}).to_string()];
        c.add_many(&mut lines, "", &ImportOptions::new(IndexOperation::parse("create")), &m);
        let update = |filter: &str, body: &str| c.update_matching_filter(filter, body, "", true, 40, &m);
        let e = update("n:>0", "{\"t\":").expect_err("does not parse");
        assert_eq!(
            (e.code, e.message.as_str()),
            (
                400,
                "Bad JSON: [json.exception.parse_error.101] parse error at line 1, column 6: syntax error while parsing value - unexpected end of input; expected '[', '{', or a literal"
            )
        );
        for body in ["[1,2]", "123", "\"t\""] {
            let e = update("n:>0", body).expect_err("not an object");
            assert_eq!((e.code, e.message.as_str()), (400, "Bad request."), "{body}");
            assert_eq!(update("n:>5", body).expect("no match")["num_updated"], json!(0), "{body}");
        }
        assert_eq!(c.get("1").expect("doc")["t"], json!("x"), "nothing written");
        assert_eq!(update("n:>0", "null").expect("null is an object")["num_updated"], json!(2));
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// An alter writes the index out before it answers: right after it the snapshot is the altered index, and a
    /// start loads it (the field rebuilt with its new definition), without going back to the store.
    #[test]
    fn an_alter_writes_the_altered_index_out() {
        let root = std::env::temp_dir().join(format!("ts-engine-alter-snapshot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let open = || {
            CollectionManager::open(
                Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store")),
                Some(&root),
            )
            .expect("open")
        };
        let m = open();
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}]})).expect("create");
        let mut lines: Vec<String> = (0..50)
            .map(|i| {
                json!({"id": i.to_string(), "title": if i % 2 == 0 { "Apple news" } else { "apple pie" }}).to_string()
            })
            .collect();
        m.get("c").expect("collection").add_many(&mut lines, "", &opts, &m);
        m.snapshot_all();
        let mut payload = json!({"fields": [{"name": "title", "drop": true}, {"name": "title", "type": "string", "case_sensitive": true}]});
        m.alter_collection("c", &mut payload).expect("alter");
        let c = m.get("c").expect("collection");
        let path = m.snapshot_path(c.id).expect("snapshot path");
        assert!(c.snapshot_is_current(&path), "the alter wrote the index out");
        drop(c);
        drop(m);
        let m = open();
        let mut p: std::collections::BTreeMap<String, String> =
            [("collection", "c"), ("q", "*"), ("query_by", "title"), ("boolean_query", "caseSensitive:(Apple)")]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
        let r = m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search");
        assert_eq!(r["found"], json!(25));
        assert_eq!(m.get("c").expect("collection").changes_since_snapshot(), 0, "loaded from the snapshot");
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// An alter checks the stored documents a chunk at a time on every core, as one pass in document order would:
    /// the first document that does not fit is the one reported (past the first chunk too), and a field a
    /// document brings joins the schema the documents after it are checked against.
    #[test]
    fn an_alter_checks_the_documents_as_one_pass_in_order() {
        let root = std::env::temp_dir().join(format!("ts-engine-alter-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let m = CollectionManager::open(
            Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store")),
            Some(&root),
        )
        .expect("open");
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}]})).expect("create");
        let doc = |i: u32| {
            let mut d = json!({"id": i.to_string(), "title": format!("story {i}")});
            match i {
                1100 => d["b"] = json!("not a number"),
                1500 => d["num_x"] = json!(5),
                1600 => d["num_x"] = json!("not a number"),
                2900 => d["a"] = json!("not a number"),
                _ => {}
            }
            d.to_string()
        };
        let mut lines: Vec<String> = (0..3000).map(doc).collect();
        m.get("c").expect("collection").add_many(
            &mut lines,
            "",
            &ImportOptions::new(IndexOperation::parse("create")),
            &m,
        );
        assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{:?}", lines.first());
        let alter = |fields: Value| m.alter_collection("c", &mut json!({ "fields": fields }));

        // Document 1100 (`b`) comes before document 2900 (`a`), whatever the order of the fields.
        let e = alter(
            json!([{"name": "a", "type": "int32", "optional": true}, {"name": "b", "type": "int32", "optional": true}]),
        )
        .expect_err("documents that do not fit");
        assert!(e.message.contains("`b`"), "{}", e.message);

        // `num_x` joins the schema at document 1500 (as an int32), so document 1600 no longer fits.
        let e = alter(json!([{"name": "num_.*", "type": "int32", "optional": true}])).expect_err("1600 does not fit");
        assert!(e.message.contains("`num_x`"), "{}", e.message);
        let mut lines = vec![json!({"id": "1600", "title": "story 1600", "num_x": 7}).to_string()];
        m.get("c").expect("collection").add_many(
            &mut lines,
            "",
            &ImportOptions::new(IndexOperation::parse("upsert")),
            &m,
        );
        alter(json!([{"name": "num_.*", "type": "int32", "optional": true}])).expect("every document fits");
        let mut p: std::collections::BTreeMap<String, String> =
            [("collection", "c"), ("q", "*"), ("filter_by", "num_x:>=5")]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
        let r = m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search");
        assert_eq!(r["found"], json!(2), "{r}");
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// An alter built on the side checks the documents and builds the new indexes in one pass (`check_and_build`,
    /// nested fields on, so their documents are looked at for fields of their own as they are checked): the altered
    /// collection answers as one created with the new schema.
    #[test]
    fn an_alter_in_one_pass_answers_as_the_new_schema() {
        let root = std::env::temp_dir().join(format!("ts-engine-alter-one-pass-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let m = CollectionManager::open(
            Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store")),
            Some(&root),
        )
        .expect("open");
        let words =
            ["banks", "bank", "Contoso's", "contosos", "Fabrikam-West", "fabrikam", "West", "rates", "outage", "sport"];
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let docs: Vec<String> = (0..3000)
            .map(|i| {
                let t: Vec<&str> = (0..2 + rnd(4)).map(|_| words[rnd(words.len() as u64) as usize]).collect();
                let b: Vec<&str> = (0..3 + rnd(6)).map(|_| words[rnd(words.len() as u64) as usize]).collect();
                json!({"id": i.to_string(), "title": t.join(" "), "body": b.join(" "), "n": rnd(100),
                       "meta": {"rank": rnd(50), "name": format!("group {}", rnd(7))}})
                .to_string()
            })
            .collect();
        let new_title = json!({"name": "title", "type": "string", "stem": true, "token_separators": ["-"]});
        let schema = |name: &str, title: Value| {
            json!({"name": name, "enable_nested_fields": true, "fields": [title, {"name": "body", "type": "string"},
                {"name": "n", "type": "int32"}, {"name": "meta", "type": "object"}]})
        };
        m.create(schema("altered", json!({"name": "title", "type": "string"}))).expect("create");
        m.create(schema("fresh", new_title.clone())).expect("create");
        for c in ["altered", "fresh"] {
            let mut lines = docs.clone();
            m.get(c).expect("collection").add_many(
                &mut lines,
                "",
                &ImportOptions::new(IndexOperation::parse("create")),
                &m,
            );
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{:?}", lines.first());
        }
        m.alter_collection("altered", &mut json!({"fields": [{"name": "title", "drop": true}, new_title]}))
            .expect("alter");
        let search = |c: &str, q: &str, filter: &str| {
            let mut p: std::collections::BTreeMap<String, String> =
                [("collection", c), ("q", q), ("query_by", "title,body"), ("per_page", "50"), ("filter_by", filter)]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
            let mut r = m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search");
            for k in ["search_time_ms", "request_params", "search_cutoff"] {
                r.as_object_mut().expect("object").remove(k);
            }
            r
        };
        for q in ["bank", "contoso", "contosos", "fabrikam west", "west", "rates outage", "banks sport"] {
            for filter in ["", "meta.rank:<10", "n:>50 && meta.name:=group 3"] {
                let fresh = search("fresh", q, filter);
                assert!(fresh["found"].as_u64().is_some_and(|n| n > 0) || q == "west", "{q} {filter}: {fresh}");
                assert_eq!(search("altered", q, filter), fresh, "q={q} filter={filter}");
            }
        }
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A change of what is outside the index (`metadata`, the synonym sets) leaves the snapshot current: the next start
    /// loads it, with the new metadata (the fingerprint covered the whole meta: such a change rebuilt the collection).
    #[test]
    fn a_change_outside_the_index_keeps_the_snapshot() {
        let root = std::env::temp_dir().join(format!("ts-engine-alter-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let open = || {
            CollectionManager::open(
                Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store")),
                Some(&root),
            )
            .expect("open")
        };
        let m = open();
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}]})).expect("create");
        let mut lines: Vec<String> =
            (0..50).map(|i| json!({"id": i.to_string(), "title": format!("story {i}")}).to_string()).collect();
        m.get("c").expect("collection").add_many(
            &mut lines,
            "",
            &ImportOptions::new(IndexOperation::parse("create")),
            &m,
        );
        m.snapshot_all();
        m.synonym_sets().upsert_set("s", &json!([{"id": "a", "synonyms": ["story", "tale"]}])).expect("set");
        m.update_collection_metadata("c", json!({"team": "search"})).expect("metadata");
        m.update_collection_synonym_sets("c", vec!["s".into()], true).expect("synonym sets");
        let c = m.get("c").expect("collection");
        assert!(c.snapshot_is_current(&m.snapshot_path(c.id).expect("snapshot path")), "the index is the snapshot's");
        drop(c);
        drop(m);
        let m = open();
        let c = m.get("c").expect("collection");
        assert_eq!(c.changes_since_snapshot(), 0, "loaded from the snapshot");
        assert_eq!(c.summary_json()["metadata"], json!({"team": "search"}));
        assert_eq!(c.num_documents(), 50);
        drop(c);
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A geo filter skips the points outside each region's latitude/longitude box before its exact test: what it
    /// finds is what the exact test finds point by point, at the antimeridian, near a pole, for a huge radius and for
    /// a polygon across the antimeridian.
    #[test]
    fn a_geo_filter_finds_what_the_exact_test_finds() {
        use ts_index::geo;
        let root = std::env::temp_dir().join(format!("ts-engine-geo-box-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "g", "fields": [{"name": "loc", "type": "geopoint"}]})).expect("create");
        let c = m.get("g").expect("collection");
        // A fixed pseudo-random spread, denser near the antimeridian and the north pole.
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % 1_000_000) as f64 / 1_000_000.0
        };
        let mut points: Vec<(f64, f64)> = Vec::new();
        for i in 0..6000 {
            let (lat, lng) = match i % 3 {
                0 => (next() * 180.0 - 90.0, next() * 360.0 - 180.0),
                1 => (next() * 20.0 - 10.0, 175.0 + next() * 10.0 - if next() < 0.5 { 360.0 } else { 0.0 }),
                _ => (85.0 + next() * 5.0, next() * 360.0 - 180.0),
            };
            points.push(((lat * 1e6).round() / 1e6, (lng.clamp(-180.0, 180.0) * 1e6).round() / 1e6));
        }
        let mut lines: Vec<String> = points
            .iter()
            .enumerate()
            .map(|(i, (lat, lng))| json!({"id": i.to_string(), "loc": [lat, lng]}).to_string())
            .collect();
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        c.add_many(&mut lines, "", &opts, &m);
        let found = |filter: &str| -> u64 {
            let mut p: std::collections::BTreeMap<String, String> =
                [("collection", "g"), ("q", "*"), ("filter_by", filter), ("per_page", "0")]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
            m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search")["found"].as_u64().expect("found")
        };
        for (lat, lng, km) in [
            (0.0, 179.9, 300.0),
            (0.0, -179.95, 50.0),
            (88.5, 10.0, 400.0),
            (-33.86, 151.2, 2000.0),
            (10.0, 20.0, 15000.0),
            (5.0, 180.0, 800.0),
        ] {
            let cap =
                geo::Cap::new(geo::from_degrees(lat, lng), f64::from(km as f32) * 1000.0 / geo::EARTH_RADIUS_METERS);
            let want = points.iter().filter(|(a, b)| cap.contains(&geo::from_degrees(*a, *b))).count() as u64;
            assert!(want > 0, "{lat},{lng},{km}");
            assert_eq!(found(&format!("loc:({lat}, {lng}, {km} km)")), want, "{lat},{lng},{km}");
        }
        let poly = [(-5.0, 170.0), (-5.0, -170.0), (5.0, -170.0), (5.0, 170.0)];
        let mut l = geo::Loop::new(poly.iter().map(|(a, b)| geo::from_degrees(*a, *b)).collect());
        l.normalize();
        let want = points.iter().filter(|(a, b)| l.contains(&geo::from_degrees(*a, *b))).count() as u64;
        assert!(want > 0);
        let text: Vec<String> = poly.iter().map(|(a, b)| format!("{a}, {b}")).collect();
        assert_eq!(found(&format!("loc:({})", text.join(", "))), want);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// v31 FilterTest.ObjectFilterOnNestedObjectInsideObjectArray (upstream 319f73ec, #3186): braces below an
    /// `object[]` check each element's object whole, and a single clause in braces is the index's answer.
    #[test]
    fn an_object_filter_reaches_objects_inside_an_object_array() {
        let root = std::env::temp_dir().join(format!("ts-engine-object-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "shows", "enable_nested_fields": true, "fields": [
            {"name": "performances", "type": "object[]", "optional": true},
            {"name": "performances.startDate.localTimeDay", "type": "int32[]", "optional": true, "range_index": true},
            {"name": "performances.startDate.localTimeHour", "type": "int32[]", "optional": true, "range_index": true},
        ]}))
        .expect("create");
        let c = m.get("shows").expect("collection");
        let perf = |day: u32, hour: u32| json!({"startDate": {"localTimeDay": day, "localTimeHour": hour}});
        let mut lines: Vec<String> = [
            ("A", vec![perf(20270120, 1400), perf(20270120, 1900)]),
            // Each clause matches B, but on different elements.
            ("B", vec![perf(20270120, 1900), perf(20270121, 1400)]),
            ("C", vec![perf(20270122, 1900)]),
            ("D", vec![perf(20270120, 1400), perf(20270120, 1900)]),
        ]
        .iter()
        .map(|(id, p)| json!({"id": id, "performances": p}).to_string())
        .collect();
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        c.add_many(&mut lines, "", &opts, &m);
        assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{lines:?}");
        let ids = |filter: &str| -> Vec<String> {
            let mut p: std::collections::BTreeMap<String, String> =
                [("collection", "shows"), ("q", "*"), ("filter_by", filter), ("sort_by", "_seq_id:asc")]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
            let r = m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search");
            r["hits"]
                .as_array()
                .expect("hits")
                .iter()
                .map(|h| h["document"]["id"].as_str().expect("id").to_string())
                .collect()
        };
        for (filter, want) in [
            ("performances.startDate.{localTimeDay:=20270120 && localTimeHour:[1200..1600]}", vec!["A", "D"]),
            ("performances.startDate.{localTimeDay:=20270120 && localTimeHour:=1400}", vec!["A", "D"]),
            ("performances.startDate.{localTimeDay:=20270120 || localTimeHour:=1400}", vec!["A", "B", "D"]),
            ("performances.{startDate.localTimeDay:=20270120 && startDate.localTimeHour:[1200..1600]}", vec!["A", "D"]),
            ("performances.{startDate.localTimeDay:=20270120 && startDate.localTimeHour:=1400}", vec!["A", "D"]),
            ("performances.{startDate.localTimeDay:=20270120 || startDate.localTimeHour:=1400}", vec!["A", "B", "D"]),
            (
                "performances.startDate.localTimeDay:=20270120 && performances.startDate.localTimeHour:[1200..1600]",
                vec!["A", "B", "D"],
            ),
            // One clause: what the index finds, as without the braces.
            ("performances.startDate.{localTimeDay:=20270120}", vec!["A", "B", "D"]),
            ("performances.{startDate.localTimeHour:!=1900}", vec![]),
        ] {
            assert_eq!(ids(filter), want, "{filter}");
        }
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A field dropped and added back in one alter with `stem` and `token_separators` is indexed the new way (the
    /// field's stemmer comes from the new schema) and goes last in the schema.
    #[test]
    fn a_field_added_back_with_stemming_is_indexed_with_it() {
        let root = std::env::temp_dir().join(format!("ts-engine-alter-stem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}, {"name": "cat", "type": "string", "optional": true}]}))
            .expect("create");
        let c = m.get("c").expect("collection");
        let titles = [
            "Banks raise rates",
            "The bank holds",
            "Fabrikam-West stewards",
            "Fabrikam West meets",
            "Contoso's results",
        ];
        let mut lines: Vec<String> =
            titles.iter().enumerate().map(|(i, t)| json!({"id": i.to_string(), "title": t}).to_string()).collect();
        let opts = ImportOptions::new(IndexOperation::parse("create"));
        c.add_many(&mut lines, "", &opts, &m);
        assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{lines:?}");
        let found = |q: &str| -> u64 {
            let mut p: std::collections::BTreeMap<String, String> =
                [("collection", "c"), ("q", q), ("query_by", "title"), ("num_typos", "0"), ("prefix", "false")]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
            m.do_search_in_place(&mut p, &serde_json::Map::new()).expect("search")["found"].as_u64().expect("found")
        };
        // `Contoso's` is also indexed as `contoso` (`ts_text::Possessive`).
        assert_eq!((found("bank"), found("fabrikam west"), found("contoso")), (1, 1, 1), "before the alter");
        let mut change = json!({"fields": [
            {"name": "title", "drop": true},
            {"name": "title", "type": "string", "stem": true, "token_separators": ["-"]},
        ]});
        m.alter_collection("c", &mut change).expect("alter");
        let field = c.state().schema.fields.iter().find(|f| f.name == "title").cloned().expect("title");
        assert!(field.stem && field.token_separators == vec!['-'], "{field:?}");
        // As after v31's two passes, the field added back comes last.
        let names: Vec<String> = c.state().schema.fields.iter().map(|f| f.name.clone()).collect();
        assert_eq!(names, vec!["cat", "title"]);
        assert_eq!((found("bank"), found("fabrikam west"), found("contoso")), (2, 2, 1), "after the alter");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// An index snapshot is written while writes go on (they wait only for its cut and its end): a restart from it
    /// finds the documents as they are, those changed, deleted or created while it was written included; a
    /// snapshot that fails leaves the one before it whole (its pre-images cover the writes made meanwhile).
    #[test]
    fn writes_go_on_while_an_index_snapshot_is_written() {
        let root = std::env::temp_dir().join(format!("ts-engine-snapshot-window-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let open = || {
            let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            Arc::new(CollectionManager::open(store, Some(&root)).expect("open"))
        };
        fn write(m: &CollectionManager, op: &str, docs: Vec<Value>) {
            let c = m.get("c").expect("collection");
            let mut lines: Vec<String> = docs.iter().map(Value::to_string).collect();
            let opts = ImportOptions {
                operation: IndexOperation::parse(op),
                dirty_values: "coerce_or_reject".into(),
                return_doc: false,
                return_id: false,
                remote: Default::default(),
            };
            c.add_many(&mut lines, "", &opts, m);
            assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{lines:?}");
        }
        fn delete(m: &CollectionManager, id: &str) {
            let c = m.get("c").expect("collection");
            let seq = c.doc_id_to_seq_id(id).expect("lookup").expect("present");
            c.remove_ids(&std::iter::once(seq).collect(), m).expect("delete");
        }
        // The index after a restart: which documents hold each title word, and the count.
        fn check(m: &CollectionManager, want: &[(&str, &str)]) {
            let c = m.get("c").expect("collection");
            let ix = c.index();
            assert_eq!((ix.seq_ids.len() as usize, c.num_documents() as usize), (want.len(), want.len()));
            for word in ["one", "two", "three", "four", "fresh", "again", "late", "gone", "window", "doomed"] {
                let mut found: Vec<String> = ix.text.get("title").and_then(|tf| tf.get(word)).map_or_default(|p| {
                    p.ids()
                        .map(|s| c.stored_by_seq(s).expect("stored")["id"].as_str().expect("id").to_string())
                        .collect()
                });
                found.sort();
                let mut expected: Vec<String> = want
                    .iter()
                    .filter(|(_, t)| t.split(' ').any(|w| w == word))
                    .map(|(id, _)| id.to_string())
                    .collect();
                expected.sort();
                assert_eq!(found, expected, "documents holding {word:?}");
            }
        }
        let m = open();
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}]})).expect("create");
        write(
            &m,
            "create",
            vec![
                json!({"id": "1", "title": "one"}),
                json!({"id": "2", "title": "two"}),
                json!({"id": "3", "title": "three gone"}),
                json!({"id": "4", "title": "four"}),
            ],
        );
        m.snapshot_all();
        write(&m, "upsert", vec![json!({"id": "1", "title": "one again"})]);

        // A snapshot with writes in its window.
        let mw = m.clone();
        *crate::collection::SNAPSHOT_WINDOW_WRITES.lock().expect("hook") = Some(Box::new(move || {
            write(&mw, "upsert", vec![json!({"id": "2", "title": "two window"})]);
            delete(&mw, "3");
            write(&mw, "create", vec![json!({"id": "5", "title": "fresh window"})]);
            write(&mw, "upsert", vec![json!({"id": "1", "title": "one window"})]);
        }));
        m.snapshot_all();
        write(&m, "upsert", vec![json!({"id": "4", "title": "four late"})]);
        let now = [("1", "one window"), ("2", "two window"), ("4", "four late"), ("5", "fresh window")];
        check(&m, &now);
        drop(m);
        let m = open();
        check(&m, &now);

        // A snapshot that fails, with writes in its window: the restart goes from the snapshot before.
        let mw = m.clone();
        *crate::collection::SNAPSHOT_WINDOW_WRITES.lock().expect("hook") = Some(Box::new(move || {
            write(&mw, "upsert", vec![json!({"id": "2", "title": "two doomed"})]);
            delete(&mw, "5");
        }));
        let not_a_dir = root.join("a-file");
        std::fs::write(&not_a_dir, b"x").expect("file");
        let c = m.get("c").expect("collection");
        assert!(c.snapshot_index(&not_a_dir.join("1.idx")).is_err(), "the snapshot path cannot be made");
        write(&m, "upsert", vec![json!({"id": "1", "title": "one again late"})]);
        let now = [("1", "one again late"), ("2", "two doomed"), ("4", "four late")];
        check(&m, &now);
        drop(c);
        drop(m);
        let m = open();
        check(&m, &now);
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    /// A document the store does not take fails (500) and is not indexed: searches never find a document the store
    /// does not hold, and a failed update leaves the old version in the index.
    #[test]
    fn a_document_the_store_refuses_is_not_indexed() {
        let root = std::env::temp_dir().join(format!("ts-engine-store-refuses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store.clone(), Some(&root)).expect("open");
        m.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}, {"name": "n", "type": "int32", "facet": true}]}))
            .expect("create");
        let c = m.get("c").expect("collection");
        let import = |op: &str, docs: &[Value]| -> Vec<String> {
            let mut lines: Vec<String> = docs.iter().map(Value::to_string).collect();
            let opts = ImportOptions {
                operation: IndexOperation::parse(op),
                dirty_values: "coerce_or_reject".into(),
                return_doc: false,
                return_id: false,
                remote: Default::default(),
            };
            c.add_many(&mut lines, "", &opts, &m);
            lines
        };
        let has = |term: &str| c.index().text.get("title").and_then(|tf| tf.get(term)).is_some();
        assert!(import("create", &[json!({"id": "1", "title": "old words", "n": 1})])[0].contains("\"success\":true"));

        store.refuse_writes(true);
        let out = import("create", &[json!({"id": "2", "title": "never stored", "n": 2})]);
        assert!(
            out[0].contains("\"success\":false")
                && out[0].contains("Could not write to on-disk storage.")
                && out[0].contains("500"),
            "{out:?}"
        );
        let out = import("upsert", &[json!({"id": "1", "title": "new words", "n": 3})]);
        assert!(out[0].contains("\"success\":false"), "{out:?}");
        assert_eq!((c.index().seq_ids.len(), c.num_documents()), (1, 1), "only the stored document is indexed");
        assert!(has("old") && !has("never") && !has("new"), "the failed create and update left the index as it was");
        assert_eq!(
            (
                c.index().facets["n"].occurrences("1"),
                c.index().facets["n"].occurrences("2"),
                c.index().facets["n"].occurrences("3")
            ),
            (1, 0, 0)
        );

        store.refuse_writes(false);
        assert!(import("create", &[json!({"id": "2", "title": "now stored", "n": 2})])[0].contains("\"success\":true"));
        assert_eq!((c.index().seq_ids.len(), c.num_documents()), (2, 2));
        assert!(has("now"));
        drop(c);
        drop(m);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
