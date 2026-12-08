//! A collection: its schema state, sequence ids, documents in the store and the write path
//! (v31 `Collection::to_doc`, `add_many`, `batch_index`, `get`, `remove`; src/collection.cpp).

use crate::flatten;

/// v31 `INTERNAL_REMOVE_BATCH_MAX` (core_api_utils.cpp:6): the most documents one removal batch takes.
pub const INTERNAL_REMOVE_BATCH_MAX: usize = 1000;

/// The documents whose text postings a removal takes out together (`Index::remove_text`): their distinct tokens are
/// held until then.
const REMOVE_TEXT_AT_ONCE: usize = 64;

mod alter;
use crate::merge;
use crate::references::{self, Peers};
use crate::snapshot::{self, SnapshotState};
use crate::validator::{self, DirtyValues, IndexOperation, ValidationSchema};
use anyhow::Result;
use roaring::RoaringBitmap;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use ts_query::filter::{ParseOptions, SearchSchema, parse_filter_query};
use ts_schema::{ApiError, ApiResult, CollectionSchema, Field};
use ts_search::{EvalContext, JoinContext};
use ts_store::{Batch, Store, keys};

/// Schema-derived lookups, rebuilt whenever fields change (v31 `Collection::init_index`, collection.cpp:8468).
#[derive(Clone)]
pub struct SchemaState {
    pub schema: CollectionSchema,
    /// v31 `search_schema`: concrete fields, `.*` and dynamic ones left out.
    pub search_fields: Vec<Field>,
    /// `search_fields` by name, for filters (built with them, not per search).
    pub search_schema: SearchSchema,
    /// `search_fields` in the iteration order of v31's `search_schema` (a `tsl::htrie_map`: `crate::htrie`), the
    /// order v31's validation checks a document's fields in, so the field an error names when several are wrong.
    pub search_fields_trie_order: Vec<Field>,
    pub dynamic_fields: Vec<(Field, regex::Regex)>,
    /// v31 `nested_fields` after `check_and_add_nested_field`.
    pub nested_fields: Vec<Field>,
    pub embedding_fields: Vec<String>,
    pub reference_fields: Vec<String>,
    /// The stemming dictionaries the fields' stemmers read (none: fields do not stem).
    pub stemming: Option<Arc<crate::stemming::StemDictionaries>>,
}

fn full_match(pattern: &str) -> regex::Regex {
    regex::Regex::new(&format!("^(?:{pattern})$"))
        .unwrap_or_else(|_| regex::Regex::new("$^").expect("never-matching regex"))
}

/// v31 `Collection::check_and_add_nested_field`.
fn check_and_add_nested_field(nested: &mut Vec<Field>, f: &Field) -> bool {
    if f.is_object() {
        let prefix = format!("{}.", f.name);
        nested.retain(|n| !n.name.starts_with(&prefix));
    }
    let parts = ts_schema::split_trimmed(&f.name, '.');
    if parts.len() == 1 {
        if nested.iter().all(|n| n.name != f.name) {
            nested.push(f.clone());
            return true;
        }
        return false;
    }
    let mut parent = String::new();
    for p in &parts {
        if !parent.is_empty() {
            parent.push('.');
        }
        parent.push_str(p);
        if nested.iter().any(|n| n.name == parent) {
            return false;
        }
    }
    match nested.iter_mut().find(|n| n.name == f.name) {
        Some(n) => *n = f.clone(),
        None => nested.push(f.clone()),
    }
    true
}

impl SchemaState {
    pub fn new(schema: CollectionSchema) -> Self {
        Self::with_stemming(schema, None)
    }

    /// A schema whose fields stem through `stemming`'s dictionaries.
    pub fn with_stemming(schema: CollectionSchema, stemming: Option<Arc<crate::stemming::StemDictionaries>>) -> Self {
        let mut s = SchemaState {
            search_fields: Vec::new(),
            search_schema: SearchSchema::default(),
            search_fields_trie_order: Vec::new(),
            dynamic_fields: Vec::new(),
            nested_fields: Vec::new(),
            embedding_fields: Vec::new(),
            reference_fields: Vec::new(),
            stemming,
            schema,
        };
        s.rebuild();
        s
    }

    fn rebuild(&mut self) {
        if let Some(dicts) = &self.stemming {
            for f in &mut self.schema.fields {
                f.stemmer = crate::stemming::stemmer_for(f, dicts);
            }
        }
        self.search_fields.clear();
        self.dynamic_fields.clear();
        self.nested_fields.clear();
        self.embedding_fields.clear();
        self.reference_fields.clear();
        for f in &self.schema.fields {
            if f.is_dynamic() {
                self.dynamic_fields.push((f.clone(), full_match(&f.name)));
                continue;
            }
            if f.name == ".*" {
                continue;
            }
            self.search_fields.push(f.clone());
            if f.nested {
                check_and_add_nested_field(&mut self.nested_fields, f);
            }
            if f.embed.get("from").is_some() {
                self.embedding_fields.push(f.name.clone());
            }
            if !f.reference.is_empty() {
                self.reference_fields.push(f.name.clone());
            }
        }
        self.search_schema = SearchSchema::new(self.search_fields.iter().cloned());
        let mut trie = crate::htrie::HtrieMap::new();
        for (i, f) in self.search_fields.iter().enumerate() {
            trie.emplace(&f.name, i);
        }
        self.search_fields_trie_order = trie.iter().into_iter().map(|(_, i)| self.search_fields[*i].clone()).collect();
        // v31 keeps them in a `spp::sparse_hash_map` (`reference_fields`), inserted in schema order; its
        // iteration order is the order references are populated in (`.ref`) and looked up.
        if self.reference_fields.len() > 1 {
            let mut m = crate::sparsepp::SppHashMap::new();
            for name in self.reference_fields.drain(..) {
                m.emplace(name, ());
            }
            self.reference_fields = m.iter().map(|(k, ())| k.clone()).collect();
        }
    }

    /// Collection-level token symbols and separators (single-byte strings, v31 `to_char_array`).
    pub fn index_settings(&self) -> OwnedSettings {
        let bytes = |v: &[String]| v.iter().filter(|s| s.len() == 1).map(|s| s.as_bytes()[0]).collect();
        OwnedSettings {
            symbols: bytes(&self.schema.symbols_to_index),
            separators: bytes(&self.schema.token_separators),
        }
    }

    pub fn search_field(&self, name: &str) -> Option<&Field> {
        self.search_fields.iter().find(|f| f.name == name)
    }

    pub fn has_auto_fields(&self) -> bool {
        !self.schema.fallback_field_type.is_empty() || !self.dynamic_fields.is_empty()
    }
}

/// `Collection::state_mut`: the write lock on the schema state, which changes a copy when a search still holds
/// the current version.
pub(crate) struct StateWrite<'a>(std::sync::RwLockWriteGuard<'a, Arc<SchemaState>>);

impl std::ops::Deref for StateWrite<'_> {
    type Target = SchemaState;
    fn deref(&self) -> &SchemaState {
        &self.0
    }
}

impl std::ops::DerefMut for StateWrite<'_> {
    fn deref_mut(&mut self) -> &mut SchemaState {
        Arc::make_mut(&mut self.0)
    }
}

/// Joins in `filter_by` (filter_result_iterator.cpp:1174).
struct Joins<'a> {
    coll: &'a Collection,
    state: &'a SchemaState,
    peers: &'a dyn Peers,
}

/// A filter's matches and, for those a join matched, their related documents per joined collection (v31
/// `filter_result_t`).
#[derive(Debug, Default, Clone)]
pub struct FilterResult {
    pub ids: RoaringBitmap,
    pub refs: HashMap<u32, ts_search::refs::Refs>,
}

impl FilterResult {
    /// Per joined collection, every related document of every result.
    pub fn joined(&self) -> HashMap<String, RoaringBitmap> {
        let mut out: HashMap<String, RoaringBitmap> = HashMap::new();
        for refs in self.refs.values() {
            for (name, r) in refs {
                out.entry(name.clone()).or_default().extend(r.docs.iter().copied());
            }
        }
        out
    }
}

impl JoinContext for Joins<'_> {
    fn document(&self, seq_id: u32) -> Option<Map<String, Value>> {
        self.coll.search_document(self.state, seq_id)
    }

    fn reference_field_to(&self, ref_collection: &str) -> Option<String> {
        references::reference_field_to(self.state, ref_collection, self.peers).map(|f| f.name)
    }

    fn canonical_name(&self, name: &str) -> Option<String> {
        self.peers.collection(name).map(|c| c.name())
    }

    fn reference_filter(
        &self,
        ref_name: &str,
        inner: &str,
        negate: bool,
        within: Option<&RoaringBitmap>,
    ) -> ApiResult<ts_search::FilterOut> {
        use ts_search::refs::{RefResult, Refs};
        let Some(ref_coll) = self.peers.collection(ref_name) else {
            return Err(ApiError::bad_request(format!("Referenced collection `{ref_name}` not found.")));
        };
        let ref_actual = ref_coll.name();
        // `$people.editor_id(...)`: through that reference field, whichever collection holds it (typesense#3034).
        let via = references::join_field(ref_name, self.peers);
        let wrap =
            |e: ApiError| ApiError::bad_request(format!("Failed to join on `{ref_name}` collection: {}", e.message));
        // The documents worked out: those in `within` (the rest of an `&&` drops the others).
        let all = match within {
            Some(w) => &self.coll.index().seq_ids & w,
            None => self.coll.index().seq_ids.clone(),
        };
        // This collection is referenced by `ref_coll` (v31 checks this direction first): each result's
        // related documents are those of `ref_coll` that match and point at it (`do_reference_filtering`,
        // index.cpp:1975).
        if let Some(f) = references::reference_field_to(
            &ref_coll.state(),
            &references::with_join_field(&self.state.schema.name, via),
            self.peers,
        ) {
            let inner_out = ref_coll.filter_out(inner, self.peers, true).map_err(wrap)?;
            if negate && !inner_out.refs.is_empty() {
                return Err(wrap(ApiError::bad_request("Left negate join cannot contain a nested join.")));
            }
            let helper = format!("{}{}", f.name, ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX);
            let rix = ref_coll.index();
            let mut per: std::collections::BTreeMap<u32, RefResult> = std::collections::BTreeMap::new();
            if let Some(m) = rix.reference.get(&helper) {
                for id in &inner_out.ids {
                    for v in m.get(id) {
                        if *v >= 0
                            && (*v as u64) < references::SENTINEL
                            && (within.is_none() || all.contains(*v as u32))
                        {
                            let nested = inner_out.refs.get(&id).cloned().unwrap_or_default();
                            per.entry(*v as u32).or_default().push(id, nested);
                        }
                    }
                }
            }
            if negate {
                // v31 `Join::negate_left_join`: the documents no match points at, each with every document of
                // `ref_coll` pointing at it.
                let matched: RoaringBitmap = per.keys().copied().collect();
                let ids = &all - &matched;
                let mut refs: HashMap<u32, Refs> = HashMap::new();
                if let Some(num) = rix.num.get(&helper) {
                    for d in &ids {
                        let children: Vec<u32> = num.get(i64::from(d)).iter().collect();
                        if !children.is_empty() {
                            let mut r = Refs::new();
                            r.insert(ref_actual.clone(), RefResult::new(children, f.is_array()));
                            refs.insert(d, r);
                        }
                    }
                }
                return Ok(ts_search::FilterOut { ids, refs, ..Default::default() });
            }
            // v31 marks the related documents of an array reference as an array (one still nests as an array),
            // except for a nested join (`aggregate_nested_references`).
            let is_array = f.is_array() && inner_out.refs.is_empty();
            let ids: RoaringBitmap = per.keys().copied().collect();
            let refs = per
                .into_iter()
                .map(|(d, mut r)| {
                    r.is_reference_array_field = is_array;
                    let mut m = Refs::new();
                    m.insert(ref_actual.clone(), r);
                    (d, m)
                })
                .collect();
            return Ok(ts_search::FilterOut { ids, refs, ..Default::default() });
        }
        // This collection references `ref_coll` (`do_filtering_with_reference_ids`, index.cpp:2333): each
        // result's related documents are the matches it references.
        if let Some(f) =
            references::reference_field_to(self.state, &references::with_join_field(&ref_actual, via), self.peers)
        {
            let inner_out = ref_coll.filter_out(inner, self.peers, true).map_err(wrap)?;
            let helper = format!("{}{}", f.name, ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX);
            let ix = self.coll.index();
            let mut per: std::collections::BTreeMap<u32, RefResult> = std::collections::BTreeMap::new();
            match (within, ix.reference.get(&helper)) {
                // Fewer candidates than matches: each candidate's references, those that match, ascending (the
                // order the walk below gives).
                (Some(_), Some(col)) if all.len() < inner_out.ids.len() => {
                    for d in &all {
                        let mut rs: Vec<u32> = col
                            .get(d)
                            .iter()
                            .filter(|v| **v >= 0 && (**v as u64) < references::SENTINEL)
                            .map(|v| *v as u32)
                            .filter(|r| inner_out.ids.contains(*r))
                            .collect();
                        rs.sort_unstable();
                        rs.dedup();
                        for r in rs {
                            let nested = inner_out.refs.get(&r).cloned().unwrap_or_default();
                            per.entry(d).or_default().push(r, nested);
                        }
                    }
                }
                // The helper field's numeric index maps each referenced seq_id to the documents holding it.
                _ => {
                    if let Some(num) = ix.num.get(&helper) {
                        for r in &inner_out.ids {
                            let mut docs = num.get(i64::from(r));
                            if within.is_some() {
                                docs &= &all;
                            }
                            for d in &docs {
                                let nested = inner_out.refs.get(&r).cloned().unwrap_or_default();
                                per.entry(d).or_default().push(r, nested);
                            }
                        }
                    }
                }
            }
            if negate {
                // Deviation: v31 ignores `!` in this direction (filter_result_iterator.cpp:1217), so
                // `!$Coll(...)` matched like `$Coll(...)`; here it is the documents that do not reference a match.
                let matched: RoaringBitmap = per.keys().copied().collect();
                return Ok(ts_search::FilterOut::from_ids(&all - &matched));
            }
            let ids: RoaringBitmap = per.keys().copied().collect();
            let refs = per
                .into_iter()
                .map(|(d, r)| {
                    let mut m = Refs::new();
                    m.insert(ref_actual.clone(), r);
                    (d, m)
                })
                .collect();
            return Ok(ts_search::FilterOut { ids, refs, ..Default::default() });
        }
        Err(ApiError::bad_request(match via {
            Some(f) => {
                format!("Failed to join on `{ref_actual}`: `{f}` is not a reference field between the two collections.")
            }
            None => format!("Failed to join on `{ref_actual}`: No reference field found."),
        }))
    }
}

pub struct OwnedSettings {
    pub symbols: Vec<u8>,
    pub separators: Vec<u8>,
}

impl OwnedSettings {
    pub fn as_ref(&self) -> ts_index::IndexSettings<'_> {
        ts_index::IndexSettings { symbols_to_index: &self.symbols, token_separators: &self.separators }
    }
}

/// Tests: writes made by the next index snapshot between its cut and its files (the window).
#[cfg(test)]
pub(crate) static SNAPSHOT_WINDOW_WRITES: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

/// The pre-images a write saved with a document's change: the current snapshot's, the one being written's.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PreImaged {
    current: bool,
    window: bool,
}

/// One input line on its way through `add_many` (v31 `index_record`).
struct Record {
    position: usize,
    seq_id: u32,
    doc: Map<String, Value>,
    old_doc: Map<String, Value>,
    new_doc: Map<String, Value>,
    del_doc: Map<String, Value>,
    points: i64,
    is_update: bool,
    operation: IndexOperation,
    dirty_values: DirtyValues,
    result: Result<(), ApiError>,
    /// v31 `index_record::embedding_res`: why the document could not be embedded.
    embedding_error: Option<Value>,
    /// The fields its keys added to the schema (`detect_new_fields`), taken out again when it fails.
    new_fields: Vec<String>,
    /// The declared `auto`/`string*` fields its new fields of the same name replaced, with their places, put back
    /// when it fails.
    replaced: Vec<(usize, Field)>,
    /// A write to a stored document left out of the index (`unindexed`): the whole new version is indexed as a new
    /// document (typesense#3066).
    repair: bool,
}

pub struct ImportOptions {
    pub operation: IndexOperation,
    pub dirty_values: String,
    pub return_doc: bool,
    pub return_id: bool,
    /// `remote_embedding_batch_size`, `remote_embedding_timeout_ms`, `remote_embedding_num_tries`.
    pub remote: crate::remote_embed::RemoteOpts,
}

impl ImportOptions {
    /// `operation` with every other option at its default (no `dirty_values`, nothing returned, v31's remote
    /// embedding settings).
    pub fn new(operation: IndexOperation) -> Self {
        ImportOptions {
            operation,
            dirty_values: String::new(),
            return_doc: false,
            return_id: false,
            remote: Default::default(),
        }
    }
}

pub struct Collection {
    pub id: u32,
    /// The schema and what is derived from it, shared: a search takes the current version without copying it, a
    /// change makes the next one (`state_mut`).
    state: RwLock<Arc<SchemaState>>,
    store: Arc<Store>,
    next_seq_id: AtomicU32,
    /// Sequence ids an import took whose `$CS_` counter increment is not written yet: it goes into the batch that
    /// writes the documents (`store_records`), one increment per batch instead of a store write per document.
    seq_ids_unwritten: AtomicU32,
    num_documents: AtomicU64,
    /// One writer at a time per collection, as v31's batched indexer.
    write_lock: Mutex<()>,
    /// The current index version (D1): a search takes it and keeps it, never waiting for a write; a write makes the
    /// next version from a clone (which shares all but what it changes) and publishes it (`update_index`).
    index: RwLock<Arc<ts_index::Index>>,
    /// One index update at a time (writes hold `write_lock` too; a few schema steps do not).
    index_writer: Mutex<()>,
    /// The index snapshot this index started from and the changes since (`snapshot` module).
    snap: Mutex<SnapshotState>,
    /// One index snapshot of this collection at a time; a checkpoint or a drop holds it too, so none writes its
    /// files meanwhile. Taken before `write_lock`.
    snapshot_lock: Mutex<()>,
    /// v31's alter bookkeeping (`alter_in_progress`, `validated_docs`, `altered_docs`, `alter_history`).
    alter_status: Mutex<alter::AlterStatus>,
    /// Copies of this collection's f32 vector files under way (`hold_vector_slots`): while there is one, a
    /// new vector does not take a hidden node's slot, so the copy sees every slot as it was.
    vector_copies: AtomicU32,
    /// Stored documents left out of the index because they no longer validate (typesense#3066; v31 leaves them out
    /// without a word: GET finds them, searches do not). Logged at load, counted in the summary
    /// (`num_unindexed_documents`), kept in the store (`$UX`) across index snapshots; a full upsert indexes one
    /// again, a delete removes it.
    unindexed: Mutex<RoaringBitmap>,
}

/// Holds the collection's vector slots (as `VectorSlotsHeld`) for the life of a borrow: an index snapshot being
/// written.
struct VectorSlotsInUse<'a>(&'a AtomicU32);

impl<'a> VectorSlotsInUse<'a> {
    fn hold(count: &'a AtomicU32) -> Self {
        count.fetch_add(1, Ordering::AcqRel);
        VectorSlotsInUse(count)
    }
}

impl Drop for VectorSlotsInUse<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Holds a collection's vector slots as they are while it lives (`Collection::hold_vector_slots`).
pub struct VectorSlotsHeld(Arc<Collection>);

impl VectorSlotsHeld {
    pub fn collection_id(&self) -> u32 {
        self.0.id
    }
}

impl Drop for VectorSlotsHeld {
    fn drop(&mut self) {
        self.0.vector_copies.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A filter's evaluation settings (`Collection::evaluate_filter`).
struct FilterCtx<'a> {
    peers: &'a dyn Peers,
    validate_field_names: bool,
    max_filter_by_candidates: usize,
    budget: Option<&'a ts_search::budget::Budget>,
}

impl Collection {
    pub const COLLECTION_SEARCH_FIELDS_KEY: &'static str = "fields";

    /// v31 `Collection::SEQ_ID_PREFIX`.
    pub const SEQ_ID_PREFIX: &'static str = keys::SEQ_ID_PREFIX;

    /// v31 `Collection::get_meta_key(name)`: `$CM_<name>`.
    pub fn get_meta_key(name: impl AsRef<str>) -> String {
        keys::meta_key(name.as_ref())
    }

    /// v31 `Collection::get_next_seq_id_key(name)`: `$CS_<name>`.
    pub fn get_next_seq_id_key(name: impl AsRef<str>) -> String {
        keys::next_seq_id_key(name.as_ref())
    }

    pub fn new(schema: CollectionSchema, store: Arc<Store>, next_seq_id: u32, num_documents: u64) -> Self {
        Self::with_stemming(schema, store, next_seq_id, num_documents, None)
    }

    /// A collection whose fields stem through `stemming`'s dictionaries.
    pub fn with_stemming(
        schema: CollectionSchema,
        store: Arc<Store>,
        next_seq_id: u32,
        num_documents: u64,
        stemming: Option<Arc<crate::stemming::StemDictionaries>>,
    ) -> Self {
        Self {
            id: schema.id,
            state: RwLock::new(Arc::new(SchemaState::with_stemming(schema, stemming))),
            store,
            next_seq_id: AtomicU32::new(next_seq_id),
            seq_ids_unwritten: AtomicU32::new(0),
            num_documents: AtomicU64::new(num_documents),
            write_lock: Mutex::new(()),
            index: RwLock::new(Arc::new(ts_index::Index::new())),
            index_writer: Mutex::new(()),
            snap: Mutex::new(SnapshotState::default()),
            snapshot_lock: Mutex::new(()),
            alter_status: Mutex::new(alter::AlterStatus::default()),
            vector_copies: AtomicU32::new(0),
            unindexed: Mutex::new(RoaringBitmap::new()),
        }
    }

    /// From now until the guard drops, no vector written in place in this collection's f32 files: a copy of
    /// them (a snapshot's) is under way and must find the slots its index snapshot covers unchanged.
    pub fn hold_vector_slots(self: &Arc<Self>) -> VectorSlotsHeld {
        self.vector_copies.fetch_add(1, Ordering::AcqRel);
        VectorSlotsHeld(self.clone())
    }

    /// Whether a batch's vectors may take hidden nodes' slots (no copy of the f32 files under way).
    pub(crate) fn vector_slots_free(&self) -> bool {
        self.vector_copies.load(Ordering::Acquire) == 0
    }

    /// The collections this one's reference fields point to, as written (`Coll` of `Coll.field`).
    pub fn reference_targets(&self) -> Vec<String> {
        let st = self.state.read().expect("schema lock");
        st.search_fields
            .iter()
            .filter(|f| !f.reference.is_empty())
            .map(|f| f.reference.split_once('.').map_or(f.reference.as_str(), |(t, _)| t).to_string())
            .collect()
    }

    pub fn name(&self) -> String {
        self.state.read().expect("schema lock").schema.name.clone()
    }

    /// v31 `update_synonym_sets`, with the meta write of `update_collection_synonym_sets`.
    pub fn set_synonym_sets(&self, sets: Vec<String>) {
        let mut st = self.state_mut();
        st.schema.synonym_sets = sets;
        let meta = st.schema.meta_json(st.schema.fields_meta_json());
        let _ = self.store.insert(keys::meta_key(&st.schema.name), ts_json::to_string(&meta));
    }

    /// v31 `update_curation_sets`, with the meta write of `update_collection_curation_sets`.
    pub fn set_curation_sets(&self, sets: Vec<String>) {
        let mut st = self.state_mut();
        st.schema.curation_sets = sets;
        let meta = st.schema.meta_json(st.schema.fields_meta_json());
        let _ = self.store.insert(keys::meta_key(&st.schema.name), ts_json::to_string(&meta));
    }

    /// v31 `Collection::update_metadata` + the meta record (`update_collection_metadata`).
    /// v31 `update_collection_metadata` (collection_manager.cpp:4519): the stored meta read back and its
    /// `metadata` set to what was given, an empty object included (created with none, v31 stores none).
    pub fn set_metadata(&self, metadata: Value) -> ApiResult<()> {
        let mut st = self.state_mut();
        st.schema.metadata = metadata.clone();
        let key = keys::meta_key(&st.schema.name);
        let mut meta = match self.store.get_string(&key) {
            Ok(Some(text)) => ts_json::nl::parse(text.as_bytes())
                .unwrap_or_else(|_| st.schema.meta_json(st.schema.fields_meta_json())),
            _ => st.schema.meta_json(st.schema.fields_meta_json()),
        };
        if let Value::Object(m) = &mut meta {
            m.insert("metadata".into(), metadata);
        }
        self.store
            .insert(key, ts_json::to_string(&meta))
            .map_err(|_| ApiError::bad_request("failed to insert into store."))
    }

    pub fn schema(&self) -> CollectionSchema {
        self.state.read().expect("schema lock").schema.clone()
    }

    pub fn state(&self) -> Arc<SchemaState> {
        self.state.read().expect("schema lock").clone()
    }

    /// The schema state to change, under the write lock (copied first when a search still holds it).
    pub(crate) fn state_mut(&self) -> StateWrite<'_> {
        StateWrite(self.state.write().expect("schema lock"))
    }

    pub fn num_documents(&self) -> u64 {
        self.num_documents.load(Ordering::Relaxed)
    }

    pub fn summary_json(&self) -> Value {
        let mut summary = self.state.read().expect("schema lock").schema.summary_json(self.num_documents());
        let unindexed = self.num_unindexed();
        if unindexed > 0
            && let Some(m) = summary.as_object_mut()
        {
            m.insert("num_unindexed_documents".into(), json!(unindexed));
        }
        summary
    }

    /// How many stored documents are left out of the index (typesense#3066).
    pub fn num_unindexed(&self) -> u64 {
        self.unindexed.lock().expect("unindexed").len()
    }

    /// The set of stored documents left out of the index, written to the store as it changes.
    fn set_unindexed(&self, ids: RoaringBitmap) {
        let mut cur = self.unindexed.lock().expect("unindexed");
        if *cur == ids {
            return;
        }
        Self::persist_unindexed(&self.store, self.id, &ids);
        *cur = ids;
    }

    fn persist_unindexed(store: &Store, collection_id: u32, ids: &RoaringBitmap) {
        let key = keys::unindexed_key(collection_id);
        if ids.is_empty() {
            let _ = store.remove(&key);
        } else {
            let mut bytes = Vec::with_capacity(ids.serialized_size());
            if ids.serialize_into(&mut bytes).is_ok() {
                let _ = store.insert(&key, bytes);
            }
        }
    }

    /// The set as stored (empty when absent or unreadable).
    fn stored_unindexed(&self) -> RoaringBitmap {
        match self.store.get(keys::unindexed_key(self.id)) {
            Ok(Some(b)) => RoaringBitmap::deserialize_from(&b[..]).unwrap_or_default(),
            _ => RoaringBitmap::new(),
        }
    }

    /// Takes `seq_ids` out of the set; answers those that were in it.
    fn take_unindexed(&self, seq_ids: impl Iterator<Item = u32>) -> RoaringBitmap {
        let mut cur = self.unindexed.lock().expect("unindexed");
        if cur.is_empty() {
            return RoaringBitmap::new();
        }
        let taken: RoaringBitmap = seq_ids.filter(|s| cur.contains(*s)).collect();
        if !taken.is_empty() {
            *cur -= &taken;
            Self::persist_unindexed(&self.store, self.id, &cur);
        }
        taken
    }

    fn is_unindexed(&self, seq_id: u32) -> bool {
        self.unindexed.lock().expect("unindexed").contains(seq_id)
    }

    /// Which of `seq_ids` are left out of the index (one lock; nothing to look at when there are none).
    fn unindexed_among(&self, seq_ids: impl Iterator<Item = u32>) -> RoaringBitmap {
        let cur = self.unindexed.lock().expect("unindexed");
        if cur.is_empty() {
            return RoaringBitmap::new();
        }
        seq_ids.filter(|s| cur.contains(*s)).collect()
    }

    /// Logs the stored documents a load left out of the index: the first 100 with their reason, then how many more.
    fn log_unindexed(name: &str, failed: &[(u32, String, String)]) {
        for (seq_id, id, reason) in failed.iter().take(100) {
            eprintln!("collection {name}: document `{id}` (sequence ID {seq_id}) is stored but not indexed: {reason}");
        }
        if failed.len() > 100 {
            eprintln!("collection {name}: {} more documents are stored but not indexed", failed.len() - 100);
        }
    }

    /// v31 `get_next_seq_id()`: the next sequence id, taken.
    pub fn take_next_seq_id(&self) -> u32 {
        self.next_seq_id(&self.name())
    }

    /// v31 `get_next_seq_id`: bumps the persisted `$CS_<name>` counter and returns the current value.
    fn next_seq_id(&self, name: &str) -> u32 {
        let _ = self.store.db().merge(keys::next_seq_id_key(name), keys::serialize_u32(1));
        self.next_seq_id.fetch_add(1, Ordering::SeqCst)
    }

    /// `next_seq_id` for an import's document: the counter's increment is written with the batch that stores the
    /// documents (a store write per document was 6% of an import, all on its one thread). A batch that writes nothing
    /// leaves its increments for the next; ids taken by documents never written may be given again after a restart,
    /// as nothing holds them.
    fn next_import_seq_id(&self) -> u32 {
        self.seq_ids_unwritten.fetch_add(1, Ordering::SeqCst);
        self.next_seq_id.fetch_add(1, Ordering::SeqCst)
    }

    pub fn doc_id_to_seq_id(&self, id: &str) -> ApiResult<Option<u32>> {
        match self.store.get_string(keys::doc_id_key(self.id, id)) {
            Ok(Some(s)) => Ok(Some(s.trim().parse::<u32>().unwrap_or(0))),
            Ok(None) => Ok(None),
            Err(_) => Err(ApiError::new(500, "Error while fetching the document.")),
        }
    }

    /// The `store: false` fields whose values are kept in the document's `$NS` record (typesense#2434): indexed ones
    /// the index cannot drop by document id (vectors, geopoints and geopolygons it can).
    fn kept_unstored(state: &SchemaState) -> Vec<&str> {
        state
            .schema
            .fields
            .iter()
            .filter(|f| !f.store && f.index && f.num_dim == 0 && !f.is_geopoint() && !f.is_geopolygon())
            .map(|f| f.name.as_str())
            .collect()
    }

    /// Adds `raw`'s kept `store: false` values to `doc` (a stored value of the same name wins).
    fn merge_unstored(doc: &mut Map<String, Value>, raw: &[u8]) {
        if let Ok(Value::Object(m)) = serde_json::from_slice::<Value>(raw) {
            for (k, v) in m {
                doc.entry(k).or_insert(v);
            }
        }
    }

    /// `doc` (stored at `seq_id`) with its kept `store: false` values: what the index holds of it.
    fn add_unstored(&self, state: &SchemaState, seq_id: u32, doc: &mut Map<String, Value>) {
        if Self::kept_unstored(state).is_empty() {
            return;
        }
        if let Ok(Some(raw)) = self.store.get(keys::unstored_key(self.id, seq_id)) {
            Self::merge_unstored(doc, &raw);
        }
    }

    fn parse_stored(raw: &[u8]) -> Option<Map<String, Value>> {
        match serde_json::from_slice::<Value>(raw) {
            Ok(Value::Object(m)) => Some(m),
            _ => None,
        }
    }

    /// `parse_stored` converting only the top-level keys `keys` keeps; the other values are skipped unparsed
    /// (`IgnoredAny` checks their syntax without building strings or converting numbers).
    fn parse_stored_keys(raw: &[u8], keys: Option<&crate::prune::StoredKeys>) -> Option<Map<String, Value>> {
        let Some(keys) = keys.filter(|k| !k.all()) else { return Self::parse_stored(raw) };
        struct Kept<'k, 'a>(&'k crate::prune::StoredKeys<'a>);
        impl<'de> serde::de::Visitor<'de> for Kept<'_, '_> {
            type Value = Map<String, Value>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                let mut out = Map::new();
                while let Some(key) = m.next_key::<String>()? {
                    if self.0.keep(&key) {
                        let v: Value = m.next_value()?;
                        out.insert(key, v);
                    } else {
                        m.next_value::<serde::de::IgnoredAny>()?;
                    }
                }
                Ok(out)
            }
        }
        let mut de = serde_json::Deserializer::from_slice(raw);
        let doc = serde::Deserializer::deserialize_map(&mut de, Kept(keys)).ok()?;
        de.end().ok()?;
        Some(doc)
    }

    /// The stored document `raw` as its removal from the index reads it: each vector of a top-level vector field
    /// (`vectors`: name and dimensions) is zeros, unread (a vector is taken out of its index by the document alone;
    /// its numbers were most of an article's JSON, and most of a delete's time parsing it). The zeros keep the
    /// document valid for the schema, so the same document serves as its pre-image (`put_pre_image`): a restart
    /// takes it out of a loaded index without reading the vector either.
    fn parse_stored_for_removal(raw: &[u8], vectors: &[(&str, usize)]) -> Option<Map<String, Value>> {
        if vectors.is_empty() {
            return Self::parse_stored(raw);
        }
        struct Removal<'v, 'a>(&'v [(&'a str, usize)]);
        impl<'de> serde::de::Visitor<'de> for Removal<'_, '_> {
            type Value = Map<String, Value>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                let mut out = Map::new();
                while let Some(key) = m.next_key::<String>()? {
                    let v = match self.0.iter().find(|(name, _)| *name == key) {
                        Some(&(_, dims)) => match m.next_value::<Option<serde::de::IgnoredAny>>()? {
                            Some(_) => Value::Array(vec![Value::from(0); dims]),
                            None => Value::Null,
                        },
                        None => m.next_value()?,
                    };
                    out.insert(key, v);
                }
                Ok(out)
            }
        }
        let mut de = serde_json::Deserializer::from_slice(raw);
        let doc = serde::Deserializer::deserialize_map(&mut de, Removal(vectors)).ok()?;
        de.end().ok()?;
        Some(doc)
    }

    /// v31 `get_document_from_store`: the stored document, flattened (as for an update) unless `raw`.
    pub fn document_from_store(&self, state: &SchemaState, seq_id: u32, raw: bool) -> ApiResult<Map<String, Value>> {
        self.document_from_store_keys(state, seq_id, raw, None)
    }

    /// `document_from_store` with only the top-level keys `stored_keys` keeps (None: all).
    pub fn document_from_store_keys(
        &self,
        state: &SchemaState,
        seq_id: u32,
        raw: bool,
        stored_keys: Option<&crate::prune::StoredKeys>,
    ) -> ApiResult<Map<String, Value>> {
        let bytes = self
            .store
            .get(keys::seq_id_key(self.id, seq_id))
            .map_err(|_| ApiError::new(500, format!("Error while fetching JSON document for sequence ID: {seq_id}")))?
            .ok_or_else(|| {
                ApiError::not_found(format!("Could not locate the JSON document for sequence ID: {seq_id}"))
            })?;
        let mut doc = Self::parse_stored_keys(&bytes, stored_keys).ok_or_else(|| {
            ApiError::new(500, format!("Error while parsing stored document with sequence ID: {seq_id}"))
        })?;
        if !raw && state.schema.enable_nested_fields {
            let _ = flatten::flatten_doc(&mut doc, &state.nested_fields, &[], true);
        }
        Ok(doc)
    }

    /// v31 `Collection::to_doc` (collection.cpp:797): parses one line and finds or assigns its sequence id.
    /// Returns (document, seq_id, is_new); a failed line keeps the document parsed so far.
    fn to_doc(&self, line: &str, op: IndexOperation, id: &str) -> (Map<String, Value>, Result<(u32, bool), ApiError>) {
        let value = match ts_json::nl::parse(line.as_bytes()) {
            Ok(v) => v,
            Err(e) => return (Map::new(), Err(ApiError::bad_request(format!("Bad JSON: {e}")))),
        };
        let Value::Object(mut doc) = value else {
            return (Map::new(), Err(ApiError::bad_request("Bad JSON: not a properly formed document.")));
        };
        if doc.contains_key("id") && !id.is_empty() && doc["id"] != json!(id) {
            return (
                doc,
                Err(ApiError::bad_request("The `id` of the resource does not match the `id` in the JSON body.")),
            );
        }
        if !doc.contains_key("id") && !id.is_empty() {
            doc.insert("id".into(), json!(id));
        }
        if doc.get("id") == Some(&json!("")) {
            return (doc, Err(ApiError::bad_request("The `id` should not be empty.")));
        }
        let Some(doc_id) = doc.get("id").cloned() else {
            if op == IndexOperation::Update {
                return (doc, Err(ApiError::bad_request("For update, the `id` key must be provided.")));
            }
            let seq_id = self.next_import_seq_id();
            doc.insert("id".into(), json!(seq_id.to_string()));
            return (doc, Ok((seq_id, true)));
        };
        let Value::String(doc_id) = doc_id else {
            return (doc, Err(ApiError::bad_request("Document's `id` field should be a string.")));
        };
        match self.store.get_string(keys::doc_id_key(self.id, &doc_id)) {
            Err(_) => (
                doc,
                Err(ApiError::new(500, format!("Error fetching the sequence key for document with id: {doc_id}"))),
            ),
            Ok(Some(seq)) => {
                if op == IndexOperation::Create {
                    return (doc, Err(ApiError::new(409, format!("A document with id {doc_id} already exists."))));
                }
                (doc, Ok((seq.trim().parse::<u32>().unwrap_or(0), false)))
            }
            Ok(None) => {
                if op == IndexOperation::Update {
                    return (doc, Err(ApiError::not_found(format!("Could not find a document with id: {doc_id}"))));
                }
                let seq_id = self.next_import_seq_id();
                (doc, Ok((seq_id, true)))
            }
        }
    }

    /// v31 `Collection::add_many` (collection.cpp:1070). `lines` are replaced by their result lines.
    /// Returns the number imported and, when exactly one record went through the last batch, that document.
    pub fn add_many(
        &self,
        lines: &mut [String],
        id: &str,
        opts: &ImportOptions,
        peers: &dyn Peers,
    ) -> (usize, Option<Map<String, Value>>) {
        let _w = self.write_lock.lock().expect("write lock");
        let dirty_values =
            DirtyValues::parse(&opts.dirty_values, self.state.read().expect("schema lock").has_auto_fields());
        let mut records: Vec<Record> = Vec::new();
        let mut batch_ids: HashSet<String> = HashSet::new();
        let mut num_indexed = 0usize;
        let mut single_doc = None;
        const INDEX_BATCH_SIZE: usize = 1000;
        let n = lines.len();
        let mut i = 0usize;
        while i < n {
            let state = self.state();
            let (doc, parsed) = self.to_doc(&lines[i], opts.operation, id);
            let mut rec = Record {
                position: i,
                seq_id: parsed.as_ref().map_or(0, |p| p.0),
                doc,
                old_doc: Map::new(),
                new_doc: Map::new(),
                del_doc: Map::new(),
                points: 0,
                is_update: false,
                operation: opts.operation,
                dirty_values,
                result: Ok(()),
                embedding_error: None,
                new_fields: Vec::new(),
                replaced: Vec::new(),
                repair: false,
            };
            let mut repeated = false;
            match parsed {
                Err(e) => rec.result = Err(e),
                Ok((_, is_new)) => {
                    let doc_id = rec.doc["id"].as_str().unwrap_or("").to_string();
                    repeated = batch_ids.contains(&doc_id);
                    if !repeated {
                        rec.is_update = !is_new;
                        rec.repair = rec.is_update && self.is_unindexed(rec.seq_id);
                        if rec.is_update {
                            rec.old_doc = self.document_from_store(&state, rec.seq_id, false).unwrap_or_default();
                            self.add_unstored(&state, rec.seq_id, &mut rec.old_doc);
                        }
                        batch_ids.insert(doc_id);
                        let needs_detection = !state.schema.fallback_field_type.is_empty()
                            || !state.dynamic_fields.is_empty()
                            || !state.nested_fields.is_empty()
                            || !state.reference_fields.is_empty();
                        if needs_detection {
                            match self.detect_new_fields(&state, &mut rec.doc, rec.dirty_values, rec.is_update, peers) {
                                Ok(new_fields) => (rec.new_fields, rec.replaced) = self.add_new_fields(new_fields),
                                Err(e) => rec.result = Err(e),
                            }
                        }
                    }
                }
            }
            if !repeated {
                records.push(rec);
            }
            // A repeated id flushes the batch first and the same line is handled again (v31 `i--`).
            if (i + 1).is_multiple_of(INDEX_BATCH_SIZE) || i == n - 1 || repeated {
                num_indexed += self.batch_index(&mut records, lines, opts, peers);
                self.drop_fields_of_failed(&records);
                if records.len() == 1 {
                    let r = &records[0];
                    let mut d = if r.is_update { r.new_doc.clone() } else { r.doc.clone() };
                    flatten::remove_flat_fields(&mut d);
                    flatten::remove_reference_helper_fields(&mut d);
                    single_doc = Some(d);
                }
                records.clear();
                batch_ids.clear();
            }
            if !repeated {
                i += 1;
            }
        }
        (num_indexed, single_doc)
    }

    /// v31 `Collection::detect_new_fields` (collection.cpp:8363): each top-level key not in the schema becomes a
    /// field when a dynamic field's pattern matches it (its definition, renamed) or the schema has a fallback
    /// type (`.*`), typed by `resolve_field_type`; then nested fields are flattened and reference helper fields
    /// filled. Keys are taken in nlohmann's order (sorted).
    ///
    /// With several matching patterns, the first in v31's `dynamic_fields` order wins (a `std::unordered_map`
    /// filled in schema order, walked in libstdc++'s order: `cxx_unordered`).
    fn detect_new_fields(
        &self,
        state: &SchemaState,
        doc: &mut Map<String, Value>,
        dirty_values: DirtyValues,
        is_update: bool,
        peers: &dyn Peers,
    ) -> ApiResult<Vec<Field>> {
        let mut new_fields: Vec<Field> = Vec::new();
        if !state.schema.fallback_field_type.is_empty() || !state.dynamic_fields.is_empty() {
            let mut keys: Vec<String> =
                doc.keys().filter(|k| *k != "id" && state.search_field(k).is_none()).cloned().collect();
            keys.sort();
            let mut by_name = crate::cxx_unordered::CxxUnorderedMap::new();
            for (i, (f, _)) in state.dynamic_fields.iter().enumerate() {
                if !by_name.contains_key(&f.name) {
                    by_name.insert(f.name.clone(), i);
                }
            }
            let dynamic_order: Vec<&(Field, regex::Regex)> =
                by_name.into_ordered().into_iter().map(|(_, i)| &state.dynamic_fields[i]).collect();
            for key in keys {
                let Some(value) = doc.get(&key) else { continue };
                let mut new_field = Field { optional: true, ..Field::new(&key, ts_schema::types::STRING, false) };
                let mut found_dynamic_field = false;
                let mut skip_field = false;
                for (dynamic_field, re) in dynamic_order.iter().map(|d| (&d.0, &d.1)) {
                    if re.is_match(&key) {
                        // Dynamic field names with `.*` in them are refused (only `.*` itself is a key).
                        if key != ".*" && key.contains(".*") {
                            skip_field = true;
                            break;
                        }
                        new_field = Field {
                            name: key.clone(),
                            from_dynamic: dynamic_field.name.clone(),
                            ..dynamic_field.clone()
                        };
                        found_dynamic_field = true;
                        if value.is_object() && dynamic_field.name.find(".*") == Some(key.len()) {
                            // `price.*` (float) matching `price.USD`: a top-level `price` is the object.
                            new_field.nested = true;
                            new_field.type_ = ts_schema::types::OBJECT.to_string();
                            new_field.sort = false;
                        }
                        break;
                    }
                }
                if skip_field || (!found_dynamic_field && state.schema.fallback_field_type.is_empty()) {
                    continue;
                }
                self.resolve_field_type(
                    new_field,
                    &key,
                    doc,
                    dirty_values,
                    found_dynamic_field,
                    state,
                    &mut new_fields,
                )?;
            }
        }
        if state.schema.enable_nested_fields {
            let mut nested = state.nested_fields.clone();
            for f in new_fields.iter().filter(|f| f.nested) {
                check_and_add_nested_field(&mut nested, f);
            }
            let flattened = flatten::flatten_doc(doc, &nested, &state.dynamic_fields, is_update)?;
            for f in flattened {
                if state.search_field(&f.name).is_none() {
                    check_and_add_nested_field(&mut nested, &f);
                    new_fields.push(f);
                }
            }
        }
        references::populate_reference_helper_fields(doc, state, peers, is_update)?;
        Ok(new_fields)
    }

    /// v31 `Collection::resolve_field_type` (collection.cpp:8280): the new field's type — the dynamic field's or
    /// the fallback type as given, or detected from the value (`auto`), or `string`/`string[]` (`string*`); a
    /// value that has no type is dropped (null on an optional field; `DROP` dirty values) or refused. Numeric
    /// fields are sortable. A nested field is added only with nested fields enabled.
    #[allow(clippy::too_many_arguments)]
    fn resolve_field_type(
        &self,
        mut new_field: Field,
        key: &str,
        doc: &mut Map<String, Value>,
        dirty_values: DirtyValues,
        found_dynamic_field: bool,
        state: &SchemaState,
        new_fields: &mut Vec<Field>,
    ) -> ApiResult<()> {
        if !new_field.index {
            return Ok(());
        }
        let test_field_type =
            if found_dynamic_field { new_field.type_.clone() } else { state.schema.fallback_field_type.clone() };
        if test_field_type == ts_schema::types::AUTO || test_field_type == "string*" {
            if key == ".*" {
                return Ok(());
            }
            let value = &doc[key];
            let Some(field_type) = value_type(value) else {
                if value.is_null() && new_field.optional {
                    doc.remove(key);
                    return Ok(());
                }
                if value.is_object() || value.as_array().is_some_and(Vec::is_empty) {
                    return Ok(());
                }
                if matches!(dirty_values, DirtyValues::Reject | DirtyValues::CoerceOrReject) {
                    return Err(ApiError::bad_request(format!("Type of field `{key}` is invalid.")));
                }
                doc.remove(key);
                return Ok(());
            };
            if test_field_type == ts_schema::types::AUTO {
                new_field.type_ = field_type;
                if new_field.is_object() {
                    new_field.nested = true;
                }
            } else if value.is_array() {
                new_field.type_ = ts_schema::types::STRING_ARRAY.to_string();
            } else {
                new_field.type_ = ts_schema::types::STRING.to_string();
            }
        } else {
            new_field.type_ = test_field_type;
        }
        if new_field.is_num_sort_field() {
            new_field.sort = true;
        }
        if state.schema.enable_nested_fields || !new_field.nested {
            new_fields.push(new_field);
        }
        Ok(())
    }

    /// v31 `get_filter_ids`: the sequence ids matching `filter_query`, or None for an empty filter.
    pub fn filter_ids_opt(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
    ) -> ApiResult<Option<RoaringBitmap>> {
        Ok(self.filter(filter_query, peers, validate_field_names)?.map(|r| r.ids))
    }

    /// v31 `filter::parse_filter_query` against this collection's schema: the filter tree, `None` for an
    /// empty filter.
    pub fn parse_filter(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
    ) -> ApiResult<Option<ts_query::filter::FilterNode>> {
        let state = self.state();
        let exists = |n: &str| peers.collection(n).is_some();
        let opts =
            ParseOptions { validate_field_names, max_ops: peers.limits().filter_by_max_ops, ..Default::default() };
        parse_filter_query(filter_query, &state.search_schema, &exists, &opts)
    }

    /// The filter's matches with the documents each join matched; `None` for an empty filter. Prefix values
    /// expand to v31's default `max_filter_by_candidates` (4).
    pub fn filter(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
    ) -> ApiResult<Option<FilterResult>> {
        self.filter_with(filter_query, peers, validate_field_names, ts_query::params::DEFAULT_FILTER_BY_CANDIDATES)
    }

    /// `filter` with the search's `max_filter_by_candidates`.
    pub fn filter_with(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
        max_filter_by_candidates: usize,
    ) -> ApiResult<Option<FilterResult>> {
        self.filter_searching(filter_query, peers, validate_field_names, max_filter_by_candidates, None)
    }

    /// `filter_with` for a search: its text expressions (`field:(…)`) stop with the search's time budget.
    pub fn filter_searching(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
        max_filter_by_candidates: usize,
        budget: Option<&ts_search::budget::Budget>,
    ) -> ApiResult<Option<FilterResult>> {
        let ctx = FilterCtx { peers, validate_field_names, max_filter_by_candidates, budget };
        self.evaluate_filter(
            filter_query,
            &ctx,
            |_| false,
            |node, c| {
                let out = ts_search::evaluate_with_refs(node, c)?;
                Ok(Some(FilterResult { ids: out.ids, refs: out.refs }))
            },
        )
    }

    /// `filter_with` evaluated among `within` only (the result is the whole filter's within `within`, the errors
    /// the same); `Ok(None)` unless every leaf compares a number or bool (`ts_search::numeric_only`).
    pub fn filter_within(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
        max_filter_by_candidates: usize,
        within: &RoaringBitmap,
    ) -> ApiResult<Option<RoaringBitmap>> {
        let ctx = FilterCtx { peers, validate_field_names, max_filter_by_candidates, budget: None };
        self.evaluate_filter(filter_query, &ctx, ts_search::joins_another, |node, c| {
            if !ts_search::numeric_only(node, c) {
                return Ok(None);
            }
            Ok(Some(ts_search::evaluate_within(node, c, within)?.ids))
        })
    }

    /// The filter's matches among `within` only, reading only those documents; `Ok(None)` when a leaf's result
    /// depends on the documents it is given (`ts_search::candidate_independent`) and the whole filter is needed.
    pub fn filter_among(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
        within: &RoaringBitmap,
    ) -> ApiResult<Option<RoaringBitmap>> {
        let ctx = FilterCtx {
            peers,
            validate_field_names,
            max_filter_by_candidates: ts_query::params::DEFAULT_FILTER_BY_CANDIDATES,
            budget: None,
        };
        self.evaluate_filter(filter_query, &ctx, ts_search::joins_another, |node, c| {
            if !ts_search::candidate_independent(node, c) {
                return Ok(None);
            }
            Ok(Some(ts_search::evaluate_within(node, c, within)?.ids))
        })
    }

    /// About how many documents the filter matches (`ts_search::estimate`: ranges count as the whole collection) when
    /// `filter_within` can evaluate it among candidates; `Ok(None)` when it cannot.
    pub fn lazy_filter_estimate(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
        max_filter_by_candidates: usize,
    ) -> ApiResult<Option<u64>> {
        let ctx = FilterCtx { peers, validate_field_names, max_filter_by_candidates, budget: None };
        self.evaluate_filter(filter_query, &ctx, ts_search::joins_another, |node, c| {
            Ok(ts_search::numeric_only(node, c).then(|| ts_search::estimate(node, c)))
        })
    }

    /// The filter parsed (`Ok(None)` when empty or `skip` turns it away), its ids resolved, and evaluated by `eval` in
    /// the collection's context: the index as it is, the search schema, the settings, the joins.
    fn evaluate_filter<R>(
        &self,
        filter_query: &str,
        ctx: &FilterCtx<'_>,
        skip: impl Fn(&ts_query::filter::FilterNode) -> bool,
        eval: impl FnOnce(&ts_query::filter::FilterNode, &EvalContext<'_>) -> ApiResult<Option<R>>,
    ) -> ApiResult<Option<R>> {
        let state = self.state();
        let Some(mut node) = self.parse_filter(filter_query, ctx.peers, ctx.validate_field_names)? else {
            return Ok(None);
        };
        if skip(&node) {
            return Ok(None);
        }
        node.resolve_ids(&mut |doc_id| self.doc_id_to_seq_id(doc_id).ok().flatten().map(|s| s.to_string()));
        let settings = state.index_settings();
        let joins = Joins { coll: self, state: &state, peers: ctx.peers };
        let ix = self.index();
        let c = EvalContext {
            index: &ix,
            schema: &state.search_schema,
            symbols: &settings.symbols,
            separators: &settings.separators,
            join: &joins,
            validate_field_names: ctx.validate_field_names,
            max_filter_by_candidates: ctx.max_filter_by_candidates,
            budget: ctx.budget,
        };
        eval(&node, &c)
    }

    /// The filter's matches with their join references (an empty filter matches nothing), for a join on this
    /// collection from another one.
    pub fn filter_out(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
    ) -> ApiResult<ts_search::FilterOut> {
        Ok(self.filter(filter_query, peers, validate_field_names)?.map_or_default(|r| ts_search::FilterOut {
            ids: r.ids,
            refs: r.refs,
            ..Default::default()
        }))
    }

    /// v31 `Collection::parse_search_query` (collection.cpp:5479) with the collection's settings: `symbols`
    /// and `separators` are the most weighted field's (the collection's when empty); `stopwords_set` names a
    /// stopword set (v31 only logs a missing one); no stemmer (v31's `nullptr` argument).
    #[allow(clippy::too_many_arguments)]
    pub fn parse_search_query(
        &self,
        query: &str,
        locale: &str,
        already_segmented: bool,
        stopwords_set: &str,
        symbols: &[char],
        separators: &[char],
        peers: &dyn Peers,
    ) -> ts_search::text::ParsedQuery {
        let settings = self.state().index_settings();
        let ascii = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
        let (symbols, separators) = (ascii(symbols), ascii(separators));
        let stopwords = if stopwords_set.is_empty() { None } else { peers.stopwords(stopwords_set) };
        let o = ts_search::text::QueryOptions {
            locale,
            symbols: if symbols.is_empty() { &settings.symbols } else { &symbols },
            separators: if separators.is_empty() { &settings.separators } else { &separators },
            stopwords: stopwords.as_ref(),
            already_segmented,
            stemmer: None,
            as_written: false,
        };
        ts_search::text::parse_search_query(query, &o)
    }

    /// Like `filter_ids_opt`; an empty filter matches nothing.
    pub fn filter_ids(
        &self,
        filter_query: &str,
        peers: &dyn Peers,
        validate_field_names: bool,
    ) -> ApiResult<RoaringBitmap> {
        Ok(self.filter_ids_opt(filter_query, peers, validate_field_names)?.unwrap_or_default())
    }

    /// Adds the fields `detect_new_fields` found to the schema; answers the names it added and the declared fields
    /// they replaced: a field declared `auto` or `string*` by its own name leaves the schema when a document gives
    /// it its type (typesense#2653; v31 kept both, so the schema listed the name twice).
    fn add_new_fields(&self, new_fields: Vec<Field>) -> (Vec<String>, Vec<(usize, Field)>) {
        if new_fields.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut st = self.state_mut();
        let mut added = Vec::new();
        let mut replaced = Vec::new();
        for f in new_fields {
            if st.search_field(&f.name).is_none() {
                if let Some(pos) =
                    st.schema.fields.iter().position(|d| d.name == f.name && (d.is_auto() || d.is_string_star()))
                {
                    replaced.push((pos, st.schema.fields.remove(pos)));
                }
                added.push(f.name.clone());
                st.schema.fields.push(f);
            }
        }
        let changed = !added.is_empty();
        if changed {
            st.rebuild();
            let meta = st.schema.meta_json(st.schema.fields_meta_json());
            let _ = self.store.insert(keys::meta_key(&st.schema.name), ts_json::to_string(&meta));
            // v31 `Index::refresh_schemas` (index.cpp:7877): every document indexed so far misses a new field
            // that tracks missing values.
            let tracked: Vec<String> =
                st.search_fields.iter().filter(|f| f.track_missing_values).map(|f| f.name.clone()).collect();
            let fields: Vec<Field> = st.search_fields.clone();
            drop(st);
            self.update_index(|ix| {
                ix.add_fields(&fields);
                let all = ix.seq_ids.clone();
                for name in tracked {
                    ix.missing.entry(name).or_insert_with(|| all.clone());
                }
            });
        }
        (added, replaced)
    }

    /// Takes out of the schema the fields that only failed documents added (deviation from v31, whose
    /// `detect_new_fields` keeps them: a rejected document leaves its other keys in the schema; v31's own
    /// `DISABLED_SchemaUpdateShouldBeAtomicForAllFields` asks for this). A field stays when a document of the batch
    /// that went in holds it.
    fn drop_fields_of_failed(&self, records: &[Record]) {
        let failed: Vec<&String> =
            records.iter().filter(|r| r.result.is_err()).flat_map(|r| r.new_fields.iter()).collect();
        if failed.is_empty() {
            return;
        }
        let used = |name: &str| {
            let top = name.split('.').next().unwrap_or(name);
            records
                .iter()
                .filter(|r| r.result.is_ok())
                .any(|r| [&r.doc, &r.new_doc].iter().any(|d| d.contains_key(name) || d.contains_key(top)))
        };
        let gone: Vec<&String> = failed.into_iter().filter(|n| !used(n)).collect();
        if gone.is_empty() {
            return;
        }
        let mut st = self.state_mut();
        let dropped: Vec<Field> = st.schema.fields.iter().filter(|f| gone.contains(&&f.name)).cloned().collect();
        st.schema.fields.retain(|f| !gone.contains(&&f.name));
        // The declared fields they replaced come back, in their places.
        let mut back: Vec<&(usize, Field)> = records
            .iter()
            .filter(|r| r.result.is_err())
            .flat_map(|r| r.replaced.iter())
            .filter(|(_, d)| gone.contains(&&d.name))
            .collect();
        back.sort_by_key(|(pos, _)| *pos);
        for (pos, d) in back {
            let at = (*pos).min(st.schema.fields.len());
            st.schema.fields.insert(at, d.clone());
        }
        st.rebuild();
        let meta = st.schema.meta_json(st.schema.fields_meta_json());
        let _ = self.store.insert(keys::meta_key(&st.schema.name), ts_json::to_string(&meta));
        drop(st);
        self.update_index(|ix| {
            for f in &dropped {
                ix.drop_field(f);
            }
        });
    }

    /// v31 `Collection::batch_index` + `Index::validate_and_preprocess` (index.cpp:522): validate, merge updates,
    /// write to the store and produce the result lines.
    fn batch_index(
        &self,
        records: &mut [Record],
        lines: &mut [String],
        opts: &ImportOptions,
        peers: &dyn Peers,
    ) -> usize {
        let state = self.state();
        let embedding_refs: Vec<&Field> =
            state.search_fields.iter().filter(|f| state.embedding_fields.contains(&f.name)).collect();
        let vs = ValidationSchema {
            fields: &state.search_fields_trie_order,
            default_sorting_field: &state.schema.default_sorting_field,
            embedding_fields: &embedding_refs,
            fallback_field_type: &state.schema.fallback_field_type,
        };
        let in_schema = |n: &str| state.search_field(n).is_some();
        let mut num_indexed = 0;
        for rec in records.iter_mut() {
            if rec.result.is_ok() && rec.operation != IndexOperation::Delete {
                merge::handle_doc_ops(&state.search_fields, &mut rec.doc, &rec.old_doc);
                let r = validator::validate_index_in_memory(
                    &mut rec.doc,
                    &vs,
                    rec.operation,
                    rec.is_update,
                    rec.dirty_values,
                    true,
                );
                if let Err(e) = r {
                    rec.result = Err(e);
                } else if rec.is_update {
                    let ch = merge::get_doc_changes(
                        rec.operation,
                        &in_schema,
                        &state.embedding_fields,
                        &rec.doc,
                        &rec.old_doc,
                    );
                    rec.new_doc = ch.new_doc;
                    rec.doc = ch.update_doc;
                    rec.del_doc = ch.del_doc;
                    if rec.repair {
                        // Its new version goes into the index whole, as a new document: it must hold every field a
                        // new one needs (a partial update of it is refused while the stored part is not valid).
                        let mut whole = rec.new_doc.clone();
                        match validator::validate_index_in_memory(
                            &mut whole,
                            &vs,
                            IndexOperation::Create,
                            false,
                            rec.dirty_values,
                            true,
                        ) {
                            Ok(()) => {
                                rec.new_doc.clone_from(&whole);
                                rec.doc = whole;
                                rec.del_doc = Map::new();
                            }
                            Err(e) => rec.result = Err(e),
                        }
                    }
                }
                // Not read again (the changes are in `new_doc` and `del_doc`): a batch held each stored document
                // twice to its end (+15 MB for an update of 1,000 documents).
                rec.old_doc = Map::new();
            }
            if rec.result.is_ok() {
                // v31 `GeoPolygonIndex::addPolygon` fails the document when its polygon is not valid.
                for f in state.search_fields.iter().filter(|f| f.is_geopolygon()) {
                    let Some(Value::Array(a)) = rec.doc.get(&f.name) else { continue };
                    let coords: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
                    if let Err(e) = ts_index::geo::PolygonIndex::default().add(&coords, rec.seq_id) {
                        rec.result = Err(ApiError::bad_request(e));
                        break;
                    }
                }
            }
            if rec.result.is_ok() {
                // v31 `validate_and_preprocess` (index.cpp:613): points from the document, or the value already
                // in the sort index, or INT64_MIN.
                let dsf = &state.schema.default_sorting_field;
                rec.points = if rec.doc.contains_key(dsf) {
                    ts_index::points_from_doc(&rec.doc, dsf)
                } else {
                    self.index().sort.get(dsf).and_then(|m| m.get(rec.seq_id)).unwrap_or(i64::MIN)
                };
            }
        }
        if !state.embedding_fields.is_empty() {
            self.embed_fields(&state, records, opts.remote, peers);
        }
        // The documents as stored are kept for an answer that shows them (`return_doc`, `return_id`, a single
        // document's): a batch held one more copy of each document to its end (~5 MB per 1,000 documents).
        let keep_stored = opts.return_doc || opts.return_id || records.len() == 1;
        let (stored, indexed_new) = self.store_records(&state, records, &state.schema.name, keep_stored);
        // A merged document is not read again unless the answer shows it, a field tracks missing values
        // (`update_missing`), or a failed document's new fields are checked against it (`drop_fields_of_failed`):
        // let go here, it no longer sits beside the batch's tokens (~5 MB per 1,000 documents).
        if !keep_stored
            && !state.search_fields.iter().any(|f| f.track_missing_values)
            && records.iter().all(|r| r.new_fields.is_empty())
        {
            for rec in records.iter_mut() {
                rec.new_doc = Map::new();
            }
        }
        {
            // v31 `batch_memory_index` (index.cpp:642). The documents are tokenized before (in parallel), the
            // next index version made and published (searches keep theirs meanwhile), and the new vectors linked
            // into their graphs after, while searches run (no other writer runs: `write_lock`).
            use rayon::prelude::*;
            let settings = state.index_settings();
            let mut analyzed: Vec<(u32, Option<ts_index::Analyzed>, ts_index::Analyzed)> = records
                .par_iter()
                .filter(|r| r.result.is_ok())
                .map(|rec| {
                    let s = settings.as_ref();
                    if rec.is_update && !rec.repair {
                        let (del, ins) =
                            ts_index::Index::analyze_update(&rec.del_doc, &rec.doc, &state.search_fields, &s);
                        (rec.seq_id, Some(del), ins)
                    } else {
                        (rec.seq_id, None, ts_index::Index::analyze_insert(&rec.doc, &state.search_fields, &s))
                    }
                })
                .collect();
            // The batch's postings grouped by term (one dictionary lookup per term under the lock).
            let mut text = ts_index::TextBatch::default();
            // In ascending id order: each term's postings are appended to.
            let mut by_id: Vec<usize> = (0..analyzed.len()).collect();
            by_id.sort_unstable_by_key(|&i| analyzed[i].0);
            for i in by_id {
                let (seq_id, _, ins) = &mut analyzed[i];
                text.take(*seq_id, ins, &state.search_fields);
            }
            let links = self.update_index(|ix| {
                for (rec, (_, del, ins)) in records.iter().filter(|r| r.result.is_ok()).zip(analyzed) {
                    if let Some(del) = del {
                        ix.remove_analyzed(rec.seq_id, &rec.del_doc, &state.search_fields, true, del);
                    }
                    let is_update = rec.is_update && !rec.repair;
                    ix.insert_analyzed(rec.seq_id, &rec.doc, &state.search_fields, rec.points, is_update, ins);
                    let final_doc = if rec.is_update { &rec.new_doc } else { &rec.doc };
                    ix.update_missing(rec.seq_id, final_doc, &state.search_fields);
                }
                ix.apply_text(text);
                ix.grow_vectors(self.vector_slots_free())
            });
            self.index().link_vectors(&links);
        }

        for (rec, stored) in records.iter_mut().zip(stored) {
            let mut res = Map::new();
            // The answer shows the document as stored (v31 removes the flattened and unstored fields before it
            // writes, and answers with what is left).
            if let Some(stored) = stored {
                if rec.is_update {
                    rec.new_doc = stored;
                } else {
                    rec.doc = stored;
                }
            }
            match &rec.result {
                Ok(()) => {
                    res.insert("success".into(), json!(true));
                    num_indexed += 1;
                    let d = if rec.is_update { &rec.new_doc } else { &rec.doc };
                    if opts.return_doc {
                        res.insert("document".into(), Value::Object(d.clone()));
                    }
                    if opts.return_id {
                        res.insert("id".into(), d.get("id").cloned().unwrap_or(Value::Null));
                    }
                }
                Err(e) => {
                    res.insert("success".into(), json!(false));
                    res.insert("error".into(), json!(e.message));
                    res.insert("code".into(), json!(e.code));
                    if opts.return_doc {
                        res.insert("document".into(), json!(lines[rec.position]));
                    }
                    if opts.return_id
                        && let Some(id) = rec.doc.get("id")
                    {
                        res.insert("id".into(), id.clone());
                    }
                    if let Some(ee) = &rec.embedding_error {
                        res.insert("error".into(), ee.get("error").cloned().unwrap_or(Value::Null));
                        res.insert("embedding_error".into(), ee.clone());
                    }
                }
            }
            lines[rec.position] = ts_json::to_string(&Value::Object(res));
        }
        let repaired = self.take_unindexed(records.iter().filter(|r| r.repair && r.result.is_ok()).map(|r| r.seq_id));
        self.num_documents.fetch_add(indexed_new + repaired.len(), Ordering::Relaxed);
        num_indexed -= self.update_async_references(&state, records, lines, peers);
        num_indexed
    }

    /// Writes the batch's valid documents to the store, before they are indexed: a document the store did not take
    /// fails (500) and never reaches the index. (v31 indexes first and, when the write fails, takes the document out
    /// of the index again and restores the old version; searches could meanwhile find a document the store never
    /// held, and here a failed write left it in the index for good.) The documents go in one write (v31 writes each
    /// on its own; one write per batch spares a write-ahead log append per document), so they all fail together.
    /// Each is stored without its flattened and unstored fields, removed from a copy: the index still reads them.
    /// Answers the stored forms (None for a record not written) and how many documents are new; a failure is logged
    /// once per batch, with the store's error.
    fn store_records(
        &self,
        state: &SchemaState,
        records: &mut [Record],
        name: &str,
        keep: bool,
    ) -> (Vec<Option<Map<String, Value>>>, u64) {
        let unstored: Vec<&str> = state.schema.fields.iter().filter(|f| !f.store).map(|f| f.name.as_str()).collect();
        let kept = Self::kept_unstored(state);
        let mut stored = Vec::with_capacity(records.len());
        let mut batch = Batch::default();
        // The records in `batch`, with the pre-images that went in too.
        let mut pending: Vec<(usize, PreImaged)> = Vec::new();
        let mut failed: Option<(usize, String)> = None;
        for (i, rec) in records.iter_mut().enumerate() {
            if rec.result.is_err() {
                stored.push(None);
                continue;
            }
            let mut doc = if rec.is_update { rec.new_doc.clone() } else { rec.doc.clone() };
            flatten::remove_flat_fields(&mut doc);
            // The kept `store: false` values go to the document's `$NS` record (none: the record goes).
            let mut hidden = Map::new();
            for f in &unstored {
                if let Some(v) = doc.remove(*f)
                    && kept.contains(f)
                {
                    hidden.insert((*f).to_string(), v);
                }
            }

            let doc = Value::Object(doc);
            let body = ts_json::to_string(&doc);
            let Value::Object(doc) = doc else { unreachable!("built as an object") };
            if rec.is_update {
                match self.pre_image_into(&mut batch, rec.seq_id) {
                    Ok(pre) => pending.push((i, pre)),
                    Err(e) => {
                        rec.result = Err(ApiError::new(500, "Could not write to on-disk storage."));
                        failed.get_or_insert_with(|| (0, e.to_string())).0 += 1;
                        stored.push(None);
                        continue;
                    }
                }
            } else {
                batch.put(
                    keys::doc_id_key(self.id, doc.get("id").and_then(Value::as_str).unwrap_or("")),
                    rec.seq_id.to_string(),
                );
                pending.push((i, PreImaged::default()));
            }
            batch.put(keys::seq_id_key(self.id, rec.seq_id), body);
            if !hidden.is_empty() {
                batch.put(keys::unstored_key(self.id, rec.seq_id), ts_json::to_string(&Value::Object(hidden)));
            } else if rec.is_update && !kept.is_empty() {
                batch.delete(keys::unstored_key(self.id, rec.seq_id));
            }
            stored.push(keep.then_some(doc));
        }
        let mut indexed_new = 0u64;
        if !pending.is_empty() {
            let taken = self.seq_ids_unwritten.swap(0, Ordering::SeqCst);
            if taken > 0 {
                batch.merge(keys::next_seq_id_key(name), keys::serialize_u32(taken));
            }
            let written = self.store.write(batch);
            if written.is_err() {
                self.seq_ids_unwritten.fetch_add(taken, Ordering::SeqCst);
            }
            match written {
                Ok(()) => {
                    for &(i, pre) in &pending {
                        if !records[i].is_update {
                            indexed_new += 1;
                        }
                        self.note_written(records[i].seq_id, pre);
                    }
                }
                Err(e) => {
                    for &(i, _) in &pending {
                        records[i].result = Err(ApiError::new(500, "Could not write to on-disk storage."));
                        stored[i] = None;
                    }
                    failed.get_or_insert_with(|| (0, e.to_string())).0 += pending.len();
                }
            }
        }
        if let Some((n, e)) = failed {
            eprintln!("collection {name}: {n} documents not written to the store (they fail with 500): {e}");
        }
        (stored, indexed_new)
    }

    /// v31 `Index::update_async_references` (index.cpp:1236), run by `batch_index` for each new document: the
    /// documents of other collections whose async reference (`async_reference: true`) names this document's
    /// value get its sequence id in their helper field. A value that is not unique here fails the document
    /// (it leaves the index and the store; v31 keeps it in the store). Returns how many documents failed.
    fn update_async_references(
        &self,
        state: &SchemaState,
        records: &mut [Record],
        lines: &mut [String],
        peers: &dyn Peers,
    ) -> usize {
        let name = state.schema.name.clone();
        // (referenced field here, referencing collection, its field), by referencing collection name.
        let mut links: Vec<(String, Arc<Collection>, Field)> = Vec::new();
        for c in peers.collections() {
            if std::ptr::eq(Arc::as_ptr(&c), self) {
                continue;
            }
            let cs = c.state();
            for f in cs.search_fields.iter().filter(|f| f.is_async_reference) {
                if let Some((coll, field)) = f.reference.split_once('.')
                    && (coll == name || peers.resolve(coll) == name)
                {
                    links.push((field.to_string(), c.clone(), f.clone()));
                }
            }
        }
        if links.is_empty() {
            return 0;
        }
        links.sort_by(|a, b| a.1.name().cmp(&b.1.name()).then_with(|| a.2.name.cmp(&b.2.name)));
        let mut failed = 0;
        for rec in records.iter_mut().filter(|r| r.result.is_ok() && !r.is_update) {
            for (ref_field, c, f) in &links {
                let Some(v) = rec.doc.get(ref_field) else { continue };
                let mut values: Vec<String> = Vec::new();
                let scalar = |x: &Value| -> Option<String> {
                    match x {
                        Value::String(s) => Some(s.clone()),
                        Value::Number(n) if n.is_i64() || n.is_u64() => Some(n.to_string()),
                        _ => None,
                    }
                };
                let filter_value = match v {
                    Value::Array(a) => {
                        values.extend(a.iter().filter_map(scalar));
                        format!("[{}]", values.join(","))
                    }
                    x => match scalar(x) {
                        Some(s) => {
                            values.push(s.clone());
                            s
                        }
                        None => continue,
                    },
                };
                if values.is_empty() {
                    continue;
                }
                let fail = |msg: String| {
                    ApiError::bad_request(format!(
                        "Error while updating async reference field `{}` of collection `{}`: {msg}",
                        f.name,
                        c.name()
                    ))
                };
                // The value must be unique in this collection.
                let unique = match self.filter_ids(&format!("{ref_field}:={filter_value}"), peers, true) {
                    Ok(ids) => ids.len() <= 1,
                    Err(_) => continue,
                };
                let result = if unique {
                    c.set_async_reference(f, &format!("{}:= {filter_value}", f.name), &values, rec.seq_id, peers)
                        .map_err(|e| fail(e.message))
                } else {
                    Err(fail(format!(
                        "The value `{filter_value}` of the field `{ref_field}` is not unique in `{name}` collection."
                    )))
                };
                if let Err(e) = result {
                    self.remove_failed_new_doc(state, rec);
                    let mut res = Map::new();
                    res.insert("success".into(), json!(false));
                    res.insert("error".into(), json!(e.message));
                    res.insert("code".into(), json!(e.code));
                    lines[rec.position] = ts_json::to_string(&Value::Object(res));
                    rec.result = Err(e);
                    failed += 1;
                    break;
                }
            }
        }
        failed
    }

    /// Takes a new document that failed after it was indexed and stored back out of both.
    fn remove_failed_new_doc(&self, state: &SchemaState, rec: &Record) {
        self.update_index(|ix| {
            ix.remove(rec.seq_id, &rec.doc, &state.search_fields, false, &state.index_settings().as_ref());
        });
        let mut batch = Batch::default();
        batch.delete(keys::doc_id_key(self.id, rec.doc["id"].as_str().unwrap_or("")));
        batch.delete(keys::seq_id_key(self.id, rec.seq_id));
        if !Self::kept_unstored(state).is_empty() {
            batch.delete(keys::unstored_key(self.id, rec.seq_id));
        }
        if self.store.write(batch).is_ok() {
            self.num_documents.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// v31 `Collection::update_async_references_with_lock` (collection.cpp:260): the documents matching
    /// `filter` point their helper of `field` at `ref_seq_id` (an array reference at the elements whose
    /// value is in `values`).
    pub fn set_async_reference(
        &self,
        field: &Field,
        filter: &str,
        values: &[String],
        ref_seq_id: u32,
        peers: &dyn Peers,
    ) -> ApiResult<()> {
        let ids = self.filter_ids(filter, peers, false)?;
        if ids.is_empty() {
            return Ok(());
        }
        let helper = format!("{}{}", field.name, ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX);
        let state = self.state();
        let object_array = references::object_array_member(field, &state);
        let mut lines: Vec<String> = Vec::new();
        for seq_id in &ids {
            let Ok(existing) = self.document_from_store(&state, seq_id, true) else { continue };
            let id = existing.get("id").cloned().unwrap_or(Value::Null);
            let mut update = Map::new();
            update.insert("id".into(), id.clone());
            if let Some((parent, member)) = object_array {
                // Not in v31, which fails here: the pairs whose object holds one of `values` point at the document.
                let Some(Value::Array(helpers)) = existing.get(&helper) else {
                    return Err(ApiError::bad_request(format!(
                        "Expected document `id: {}` to have `{helper}` array field.",
                        id.as_str().unwrap_or("")
                    )));
                };
                let mut new_helpers = helpers.clone();
                for (j, i, value) in references::object_pair_values(&existing, helpers, parent, member) {
                    if values.contains(&value) {
                        new_helpers[j] = json!([i, ref_seq_id]);
                    }
                }
                if &new_helpers != helpers {
                    update.insert(helper.clone(), Value::Array(new_helpers));
                    lines.push(ts_json::to_string(&Value::Object(update)));
                }
                continue;
            }
            // A nested field is not a key of the stored document; its helper alone is updated.
            if let Some(v) = existing.get(&field.name) {
                update.insert(field.name.clone(), v.clone());
            }
            if !field.is_array() {
                update.insert(helper.clone(), json!(ref_seq_id));
                lines.push(ts_json::to_string(&Value::Object(update)));
                continue;
            }
            let (Some(Value::Array(vals)), Some(Value::Array(helpers))) =
                (existing.get(&field.name), existing.get(&helper))
            else {
                return Err(ApiError::bad_request(format!(
                    "Expected document `id: {}` to have `{}` and `{helper}` array fields.",
                    id.as_str().unwrap_or(""),
                    field.name
                )));
            };
            if vals.len() != helpers.len() {
                return Err(ApiError::bad_request(format!(
                    "Expected document `id: {}` to have equal count of elements in `{}` field and `{helper}` field.",
                    id.as_str().unwrap_or(""),
                    field.name
                )));
            }
            let mut new_helpers = helpers.clone();
            let mut changed = false;
            for (j, v) in vals.iter().enumerate() {
                let s = match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => continue,
                };
                if values.contains(&s) {
                    new_helpers[j] = json!(ref_seq_id);
                    changed = true;
                }
            }
            if changed {
                update.insert(helper.clone(), Value::Array(new_helpers));
                lines.push(ts_json::to_string(&Value::Object(update)));
            }
        }
        if !lines.is_empty() {
            let opts = ImportOptions::new(IndexOperation::Update);
            self.add_many(&mut lines, "", &opts, peers);
        }
        Ok(())
    }

    /// v31 `Index::batch_embed_fields` (index.cpp:8400) with the update rule of `validate_and_preprocess`
    /// (index.cpp:578): a new document is embedded unless it brings the vector; an update is embedded
    /// again, from the merged document, when it changes one of the `embed.from` fields. The vector goes into
    /// the document indexed and stored, as v31 stores it.
    ///
    /// Deviations (v31 leaves a vector that no longer matches the document):
    /// - an update that changes a `from` field while an optional `from` field is in neither document: v31
    ///   marks it failed ("One or more of the fields to embed is missing in the both the old and new
    ///   documents"), then `index_success()` overwrites that and the old vector stays; here the merged
    ///   document is embedded from the fields it has, as an insert would be;
    /// - an upsert that only drops a `from` field: v31 keeps the vector of the old text; here it is
    ///   embedded again, and a document left with no `from` value loses its vector;
    /// - the model cannot be loaded: v31 indexes the documents without their vector and answers success;
    ///   here they fail with the model's error.
    fn embed_fields(
        &self,
        state: &SchemaState,
        records: &mut [Record],
        remote: crate::remote_embed::RemoteOpts,
        peers: &dyn Peers,
    ) {
        for name in &state.embedding_fields {
            let Some(field) = state.search_field(name) else { continue };
            let from: Vec<&str> =
                field.embed["from"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let wanted: Vec<usize> = records
                .iter()
                .enumerate()
                .filter(|(_, r)| r.result.is_ok() && r.operation != IndexOperation::Delete && !r.doc.contains_key(name))
                .filter(|(_, r)| {
                    !r.is_update || from.iter().any(|f| r.doc.contains_key(*f) || r.del_doc.contains_key(*f))
                })
                .map(|(i, _)| i)
                .collect();
            if wanted.is_empty() {
                continue;
            }
            let model_config = field.embed.get("model_config").cloned().unwrap_or(Value::Null);
            if model_config.get("personalization_type").is_some() {
                self.embed_personalization_field(state, field, &model_config, records, &wanted, peers);
                continue;
            }
            let embedder = match peers.embedder(&model_config, field.num_dim) {
                Ok(e) => e,
                Err(e) => {
                    for i in wanted {
                        records[i].result = Err(e.clone());
                    }
                    continue;
                }
            };
            let prefix = crate::embedders::prefix(&model_config, &embedder, false);
            let mut ids = Vec::new();
            let mut texts = Vec::new();
            let mut image_ids = Vec::new();
            let mut images = Vec::new();
            for i in wanted {
                let r = &mut records[i];
                let doc = if r.is_update { &r.new_doc } else { &r.doc };
                let doc_images = crate::embedders::embed_images(field, &state.search_fields, doc);
                let has_images = !doc_images.is_empty();
                for img in doc_images {
                    image_ids.push(i);
                    images.push(img);
                }
                match crate::embedders::embed_text(field, &state.search_fields, doc, &prefix) {
                    Some(t) => {
                        ids.push(i);
                        texts.push(t);
                    }
                    None if r.is_update && !has_images => {
                        if let Some(old) = r.new_doc.remove(name) {
                            r.del_doc.insert(name.clone(), old);
                        }
                    }
                    None => {}
                }
            }
            // v31: the images first, through the model's image embedder; a model without one fails every
            // document of the batch and embeds nothing more.
            let image_results = if images.is_empty() {
                Vec::new()
            } else {
                match embedder.embed_images(&images) {
                    Some(r) => r,
                    None => {
                        let model_name = model_config.get("model_name").and_then(Value::as_str).unwrap_or("");
                        let e = ApiError::bad_request(format!("Could not find image embedder for model: {model_name}"));
                        for r in records.iter_mut() {
                            r.result = Err(e.clone());
                        }
                        return;
                    }
                }
            };
            let text_results = if texts.is_empty() { Vec::new() } else { embedder.embed_documents(&texts, remote) };
            // v31 `process_embed_results`: a document's text and image vectors (in that order) averaged.
            let mut vectors: Vec<(usize, Vec<Vec<f32>>)> = Vec::new();
            for (i, res) in ids.into_iter().zip(text_results).chain(image_ids.into_iter().zip(image_results)) {
                let r = &mut records[i];
                match res {
                    Ok(v) => match vectors.iter_mut().find(|(j, _)| *j == i) {
                        Some((_, vs)) => vs.push(v),
                        None => vectors.push((i, vec![v])),
                    },
                    Err(e) => {
                        r.result = Err(ApiError::new(e.status, ""));
                        r.embedding_error = Some(e.error);
                    }
                }
            }
            for (i, vs) in vectors {
                let r = &mut records[i];
                if r.result.is_err() {
                    continue;
                }
                let mut avg = vs[0].clone();
                for v in &vs[1..] {
                    for (a, x) in avg.iter_mut().zip(v) {
                        *a += x;
                    }
                }
                for a in &mut avg {
                    *a /= vs.len() as f32;
                }
                let v = Value::Array(avg.into_iter().map(|x| json!(f64::from(x))).collect());
                if r.is_update {
                    r.new_doc.insert(name.clone(), v.clone());
                }
                r.doc.insert(name.clone(), v);
            }
        }
    }

    /// v31 `batch_embed_fields` for a personalization field (index.cpp:8431): the document's features through
    /// the model's user or item graph.
    ///
    /// Deviation: a model that is not loaded fails the documents with "Not able to load personalization model."
    /// (v31 indexes them without the vector and answers success).
    fn embed_personalization_field(
        &self,
        state: &SchemaState,
        field: &Field,
        model_config: &Value,
        records: &mut [Record],
        wanted: &[usize],
        peers: &dyn Peers,
    ) {
        let name = &field.name;
        let id = model_config.get("personalization_model_id").and_then(Value::as_str).unwrap_or("");
        let user = model_config.get("personalization_embedding_type").and_then(Value::as_str) == Some("user");
        let Some(model) = peers.personalization_embedder(id) else {
            for &i in wanted {
                records[i].result = Err(ApiError::bad_request("Not able to load personalization model."));
            }
            return;
        };
        let mut ids = Vec::new();
        let mut docs = Vec::new();
        for &i in wanted {
            let r = &mut records[i];
            let doc = if r.is_update { &r.new_doc } else { &r.doc };
            let features = crate::personalization::features(field, &state.search_fields, doc);
            if features.is_empty() {
                if r.is_update
                    && let Some(old) = r.new_doc.remove(name)
                {
                    r.del_doc.insert(name.clone(), old);
                }
                continue;
            }
            ids.push(i);
            docs.push(features);
        }
        let results = if user { model.batch_embed_users(&docs) } else { model.batch_embed_items(&docs) };
        for (i, res) in ids.into_iter().zip(results) {
            let r = &mut records[i];
            match res {
                Ok(v) => {
                    let v = Value::Array(v.into_iter().map(|x| json!(f64::from(x))).collect());
                    if r.is_update {
                        r.new_doc.insert(name.clone(), v.clone());
                    }
                    r.doc.insert(name.clone(), v);
                }
                Err(e) => {
                    r.result = Err(ApiError::new(500, ""));
                    r.embedding_error = Some(ts_embed::personalization::onnx_error(e));
                }
            }
        }
    }

    /// v31 `Collection::get` (collection.cpp:6625): the stored document as is.
    pub fn get(&self, id: &str) -> ApiResult<Map<String, Value>> {
        let not_found = || ApiError::not_found(format!("Could not find a document with id: {id}"));
        let seq_id = self.doc_id_to_seq_id(id)?.ok_or_else(not_found)?;
        let bytes = self
            .store
            .get(keys::seq_id_key(self.id, seq_id))
            .map_err(|_| ApiError::new(500, "Error while fetching the document."))?
            .ok_or_else(not_found)?;
        Self::parse_stored(&bytes).ok_or_else(|| ApiError::new(500, "Error while parsing stored document."))
    }

    /// v31 `Collection::truncate_after_top_k` + `num_tree_t::seq_ids_outside_top_k` (num_tree.cpp:379): keeps
    /// the `k` documents with the highest `field` values (of one value, the lowest sequence ids) and removes the
    /// rest. A field without a numeric index is "Field `x` not found in numerical index.".
    pub fn truncate_after_top_k(&self, field: &str, k: usize, peers: &dyn Peers) -> ApiResult<()> {
        let outside: Vec<u32> = {
            let ix = self.index();
            let Some(nf) = ix.num.get(field) else {
                return Err(ApiError::bad_request(format!("Field `{field}` not found in numerical index.")));
            };
            let entries: Vec<(i64, RoaringBitmap)> = nf.entries().collect();
            let mut out = Vec::new();
            let mut skipped = 0usize;
            for (_, ids) in entries.iter().rev() {
                let n = ids.len() as usize;
                if skipped > k {
                    out.extend(ids.iter());
                } else if skipped + n > k {
                    out.extend(ids.iter().enumerate().filter(|(i, _)| skipped + i >= k).map(|(_, id)| id));
                }
                skipped += n;
            }
            out
        };
        // v31 `remove_if_found` per document (collection.cpp:9138); here in batches, each under the write lock.
        for chunk in outside.chunks(INTERNAL_REMOVE_BATCH_MAX) {
            if let Err(e) = self.remove_found(chunk, peers) {
                eprintln!("Error while truncating top k: {}", e.message);
            }
        }
        Ok(())
    }

    /// v31 `Collection::remove` (collection.cpp:6883): the document and, through `cascade_remove`, what
    /// references it.
    pub fn remove(&self, id: &str, peers: &dyn Peers) -> ApiResult<String> {
        let not_found = || ApiError::not_found(format!("Could not find a document with id: {id}"));
        let seq_id = self.doc_id_to_seq_id(id)?.ok_or_else(not_found)?;
        if self.remove_if_found_many(&[seq_id], true, peers)?.is_empty() {
            return Err(not_found());
        }
        Ok(id.to_string())
    }

    /// v31 `Collection::remove_if_found_many` (collection.cpp:6930): the stored documents of `seq_ids` (those
    /// not stored skipped) leave the index and, with `remove_from_store`, the store; first the documents of
    /// other collections that reference them are updated or removed (`cascade_remove`). Returns the removed
    /// documents as stored.
    ///
    /// The write lock is taken after the cascade (as v31 takes it), and each document is read again under
    /// it: one a concurrent request removed meanwhile is skipped (v31 would remove it from the index again
    /// and count it twice).
    pub fn remove_if_found_many(
        &self,
        seq_ids: &[u32],
        remove_from_store: bool,
        peers: &dyn Peers,
    ) -> ApiResult<Vec<Map<String, Value>>> {
        let fetch = |state: &SchemaState, seq_id: u32| -> ApiResult<Option<Map<String, Value>>> {
            match self.document_from_store(state, seq_id, false) {
                Ok(doc) => Ok(Some(doc)),
                Err(e) if e.code == 404 => Ok(None),
                Err(_) => Err(ApiError::new(500, format!("Error while fetching the document with seq id: {seq_id}"))),
            }
        };
        let links = references::referencing_fields(&self.name(), peers);
        if !links.is_empty() {
            let state = self.state();
            let mut records = Vec::with_capacity(seq_ids.len());
            for &seq_id in seq_ids {
                if let Some(doc) = fetch(&state, seq_id)? {
                    records.push((seq_id, doc));
                }
            }
            drop(state);
            references::cascade_remove(&links, &records, remove_from_store, peers);
        }
        let _w = self.write_lock.lock().expect("write lock");
        let state = self.state();
        let mut found = Vec::with_capacity(seq_ids.len());
        for &seq_id in seq_ids {
            if let Some(doc) = fetch(&state, seq_id)? {
                found.push((seq_id, doc));
            }
        }
        drop(state);
        self.remove_documents(&found, remove_from_store);
        Ok(found.into_iter().map(|(_, doc)| doc).collect())
    }

    /// `remove_if_found_many` for a caller that needs only how many went: a few documents at a time, none kept (a
    /// batch's 1000 parsed documents, held to the end, were most of a delete's memory; v31 removes one document at a
    /// time).
    pub fn remove_found(&self, seq_ids: &[u32], peers: &dyn Peers) -> ApiResult<usize> {
        const AT_ONCE: usize = 64;
        if !references::referencing_fields(&self.name(), peers).is_empty() {
            // The cascade takes the removed documents themselves.
            let mut n = 0;
            for part in seq_ids.chunks(AT_ONCE) {
                n += self.remove_if_found_many(part, true, peers)?.len();
            }
            return Ok(n);
        }
        // One index version for them all (a version a part cost more CPU than the whole delete saved), each part read, then each document tokenized and taken out inside it (as
        // `remove_documents`), and let go: only the ids stay.
        let _w = self.write_lock.lock().expect("write lock");
        let state = self.state();
        let settings = state.index_settings();
        let unindexed = self.unindexed_among(seq_ids.iter().copied());
        let vectors: Vec<(&str, usize)> =
            state.search_fields.iter().filter(|f| f.num_dim > 0).map(|f| (f.name.as_str(), f.num_dim)).collect();
        let kept = !Self::kept_unstored(&state).is_empty();
        let mut gone: Vec<(u32, String)> = Vec::with_capacity(seq_ids.len());
        // Each removed document's pre-image, when the index snapshot needs one.
        let mut pre_images: Vec<Option<Vec<u8>>> = Vec::with_capacity(seq_ids.len());
        let mut failed = None;
        self.update_index(|ix| {
            for part in seq_ids.chunks(AT_ONCE) {
                let mut docs = Vec::with_capacity(part.len());
                for &seq_id in part {
                    let doc = match self.store.get(keys::seq_id_key(self.id, seq_id)) {
                        Ok(Some(raw)) => Self::parse_stored_for_removal(&raw, &vectors),
                        Ok(None) => continue,
                        Err(_) => None,
                    };
                    let Some(mut doc) = doc else {
                        failed = Some(seq_id);
                        break;
                    };
                    let hidden =
                        if kept { self.store.get(keys::unstored_key(self.id, seq_id)).ok().flatten() } else { None };
                    // As `pre_image_into` makes it: the stored document with its kept `store: false` values.
                    let (current, window) = self.snap.lock().expect("snapshot state").pre_images_needed(seq_id);
                    let pre = (current || window).then(|| match &hidden {
                        Some(h) => {
                            let mut whole = doc.clone();
                            Self::merge_unstored(&mut whole, h);
                            serde_json::to_vec(&whole).unwrap_or_default()
                        }
                        None => serde_json::to_vec(&doc).unwrap_or_default(),
                    });
                    // As `document_from_store` and `add_unstored` make it for the index.
                    if state.schema.enable_nested_fields {
                        let _ = flatten::flatten_doc(&mut doc, &state.nested_fields, &[], true);
                    }
                    if let Some(h) = &hidden {
                        Self::merge_unstored(&mut doc, h);
                    }
                    docs.push((seq_id, doc, pre));
                }
                let mut text = ts_index::TextRemovals::default();
                for (seq_id, doc, pre) in docs {
                    if !unindexed.contains(seq_id) {
                        let a = ts_index::Index::analyze_remove(&doc, &state.search_fields, &settings.as_ref());
                        ix.remove_analyzed_with(seq_id, &doc, &state.search_fields, false, a, &mut text);
                    }
                    gone.push((seq_id, doc.get("id").and_then(Value::as_str).unwrap_or("").to_string()));
                    pre_images.push(pre);
                }
                ix.remove_text(text);
                if failed.is_some() {
                    break;
                }
            }
        });
        let n = gone.len();
        let indexed = gone.iter().filter(|(s, _)| !unindexed.contains(*s)).count() as u64;
        let _ =
            self.num_documents.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| Some(v.saturating_sub(indexed)));
        self.remove_stored_with(gone.iter().zip(pre_images).map(|((seq_id, id), pre)| (*seq_id, id.as_str(), pre)));
        if !unindexed.is_empty() {
            self.take_unindexed(gone.iter().map(|(s, _)| *s));
        }
        match failed {
            Some(seq_id) => Err(ApiError::new(500, format!("Error while fetching the document with seq id: {seq_id}"))),
            None => Ok(n),
        }
    }

    /// v31 `Collection::cascade_remove(records, ref_info, …)` (collection.cpp:10843), on the collection that
    /// references: for each removed document `(seq_id, doc)` of the referenced collection, the documents here
    /// whose reference field `field` points at it (its helper holds `seq_id`). One referencing nothing else
    /// is removed, unless the field is `cascade_delete: false` (its helper becomes the sentinel) or optional
    /// with other reference fields in the document (the field becomes null); an array reference loses the
    /// removed value (with `cascade_delete: false` the value stays and its helper becomes the sentinel).
    /// Returns the documents removed here, for the collections that reference this one.
    ///
    /// Deviations (v31 bugs): a document hit by several removed documents at once takes every removal (v31
    /// builds each update from the stored document, so the last one wins and the others' references stay);
    /// every reference field to the removed collection is followed (v31 keeps one field per collection in
    /// `referenced_in`).
    pub fn cascade_remove_refs(
        &self,
        removed: &[(u32, Map<String, Value>)],
        field: &Field,
        ref_field_name: &str,
        remove_from_store: bool,
        peers: &dyn Peers,
    ) -> Vec<(u32, Map<String, Value>)> {
        use ts_schema::field::{REFERENCE_HELPER_FIELD_SUFFIX, REFERENCE_HELPER_FIELDS};
        let helper = format!("{}{REFERENCE_HELPER_FIELD_SUFFIX}", field.name);
        let sentinel = json!(references::SENTINEL);
        // The documents here as the removals leave them: updated (by sequence id, in order) or removed.
        let mut updated: BTreeMap<u32, Map<String, Value>> = BTreeMap::new();
        let mut gone: BTreeMap<u32, Map<String, Value>> = BTreeMap::new();
        {
            let state = self.state();
            // Not in v31 (it writes one bare sentinel into the pairs): an object array's pairs that point at a
            // removed document keep their object and point at nothing.
            let object_pairs = !field.cascade_delete && references::object_array_member(field, &state).is_some();
            if object_pairs {
                for (ref_seq_id, _) in removed {
                    let Ok(ids) = self.filter_ids(&format!("{helper}:{ref_seq_id}"), peers, false) else { continue };
                    for seq_id in &ids {
                        let current = match updated.get(&seq_id) {
                            Some(d) => d.clone(),
                            None => match self.document_from_store(&state, seq_id, false) {
                                Ok(d) => d,
                                Err(_) => continue,
                            },
                        };
                        let Some(Value::Array(pairs)) = current.get(&helper) else { continue };
                        let points_here =
                            |p: &Value| p.as_array().is_some_and(|p| p.len() == 2 && p[1] == json!(ref_seq_id));
                        if !pairs.iter().any(points_here) {
                            continue;
                        }
                        let new: Vec<Value> = pairs
                            .iter()
                            .map(|p| if points_here(p) { json!([p[0], references::SENTINEL]) } else { p.clone() })
                            .collect();
                        let mut u = current;
                        u.insert(helper.clone(), Value::Array(new));
                        updated.insert(seq_id, u);
                    }
                }
            }
            for (ref_seq_id, ref_doc) in if object_pairs { &[][..] } else { removed } {
                let ref_value = match ref_doc.get(ref_field_name) {
                    None | Some(Value::Array(_)) => continue,
                    Some(v) => v,
                };
                let Ok(ids) = self.filter_ids(&format!("{helper}:{ref_seq_id}"), peers, false) else { continue };
                for seq_id in &ids {
                    if gone.contains_key(&seq_id) {
                        continue;
                    }
                    let current = match updated.get(&seq_id) {
                        Some(d) => d.clone(),
                        None => match self.document_from_store(&state, seq_id, false) {
                            Ok(d) => d,
                            Err(_) => continue,
                        },
                    };
                    let multiple_ref_fields =
                        current.get(REFERENCE_HELPER_FIELDS).and_then(Value::as_array).is_some_and(|a| a.len() > 1);
                    // The document drops this reference: removed, or its field emptied / helper made the sentinel.
                    let mut drop_reference = |current: Map<String, Value>| {
                        if !field.cascade_delete || (multiple_ref_fields && field.optional) {
                            let mut u = current;
                            if field.cascade_delete {
                                // v31 updates the document with the field null (collection.cpp:11025); populating
                                // its helpers makes this helper null and leaves it out of `.ref`.
                                u.insert(field.name.clone(), Value::Null);
                                u.remove(&helper);
                            } else if field.is_array() {
                                // v31 writes a single sentinel into the array helper (collection.cpp:11018).
                                u.insert(helper.clone(), json!([references::SENTINEL]));
                            } else {
                                u.insert(helper.clone(), sentinel.clone());
                            }
                            updated.insert(seq_id, u);
                        } else {
                            updated.remove(&seq_id);
                            gone.insert(seq_id, current);
                        }
                    };
                    if !field.is_array() {
                        drop_reference(current);
                        continue;
                    }
                    let (Some(Value::Array(vals)), Some(Value::Array(helpers))) =
                        (current.get(&field.name), current.get(&helper))
                    else {
                        continue;
                    };
                    let same_type =
                        vals.first().is_some_and(|v| std::mem::discriminant(v) == std::mem::discriminant(ref_value));
                    if vals.is_empty() || vals.len() != helpers.len() || !same_type {
                        continue;
                    }
                    if vals.len() == 1 {
                        drop_reference(current);
                        continue;
                    }
                    let (mut new_vals, mut new_helpers, mut found) = (Vec::new(), Vec::new(), false);
                    for (v, h) in vals.iter().zip(helpers) {
                        if v == ref_value {
                            found = true;
                            if !field.cascade_delete {
                                new_vals.push(v.clone());
                                new_helpers.push(sentinel.clone());
                            }
                            continue;
                        }
                        new_vals.push(v.clone());
                        new_helpers.push(h.clone());
                    }
                    if found {
                        let mut u = current;
                        u.insert(field.name.clone(), Value::Array(new_vals));
                        u.insert(helper.clone(), Value::Array(new_helpers));
                        updated.insert(seq_id, u);
                    }
                }
            }
        }
        if !updated.is_empty() {
            let mut lines: Vec<String> = updated
                .values()
                .map(|d| {
                    let mut u = Map::new();
                    u.insert("id".into(), d.get("id").cloned().unwrap_or(Value::Null));
                    for k in [field.name.as_str(), helper.as_str()] {
                        if let Some(v) = d.get(k) {
                            u.insert(k.to_string(), v.clone());
                        }
                    }
                    // A singular `cascade_delete: false` reference keeps its value: only the helper changes.
                    if !field.cascade_delete && !field.is_array() {
                        u.remove(&field.name);
                    }
                    ts_json::to_string(&Value::Object(u))
                })
                .collect();
            let opts = ImportOptions::new(IndexOperation::Update);
            self.add_many(&mut lines, "", &opts, peers);
        }
        if gone.is_empty() {
            return Vec::new();
        }
        let _w = self.write_lock.lock().expect("write lock");
        let gone: Vec<(u32, Map<String, Value>)> = gone.into_iter().collect();
        self.remove_documents(&gone, remove_from_store);
        gone
    }

    /// v31 `Collection::remove_document` (collection.cpp:6661) after its cascade, for a batch: the documents leave
    /// the index in one new version and, with `remove_from_store`, the store in one write. The caller holds the write
    /// lock. (One version and one write a document made a delete by filter of 150,000 documents 2.5 times v31's
    /// time: every document cloned the index.)
    fn remove_documents(&self, docs: &[(u32, Map<String, Value>)], remove_from_store: bool) {
        if docs.is_empty() {
            return;
        }
        // Those left out of the index (typesense#3066): nothing to take out of it; gone from the set with the store.
        let unindexed = if remove_from_store {
            self.take_unindexed(docs.iter().map(|(s, _)| *s))
        } else {
            self.unindexed_among(docs.iter().map(|(s, _)| *s))
        };
        {
            // Each document tokenized and taken out of the index's next version in turn: the tokens of a whole batch
            // at once were most of a delete's memory (v31 removes one document at a time), and tokenizing parts of it
            // in parallel woke the rayon pool once a part, whose threads spin before they sleep (twice the delete's
            // CPU). The version is a private copy, so
            // searches never wait for this.
            let state = self.state();
            let settings = state.index_settings();
            self.update_index(|ix| {
                let kept = !Self::kept_unstored(&state).is_empty();
                let indexed: Vec<&(u32, Map<String, Value>)> =
                    docs.iter().filter(|(s, _)| !unindexed.contains(*s)).collect();
                // The text postings of a part's documents taken out together (`remove_text`).
                for part in indexed.chunks(REMOVE_TEXT_AT_ONCE) {
                    let mut text = ts_index::TextRemovals::default();
                    for (seq_id, doc) in part.iter().copied() {
                        // With its kept `store: false` values (typesense#2434: they stayed in the index).
                        let whole;
                        let doc = if kept {
                            let mut d = doc.clone();
                            self.add_unstored(&state, *seq_id, &mut d);
                            whole = d;
                            &whole
                        } else {
                            doc
                        };
                        let a = ts_index::Index::analyze_remove(doc, &state.search_fields, &settings.as_ref());
                        ix.remove_analyzed_with(*seq_id, doc, &state.search_fields, false, a, &mut text);
                    }
                    ix.remove_text(text);
                }
            });
        }
        // Documents left out of the index were never counted.
        let n = docs.len() as u64 - unindexed.len();
        let _ = self.num_documents.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| Some(v.saturating_sub(n)));
        if remove_from_store {
            self.remove_stored(
                docs.iter().map(|(seq_id, doc)| (*seq_id, doc.get("id").and_then(Value::as_str).unwrap_or(""))),
            );
        }
    }

    /// Deletes the stored documents `(seq_id, id)`, in one write, each with its pre-image when the index snapshot
    /// needs it (without it a restart would keep the document in the loaded index).
    fn remove_stored<'d>(&self, docs: impl Iterator<Item = (u32, &'d str)>) {
        self.remove_stored_with(docs.map(|(seq_id, id)| (seq_id, id, None)));
    }

    /// `remove_stored` with each document's pre-image given when the caller made it (`removal_pre_image`), else
    /// read from the store.
    fn remove_stored_with<'d>(&self, docs: impl Iterator<Item = (u32, &'d str, Option<Vec<u8>>)>) {
        let mut batch = Batch::default();
        let mut pre_images = Vec::new();
        // No delete of a record a collection never writes (each would be a tombstone).
        let kept = !Self::kept_unstored(&self.state()).is_empty();
        for (seq_id, id, given) in docs {
            let pre = match given {
                Some(raw) => {
                    let snap = self.snap.lock().expect("snapshot state");
                    let (current, window) = snap.pre_images_needed(seq_id);
                    if current || window {
                        self.put_pre_image(&snap, &mut batch, seq_id, raw, current, window)
                    } else {
                        PreImaged::default()
                    }
                }
                None => self.pre_image_into(&mut batch, seq_id).unwrap_or_default(),
            };
            pre_images.push((seq_id, pre));
            batch.delete(keys::doc_id_key(self.id, id));
            batch.delete(keys::seq_id_key(self.id, seq_id));
            if kept {
                batch.delete(keys::unstored_key(self.id, seq_id));
            }
        }
        if self.store.write(batch).is_ok() {
            for (seq_id, pre) in pre_images {
                self.note_written(seq_id, pre);
            }
        }
    }

    /// Adds the stored document's pre-image to `batch` when the index snapshot needs it (its first change
    /// since the snapshot); true when added. Fails when the stored document cannot be read.
    fn pre_image_into(&self, batch: &mut Batch, seq_id: u32) -> Result<PreImaged> {
        let snap = self.snap.lock().expect("snapshot state");
        let (current, window) = snap.pre_images_needed(seq_id);
        if !current && !window {
            return Ok(PreImaged::default());
        }
        match self.store.get(keys::seq_id_key(self.id, seq_id))? {
            Some(raw) => {
                // With its kept `store: false` values: the replay takes out of the loaded index what it holds.
                let raw = match Self::kept_unstored(&self.state()).is_empty() {
                    true => raw,
                    false => match self.store.get(keys::unstored_key(self.id, seq_id))? {
                        Some(hidden) => {
                            let mut doc = Self::parse_stored(&raw).unwrap_or_default();
                            Self::merge_unstored(&mut doc, &hidden);
                            ts_json::to_string(&Value::Object(doc)).into_bytes()
                        }
                        None => raw,
                    },
                };
                Ok(self.put_pre_image(&snap, batch, seq_id, raw, current, window))
            }
            None => Ok(PreImaged::default()),
        }
    }

    /// Adds `raw` to `batch` as the pre-image of `seq_id` for the current snapshot and the one being written, as
    /// `pre_images_needed` asked.
    fn put_pre_image(
        &self,
        snap: &SnapshotState,
        batch: &mut Batch,
        seq_id: u32,
        raw: Vec<u8>,
        current: bool,
        window: bool,
    ) -> PreImaged {
        if let Some(w) = snap.window.as_ref().filter(|_| window) {
            batch.put(keys::pre_image_key(self.id, w.epoch, seq_id), raw.clone());
        }
        if current {
            batch.put(keys::pre_image_key(self.id, snap.epoch, seq_id), raw);
        }
        PreImaged { current, window }
    }

    fn note_written(&self, seq_id: u32, pre: PreImaged) {
        let mut snap = self.snap.lock().expect("snapshot state");
        snap.changes += 1;
        if pre.current {
            snap.pre_imaged.insert(seq_id);
        }
        if pre.window
            && let Some(w) = snap.window.as_mut()
        {
            w.pre_imaged.insert(seq_id);
        }
    }

    /// Documents written or deleted since the last index snapshot.
    pub fn changes_since_snapshot(&self) -> u64 {
        self.snap.lock().expect("snapshot state").changes
    }

    /// How long ago the index snapshot the index goes on from was cut; None when it has none.
    pub fn snapshot_age(&self) -> Option<std::time::Duration> {
        self.snap.lock().expect("snapshot state").age()
    }

    /// Holds this collection's writes while the guard lives; searches go on. An index snapshot being written goes
    /// on too (it takes the write lock only to cut and to finish): `pause_snapshots` first to hold those.
    pub(crate) fn pause_writes(&self) -> std::sync::MutexGuard<'_, ()> {
        self.write_lock.lock().expect("write lock")
    }

    /// Holds this collection's index snapshots (waiting for one being written) while the guard lives. Taken before
    /// `pause_writes`.
    pub(crate) fn pause_snapshots(&self) -> std::sync::MutexGuard<'_, ()> {
        self.snapshot_lock.lock().expect("snapshot lock")
    }

    /// True when the index snapshot at `path` is this index as it is: nothing changed since and the schema
    /// is the one it was written for.
    pub(crate) fn snapshot_is_current(&self, path: &std::path::Path) -> bool {
        let (epoch, changes) = {
            let s = self.snap.lock().expect("snapshot state");
            (s.epoch, s.changes)
        };
        changes == 0
            && snapshot::read_header(path).is_ok_and(|h| h.epoch == epoch && h.fingerprint == self.meta_fingerprint())
    }

    /// The schema's fingerprint for snapshots: the collection meta as stored, but for what an alter changes without
    /// touching the index (`metadata`, the synonym and curation sets): a change of those leaves the snapshot current.
    fn meta_fingerprint(&self) -> u64 {
        let state = self.state();
        let mut meta = state.schema.meta_json(state.schema.fields_meta_json());
        if let Value::Object(m) = &mut meta {
            for k in ["metadata", "synonym_sets", "curation_sets"] {
                m.remove(k);
            }
        }
        let mut meta = ts_json::to_string(&meta);
        // Fields of a locale that folds diacritics (#3037) were indexed with them before: such a collection's older
        // snapshots are rebuilt, the others' still load.
        if state.schema.fields.iter().any(|f| ts_text::is_accent_folded(&f.locale)) {
            meta.push_str("\u{0}accent-fold-1");
        }
        snapshot::fingerprint(&meta)
    }

    /// A stored document as the index takes it (as `load_index` reads it): flattened, then validated as v31's
    /// `load_collection` indexes it (`COERCE_OR_DROP`, collection_manager.cpp:4099: a stored `45.78` of an `int64`
    /// field is indexed as 45). A document that does not validate is not indexed (v31 ignores the error).
    fn indexable_doc(state: &SchemaState, raw: &[u8]) -> Option<Map<String, Value>> {
        Self::indexable_doc_checked(state, raw, None).ok()
    }

    /// `indexable_doc` with the document's kept `store: false` values (`hidden`, its `$NS` record), or why the
    /// stored document cannot be indexed.
    fn indexable_doc_checked(
        state: &SchemaState,
        raw: &[u8],
        hidden: Option<&[u8]>,
    ) -> std::result::Result<Map<String, Value>, String> {
        let mut doc = Self::parse_stored(raw).ok_or_else(|| "the stored JSON cannot be parsed".to_string())?;
        if let Some(h) = hidden {
            Self::merge_unstored(&mut doc, h);
        }
        if state.schema.enable_nested_fields {
            let _ = flatten::flatten_doc(&mut doc, &state.nested_fields, &state.dynamic_fields, false);
        }
        let embedding_refs: Vec<&Field> =
            state.search_fields.iter().filter(|f| state.embedding_fields.contains(&f.name)).collect();
        let vs = ValidationSchema {
            fields: &state.search_fields_trie_order,
            default_sorting_field: &state.schema.default_sorting_field,
            embedding_fields: &embedding_refs,
            fallback_field_type: &state.schema.fallback_field_type,
        };
        validator::validate_index_in_memory(
            &mut doc,
            &vs,
            IndexOperation::Create,
            false,
            DirtyValues::CoerceOrDrop,
            false,
        )
        .map_err(|e| e.message)?;
        Ok(doc)
    }

    /// A stored document's `id`, for a log line ("?" when it cannot be read).
    fn stored_id(raw: &[u8]) -> String {
        serde_json::from_slice::<Value>(raw)
            .ok()
            .and_then(|d| d.get("id").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "?".to_string())
    }

    /// Writes the index snapshot to `path` and starts a new epoch. Writes go on while its files are written: the
    /// write lock is held only to cut (take the index version, open the window of pre-images) and to finish.
    pub fn snapshot_index(&self, path: &std::path::Path) -> std::io::Result<()> {
        let _one = self.snapshot_lock.lock().expect("snapshot lock");
        // The cut, under the write lock (a write batch is never half in it): the index version the snapshot holds
        // (immutable, D1), and from here each first change to a document it holds also saves the document's
        // pre-image for it. The files are then written while writes go on: at 7.7M documents a snapshot took 5 to
        // 13 s, and holding the write lock that long stopped imports for 8% of their time.
        let (ix, header, changes_at_cut) = {
            let _w = self.write_lock.lock().expect("write lock");
            let ix = self.index();
            let mut snap = self.snap.lock().expect("snapshot state");
            let header = snapshot::Header {
                fingerprint: self.meta_fingerprint(),
                epoch: snap.epoch + 1,
                next_seq: self.next_seq_id.load(Ordering::Relaxed),
                num_documents: ix.num_docs(),
            };
            snap.window = Some(snapshot::Window {
                epoch: header.epoch,
                base_next_seq: header.next_seq,
                pre_imaged: RoaringBitmap::new(),
                taken: std::time::SystemTime::now(),
            });
            (ix, header, snap.changes)
        };
        #[cfg(test)]
        if let Some(writes) = SNAPSHOT_WINDOW_WRITES.lock().expect("hook").take() {
            writes();
        }
        let written = {
            // The vector slots the snapshot covers keep their vectors while it is written (no slot is reused in
            // place meanwhile).
            let _slots = VectorSlotsInUse::hold(&self.vector_copies);
            ix.sync_vectors().and_then(|()| snapshot::write(path, &header, &ix))
        };
        let files = match written {
            Ok(files) => files,
            Err(e) => {
                // The snapshot on disk stays the one before (its pre-images were kept); the window's go.
                {
                    let _w = self.write_lock.lock().expect("write lock");
                    self.snap.lock().expect("snapshot state").window = None;
                }
                let _ = self.store.delete_range(
                    &keys::pre_image_epoch_prefix(self.id, header.epoch),
                    &keys::pre_image_epoch_prefix(self.id, header.epoch + 1),
                );
                return Err(e);
            }
        };
        // The snapshot is on disk (the manifest renamed into place): its epoch is the current one now.
        {
            let _w = self.write_lock.lock().expect("write lock");
            let mut snap = self.snap.lock().expect("snapshot state");
            let w = snap.window.take().expect("the window this snapshot opened");
            let changes = snap.changes - changes_at_cut;
            *snap = SnapshotState {
                epoch: w.epoch,
                base_next_seq: w.base_next_seq,
                pre_imaged: w.pre_imaged,
                changes,
                taken: Some(w.taken),
                window: None,
            };
        }
        drop(ix);
        // The segments just written are read back from their files, mapped, in place of their heap copies (those a
        // merge replaced meanwhile are gone already).
        match files.map_written() {
            Ok(written) if !written.is_empty() => {
                self.update_index(|ix| ix.adopt_segment_files(&written));
            }
            Ok(_) => {}
            Err(e) => eprintln!("collection {}: segment files not mapped ({e}); they stay in memory", self.name()),
        }
        // The earlier epochs' pre-images are no longer needed.
        let from = keys::pre_image_epoch_prefix(self.id, 0);
        let to = keys::pre_image_epoch_prefix(self.id, header.epoch);
        let _ = self.store.delete_range(&from, &to);
        Ok(())
    }

    /// Loads the index from the snapshot at `path`, then brings it up to date with the store: each
    /// pre-image is taken out and the document's current version indexed, and documents created after the
    /// snapshot are indexed. Err (with the reason) when the snapshot is missing or does not fit; the caller
    /// then rebuilds.
    pub fn load_snapshot(
        &self,
        path: &std::path::Path,
        vectors_dir: Option<&std::path::Path>,
    ) -> std::result::Result<usize, String> {
        let header = snapshot::read_header(path).map_err(|e| e.to_string())?;
        if header.fingerprint != self.meta_fingerprint() {
            return Err("the schema or the index format changed".into());
        }
        let (header, mut ix) =
            snapshot::read(path, vectors_dir.map(std::path::Path::to_path_buf)).map_err(|e| e.to_string())?;
        let state = self.state();
        let settings = state.index_settings();
        let mut pre_imaged = RoaringBitmap::new();
        let mut replayed = 0u64;
        // The documents left out at the snapshot (as stored), give or take the ones replayed now.
        let mut unindexed = self.stored_unindexed();
        let mut failed: Vec<(u32, String, String)> = Vec::new();
        let kept = !Self::kept_unstored(&state).is_empty();
        let mut index_current = |ix: &mut ts_index::Index, seq_id: u32, raw: &[u8]| match Self::indexable_doc_checked(
            &state,
            raw,
            kept.then(|| self.store.get(keys::unstored_key(self.id, seq_id)).ok().flatten()).flatten().as_deref(),
        ) {
            Ok(doc) => {
                let points = ts_index::points_from_doc(&doc, &state.schema.default_sorting_field);
                ix.insert(seq_id, &doc, &state.search_fields, points, false, &settings.as_ref());
                ix.update_missing(seq_id, &doc, &state.search_fields);
                unindexed.remove(seq_id);
            }
            Err(reason) => {
                unindexed.insert(seq_id);
                failed.push((seq_id, Self::stored_id(raw), reason));
            }
        };
        for kv in self.store.scan_prefix(keys::pre_image_epoch_prefix(self.id, header.epoch)) {
            let (k, old) = kv.map_err(|e| e.to_string())?;
            let seq_id = keys::deserialize_u32(&k[k.len() - 4..]);
            pre_imaged.insert(seq_id);
            if let Some(old) = Self::indexable_doc(&state, &old) {
                ix.remove(seq_id, &old, &state.search_fields, false, &settings.as_ref());
            }
            if let Some(cur) = self.store.get(keys::seq_id_key(self.id, seq_id)).map_err(|e| e.to_string())? {
                index_current(&mut ix, seq_id, &cur);
            }
            replayed += 1;
        }
        let start = keys::seq_id_key(self.id, header.next_seq);
        for kv in self.store.scan_from(&start, keys::seq_id_prefix(self.id)) {
            let (k, cur) = kv.map_err(|e| e.to_string())?;
            index_current(&mut ix, keys::deserialize_u32(&k[k.len() - 4..]), &cur);
            replayed += 1;
        }
        ix.seal();
        ix.add_fields(&state.search_fields);
        ix.commit_vectors(self.vector_slots_free());
        let n = ix.num_docs();
        self.publish_index(ix);
        self.num_documents.store(n, Ordering::Relaxed);
        Self::log_unindexed(&state.schema.name, &failed);
        self.set_unindexed(unindexed);
        // The snapshot's age goes on from when its file was written: the changes replayed now (and those of earlier
        // restarts) are in the next snapshot once the interval since it passed, not an interval after this start.
        *self.snap.lock().expect("snapshot state") = SnapshotState {
            epoch: header.epoch,
            base_next_seq: header.next_seq,
            pre_imaged,
            changes: replayed,
            taken: std::fs::metadata(path).and_then(|m| m.modified()).ok(),
            window: None,
        };
        // Pre-images of any other epoch are stale.
        let _ = self.store.delete_range(
            &keys::pre_image_epoch_prefix(self.id, 0),
            &keys::pre_image_epoch_prefix(self.id, header.epoch),
        );
        let _ = self.store.delete_range(
            &keys::pre_image_epoch_prefix(self.id, header.epoch + 1),
            &keys::pre_image_epoch_prefix(self.id, u64::MAX),
        );
        Ok(n as usize)
    }

    /// The stored document for `seq_id` (flat and reference helper fields removed), None when missing.
    /// v31 `get_document_from_store(seq_id_key, document)` as search reads it: flattened when nested
    /// fields are on, reference helpers included.
    pub fn search_document(&self, state: &SchemaState, seq_id: u32) -> Option<Map<String, Value>> {
        self.document_from_store(state, seq_id, false).ok()
    }

    /// `search_document` with only the top-level keys `stored_keys` keeps.
    pub fn search_document_keys(
        &self,
        state: &SchemaState,
        seq_id: u32,
        stored_keys: &crate::prune::StoredKeys,
    ) -> Option<Map<String, Value>> {
        self.document_from_store_keys(state, seq_id, false, Some(stored_keys)).ok()
    }

    /// The stored JSON of `seq_id` and its keys `stored_keys` keeps, parsed and flattened as `search_document_keys`
    /// gives them: for a hit whose document is written from the stored text (`rawdoc`).
    pub fn search_document_raw(
        &self,
        state: &SchemaState,
        seq_id: u32,
        stored_keys: &crate::prune::StoredKeys,
    ) -> Option<(Vec<u8>, Map<String, Value>)> {
        let bytes = self.store.get(keys::seq_id_key(self.id, seq_id)).ok()??;
        let mut doc = Self::parse_stored_keys(&bytes, Some(stored_keys))?;
        if state.schema.enable_nested_fields {
            let _ = flatten::flatten_doc(&mut doc, &state.nested_fields, &[], true);
        }
        Some((bytes, doc))
    }

    /// The stored document of `seq_id`, as stored (flat and reference helper fields included).
    pub fn stored_by_seq(&self, seq_id: u32) -> Option<Map<String, Value>> {
        let bytes = self.store.get(keys::seq_id_key(self.id, seq_id)).ok()??;
        Self::parse_stored(&bytes)
    }

    /// The stored JSON of each of `seq_ids` (ascending), read as one batch (`Store::get_many`), handed to `f` with its
    /// index (None for a document not stored, or when the read fails).
    pub fn with_stored_many(&self, seq_ids: &[u32], mut f: impl FnMut(usize, Option<&[u8]>)) {
        let keys: Vec<Vec<u8>> = seq_ids.iter().map(|&s| keys::seq_id_key(self.id, s)).collect();
        let mut seen = 0;
        let read = self.store.get_many(&keys, |i, v| {
            seen = i + 1;
            f(i, v);
        });
        if read.is_err() {
            for i in seen..seq_ids.len() {
                f(i, None);
            }
        }
    }

    /// `stored_by_seq_keys` for each of `seq_ids` (ascending), read as one batch (`Store::get_many`).
    pub fn stored_many_by_seq_keys(
        &self,
        seq_ids: &[u32],
        stored_keys: &crate::prune::StoredKeys,
    ) -> Vec<Option<Map<String, Value>>> {
        let keys: Vec<Vec<u8>> = seq_ids.iter().map(|&s| keys::seq_id_key(self.id, s)).collect();
        let mut docs = vec![None; seq_ids.len()];
        // A failed read leaves the documents missing, as a failed point read does (`stored_by_seq_keys`).
        let _ =
            self.store.get_many(&keys, |i, v| docs[i] = v.and_then(|b| Self::parse_stored_keys(b, Some(stored_keys))));
        docs
    }

    /// v31 `remove_if_found_many` (collection.cpp:6930): removes each id still present; returns the removed
    /// documents (as stored).
    /// The documents of `ids` with their cascade, in batches of `INTERNAL_REMOVE_BATCH_MAX` each under the
    /// write lock (`stateful_remove_docs` run to the end): the removed documents as stored.
    pub fn remove_ids(&self, ids: &RoaringBitmap, peers: &dyn Peers) -> ApiResult<Vec<Map<String, Value>>> {
        let all: Vec<u32> = ids.iter().collect();
        let mut removed = Vec::new();
        for chunk in all.chunks(INTERNAL_REMOVE_BATCH_MAX) {
            removed.extend(self.remove_if_found_many(chunk, true, peers)?);
        }
        Ok(removed)
    }

    /// v31 `Collection::remove_all_docs` (`DELETE …/documents?truncate=true`): every stored document, with its
    /// cascade; returns how many. With collections referencing this one, the documents go through the cascade in
    /// batches (v31 removes one at a time). Without, under the write lock throughout (v31's writes to a collection
    /// are one at a time too): the index's next version is an empty one (what a collection with no documents loads
    /// to), then the store loses every document as v31 counts them, none parsed. Removing them a batch at a time
    /// made a version holding all but the batch's: a copy of nearly the whole index per batch (+28 MB of heap for
    /// 10k documents; v31 +0).
    pub fn remove_all_docs(&self, peers: &dyn Peers) -> usize {
        if !references::referencing_fields(&self.name(), peers).is_empty() {
            let all: Vec<u32> = self.index().seq_ids.iter().collect();
            let mut n = 0;
            for chunk in all.chunks(INTERNAL_REMOVE_BATCH_MAX) {
                n += self.remove_found(chunk, peers).unwrap_or(0);
            }
            return n;
        }
        let _w = self.write_lock.lock().expect("write lock");
        {
            let state = self.state();
            self.replace_index(|ix| (ix.emptied(&state.search_fields), ()));
        }
        // Each stored document (with its pre-image when the index snapshot needs it), a batch at a time; the last
        // batch also drops every id key (each names one of them).
        let flush = |batch: Batch, written: &mut Vec<(u32, PreImaged)>| {
            if self.store.write(batch).is_ok() {
                for (seq_id, pre) in written.drain(..) {
                    self.note_written(seq_id, pre);
                }
            }
            written.clear();
        };
        let (mut n, mut batch, mut written) = (0usize, Batch::default(), Vec::with_capacity(INTERNAL_REMOVE_BATCH_MAX));
        for (k, _) in self.store.scan_prefix_once(keys::seq_id_prefix(self.id)).map_while(Result::ok) {
            let seq_id = keys::deserialize_u32(&k[k.len().saturating_sub(4)..]);
            written.push((seq_id, self.pre_image_into(&mut batch, seq_id).unwrap_or_default()));
            batch.delete(k);
            n += 1;
            if written.len() == INTERNAL_REMOVE_BATCH_MAX {
                flush(std::mem::take(&mut batch), &mut written);
            }
        }
        let ids = format!("{}_{}_", self.id, keys::DOC_ID_PREFIX);
        let mut end = ids.clone().into_bytes();
        *end.last_mut().expect("a prefix") += 1;
        batch.delete_range(ids.as_bytes(), &end);
        let hidden = keys::unstored_prefix(self.id);
        let mut hidden_end = hidden.clone().into_bytes();
        *hidden_end.last_mut().expect("a prefix") += 1;
        batch.delete_range(hidden.as_bytes(), &hidden_end);
        flush(batch, &mut written);
        let unindexed = std::mem::take(&mut *self.unindexed.lock().expect("unindexed"));
        Self::persist_unindexed(&self.store, self.id, &RoaringBitmap::new());
        let indexed = (n as u64).saturating_sub(unindexed.len());
        let _ =
            self.num_documents.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| Some(v.saturating_sub(indexed)));
        n
    }

    /// v31 `Collection::update_matching_filter` (collection.cpp:1207, `PATCH …/documents?filter_by=`): the
    /// fields of `json` go into every document matching `filter_query` (`*`: every stored document), as UPDATE
    /// imports of `batch_size` lines that carry each document's id. Returns `{"num_updated": n}`.
    pub fn update_matching_filter(
        &self,
        filter_query: &str,
        json: &str,
        dirty_values: &str,
        validate_field_names: bool,
        batch_size: usize,
        peers: &dyn Peers,
    ) -> ApiResult<Value> {
        let filter_query = filter_query.trim_matches(' ');
        if filter_query.is_empty() {
            return Ok(json!({"num_updated": 0}));
        }
        let update =
            ts_json::nl::parse(json.as_bytes()).map_err(|e| ApiError::bad_request(format!("Bad JSON: {e}")))?;
        let id_of = |doc: Map<String, Value>| doc.get("id").and_then(Value::as_str).map(str::to_string);
        let ids: Vec<String> = if filter_query == "*" {
            self.scan_documents().filter_map(std::result::Result::ok).filter_map(id_of).collect()
        } else {
            self.filter_ids(filter_query, peers, validate_field_names)?
                .iter()
                .filter_map(|seq_id| self.store.get(keys::seq_id_key(self.id, seq_id)).ok().flatten())
                .filter_map(|raw| Self::parse_stored(&raw))
                .filter_map(id_of)
                .collect()
        };
        // v31 sets `update_document["id"]` on the parsed body for each matched document: null becomes an object,
        // any other non-object throws nlohmann's type_error at the first one, before any write, and the batched
        // indexer answers the throw with its own 400 (batched_indexer.cpp:328).
        let update = match update {
            Value::Object(m) => m,
            Value::Null => Map::new(),
            _ if ids.is_empty() => Map::new(),
            _ => return Err(ApiError::bad_request("Bad request.")),
        };
        let opts = ImportOptions {
            operation: IndexOperation::Update,
            dirty_values: dirty_values.to_string(),
            return_doc: false,
            return_id: false,
            remote: Default::default(),
        };
        let mut num_updated = 0usize;
        for batch in ids.chunks(batch_size.max(1)) {
            let mut lines: Vec<String> = batch
                .iter()
                .map(|id| {
                    let mut doc = update.clone();
                    doc.insert("id".into(), json!(id));
                    ts_json::to_string(&Value::Object(doc))
                })
                .collect();
            num_updated += self.add_many(&mut lines, "", &opts, peers).0;
        }
        Ok(json!({"num_updated": num_updated}))
    }

    /// Stored documents in sequence order, as v31's unfiltered export reads them.
    /// Every stored document with its sequence id, in sequence id order.
    pub fn scan_documents_with_seq(&self) -> impl Iterator<Item = (u32, Map<String, Value>)> + '_ {
        self.store.scan_prefix(keys::seq_id_prefix(self.id)).map_while(Result::ok).map(|(k, v)| {
            let seq_id = ts_store::keys::deserialize_u32(&k[k.len().saturating_sub(4)..]);
            (seq_id, Self::parse_stored(&v).unwrap_or_default())
        })
    }

    /// Every stored document's JSON, in sequence id order.
    pub fn scan_stored_raw(&self) -> impl Iterator<Item = Box<[u8]>> + '_ {
        self.store.scan_prefix(keys::seq_id_prefix(self.id)).map_while(Result::ok).map(|(_, v)| v)
    }

    /// `scan_documents` with each document's kept `store: false` values (a clone copies them too: typesense#2434).
    pub fn scan_documents_whole(&self) -> impl Iterator<Item = Result<Map<String, Value>>> + '_ {
        let state = self.state();
        let kept = !Self::kept_unstored(&state).is_empty();
        self.store.scan_prefix(keys::seq_id_prefix(self.id)).map(move |r| {
            r.map(|(k, v)| {
                let mut doc = Self::parse_stored(&v).unwrap_or_default();
                if kept {
                    self.add_unstored(&state, keys::deserialize_u32(&k[k.len().saturating_sub(4)..]), &mut doc);
                }
                doc
            })
        })
    }

    pub fn scan_documents(&self) -> impl Iterator<Item = Result<Map<String, Value>>> + '_ {
        self.store
            .scan_prefix(keys::seq_id_prefix(self.id))
            .map(|r| r.map(|(_, v)| Self::parse_stored(&v).unwrap_or_default()))
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// The current index version, for searches and filters: never waits for a write (a write publishes a new
    /// version; this one stays as it is for as long as it is held).
    pub fn index(&self) -> Arc<ts_index::Index> {
        self.index.read().expect("index").clone()
    }

    /// Makes the next index version: `f` changes a clone of the current one (sharing everything it does not
    /// change), whose open segments are then sealed, and it is published. Searches meanwhile keep their version.
    pub fn update_index<R>(&self, f: impl FnOnce(&mut ts_index::Index) -> R) -> R {
        let _u = self.index_writer.lock().expect("index writer");
        let mut next = (*self.index()).clone();
        let r = f(&mut next);
        next.seal();
        *self.index.write().expect("index") = Arc::new(next);
        r
    }

    /// Runs one background merge if the index has one due (`ts_index::Index::background_merge`): planned on the
    /// current version, made with no lock held while writes and searches go on, then committed as a new version
    /// (with what was deleted meanwhile carried over). False when there was none.
    pub fn merge_step(&self) -> bool {
        let Some(job) = self.index().background_merge() else { return false };
        let done = job.run();
        self.update_index(|ix| ix.commit_merge(done));
        true
    }

    /// Replaces the index with `ix` (sealed first): a load or a rebuild.
    fn publish_index(&self, ix: ts_index::Index) {
        self.replace_index(|_| (ix, ()));
    }

    /// Publishes the index `f` makes from the current version (sealed first): `update_index` for a change that
    /// builds a new index rather than changing a clone of the current one.
    fn replace_index<R>(&self, f: impl FnOnce(&ts_index::Index) -> (ts_index::Index, R)) -> R {
        let _u = self.index_writer.lock().expect("index writer");
        let (mut next, r) = f(&self.index());
        next.seal();
        *self.index.write().expect("index") = Arc::new(next);
        r
    }

    /// Takes the index out (an empty one left in its place), for tools that measure it.
    pub fn take_index(&self) -> Arc<ts_index::Index> {
        let _u = self.index_writer.lock().expect("index writer");
        std::mem::replace(&mut *self.index.write().expect("index"), Arc::new(ts_index::Index::new()))
    }

    /// Rebuilds the index from the stored documents (when there is no index snapshot to load: a first start on a
    /// v31 data directory, a changed schema or format). Returns the number of documents indexed.
    /// `vectors_dir` is where vector fields write their f32 vectors (memory when None).
    pub fn load_index(&self, vectors_dir: Option<&std::path::Path>) -> usize {
        use rayon::prelude::*;
        // Documents read in chunks by a thread of their own (the store's scan: reads and decompression), parsed and
        // tokenized in parallel, then indexed on every core (`BulkLoad`). One core for the scan, the writes and the
        // text postings made 8.8M documents take 55 minutes on 16 threads before the vector graph. 1024 documents a
        // chunk: ~64 per thread, and few parsed documents in flight (4096 raised the rebuild's peak memory by a third).
        const CHUNK: usize = 1024;
        let state = self.state();
        let settings = state.index_settings();
        let fields = &state.search_fields;
        let started = std::time::Instant::now();
        let mut load = ts_index::BulkLoad::new(fields, vectors_dir.map(std::path::Path::to_path_buf));
        let mut n = 0usize;
        let mut logged = std::time::Instant::now();
        let mut failed: Vec<(u32, String, String)> = Vec::new();
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<(u32, Box<[u8]>, Option<Box<[u8]>>)>>(2);
            let store = &self.store;
            let prefix = keys::seq_id_prefix(self.id);
            // Each document's kept `store: false` record read alongside (both in sequence-id order).
            let hidden_prefix = (!Self::kept_unstored(&state).is_empty()).then(|| keys::unstored_prefix(self.id));
            std::thread::Builder::new()
                .name("load-scan".into())
                .spawn_scoped(scope, move || {
                    let mut hidden = hidden_prefix.map(|p| store.scan_prefix(p).map_while(Result::ok).peekable());
                    let mut chunk = Vec::with_capacity(CHUNK);
                    for kv in store.scan_prefix(prefix) {
                        // A read error ends the scan, as before.
                        let Ok((k, v)) = kv else { break };
                        let seq_id = keys::deserialize_u32(&k[k.len() - 4..]);
                        let mut h = None;
                        if let Some(it) = hidden.as_mut() {
                            while it.peek().is_some_and(|(hk, _)| keys::deserialize_u32(&hk[hk.len() - 4..]) < seq_id) {
                                it.next();
                            }
                            if it.peek().is_some_and(|(hk, _)| keys::deserialize_u32(&hk[hk.len() - 4..]) == seq_id) {
                                h = it.next().map(|(_, hv)| hv);
                            }
                        }
                        chunk.push((seq_id, v, h));
                        if chunk.len() == CHUNK
                            && tx.send(std::mem::replace(&mut chunk, Vec::with_capacity(CHUNK))).is_err()
                        {
                            return;
                        }
                    }
                    if !chunk.is_empty() {
                        let _ = tx.send(chunk);
                    }
                })
                .expect("load-scan thread");
            for chunk in rx {
                let parsed: Vec<std::result::Result<ts_index::LoadDoc, (u32, String, String)>> = chunk
                    .par_iter()
                    .map(|(seq_id, raw, hidden)| match Self::indexable_doc_checked(&state, raw, hidden.as_deref()) {
                        Ok(doc) => {
                            let points = ts_index::points_from_doc(&doc, &state.schema.default_sorting_field);
                            let a = ts_index::Index::analyze_insert(&doc, fields, &settings.as_ref());
                            Ok((*seq_id, doc, points, a))
                        }
                        Err(reason) => Err((*seq_id, Self::stored_id(raw), reason)),
                    })
                    .collect();
                drop(chunk);
                let mut docs = Vec::with_capacity(parsed.len());
                for p in parsed {
                    match p {
                        Ok(d) => docs.push(d),
                        Err(f) => failed.push(f),
                    }
                }
                n += docs.len();
                load.add(docs);
                if logged.elapsed().as_secs() >= 60 {
                    logged = std::time::Instant::now();
                    eprintln!(
                        "collection {}: {n} documents indexed so far ({:.0}s)",
                        state.schema.name,
                        started.elapsed().as_secs_f64()
                    );
                }
            }
        });
        let mut ix = load.finish();
        ix.seal();
        if !ix.vectors.is_empty() && n > 0 {
            eprintln!(
                "collection {}: {n} documents indexed in {:.1}s; building the vector graphs",
                state.schema.name,
                started.elapsed().as_secs_f64()
            );
        }
        ix.build_vectors();
        ix.shrink_to_fit();
        self.publish_index(ix);
        self.num_documents.store(n as u64, Ordering::Relaxed);
        Self::log_unindexed(&state.schema.name, &failed);
        self.set_unindexed(failed.iter().map(|f| f.0).collect());
        n
    }
}

/// v31 `field::get_type`: the type of a json value (`string`, `float`, `int64`, `bool`, `object`, `T[]` from an
/// array's first element); None for null and empty arrays.
fn value_type(v: &Value) -> Option<String> {
    let single = |v: &Value| -> Option<&'static str> {
        match v {
            Value::String(_) => Some(ts_schema::types::STRING),
            Value::Number(n) if n.is_f64() => Some(ts_schema::types::FLOAT),
            Value::Number(_) => Some(ts_schema::types::INT64),
            Value::Bool(_) => Some(ts_schema::types::BOOL),
            Value::Object(_) => Some(ts_schema::types::OBJECT),
            _ => None,
        }
    };
    match v {
        Value::Array(a) => a.first().and_then(single).map(|t| format!("{t}[]")),
        _ => single(v).map(str::to_string),
    }
}

#[cfg(test)]
mod stored_keys_tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The partial parse is the whole parse with the skipped keys left out (same order, same values, exact floats),
    /// and refuses what the whole parse refuses.
    #[test]
    fn a_partial_parse_is_the_whole_one_filtered() {
        let raw = br#"{"id":"1","b":{"x":[1,2.5e-3,"s\/x"]},"embedding":[0.10000000000000001,-0.33333333333333331,1e300],"text":"a \"quoted\" \\ text","a":0.1,"id":"2","n":null}"#;
        let whole = Collection::parse_stored(raw).unwrap();
        let (include, exclude) = (BTreeSet::new(), ["embedding".to_string(), "text".to_string()].into_iter().collect());
        let keys = crate::prune::StoredKeys::new(&include, &exclude, Vec::new());
        let partial = Collection::parse_stored_keys(raw, Some(&keys)).unwrap();
        let expected: Map<String, Value> =
            whole.iter().filter(|(k, _)| keys.keep(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
        assert_eq!(partial, expected);
        assert_eq!(partial.keys().collect::<Vec<_>>(), ["id", "b", "a", "n"]);
        assert_eq!(partial["id"], "2");
        assert_eq!(partial["a"].as_f64(), Some(0.1));
        // Malformed JSON, also inside a skipped value, a trailing value, a non-object: refused as before.
        for bad in [&br#"{"id":"1","text":"open}"#[..], br#"{"id":"1","embedding":[1,]}"#, br#"{"id":"1"} x"#, b"[1]"] {
            assert!(Collection::parse_stored(bad).is_none());
            assert!(Collection::parse_stored_keys(bad, Some(&keys)).is_none(), "{}", String::from_utf8_lossy(bad));
        }
    }
}
