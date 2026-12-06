//! The in-memory index of a collection.
//! Insert and remove follow v31 `Index::index_field_in_memory` / `remove_field` (src/index.cpp:741, 7494).
//! Immutable compact segments (FST + bit-packing) come on top of this, with the same queries.

pub mod analyze;
pub mod bulk;
pub mod columns;
pub mod cow;
pub mod facets;
pub mod geo;
pub mod numeric;
pub mod persist;
pub mod postings;
pub mod text;
pub mod vectors;

use roaring::RoaringBitmap;
use serde_json::{Map, Value};
use std::collections::HashMap;
use ts_schema::{Field, types};

pub use bulk::{BulkLoad, LoadDoc};
pub use postings::{PostingList, Postings};
pub use text::TextField;

pub use numeric::NumField;

pub use facets::FacetField;

/// The allocator's purge of its freed pages (`set_memory_purge`; jemalloc's `arena.<all>.purge` in the server).
static MEMORY_PURGE: std::sync::OnceLock<fn() -> bool> = std::sync::OnceLock::new();

/// Sets what `purge_memory` calls: the server's allocator purge. jemalloc gives freed pages back after its decay
/// time (10 s); a bulk step that frees gigabytes of small blocks while it allocates their replacement (packing a
/// sealed field's postings, 1 GiB at a time) otherwise holds both for the step's length.
pub fn set_memory_purge(f: fn() -> bool) {
    let _ = MEMORY_PURGE.set(f);
}

/// Hands the allocator's freed pages back to the system now (nothing when no purge is set).
pub(crate) fn purge_memory() {
    if let Some(f) = MEMORY_PURGE.get() {
        f();
    }
}

/// The segment files of a snapshot's segment directory, parsed in parallel ahead of `Index::load`, which takes them
/// by name (a file none of the fields names is dropped unused; one that fails to parse here is read again where it is
/// named, which reports the error).
#[derive(Default)]
pub struct Prefetched {
    text: std::sync::Mutex<HashMap<String, text::SegData>>,
    num: std::sync::Mutex<HashMap<String, numeric::NumData>>,
    dict: std::sync::Mutex<HashMap<String, text::DictPart>>,
}

impl Prefetched {
    pub fn read(dir: &std::path::Path) -> Self {
        use rayon::prelude::*;
        let names: Vec<String> = std::fs::read_dir(dir)
            .map_or_default(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect());
        let pre = Prefetched::default();
        names.par_iter().for_each(|name| {
            if name.ends_with(".tseg") {
                if let Ok(d) = text::read_segment(&dir.join(name), name.clone()) {
                    pre.text.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(name.clone(), d);
                }
            } else if name.ends_with(".nseg")
                && let Ok(d) = numeric::read_file(&dir.join(name), name.clone())
            {
                pre.num.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(name.clone(), d);
            } else if name.ends_with(".tdict")
                && let Ok(d) = text::read_dict(&dir.join(name), name.clone())
            {
                pre.dict.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(name.clone(), d);
            }
        });
        pre
    }

    fn take_text(&self, name: &str) -> Option<text::SegData> {
        self.text.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(name)
    }

    fn take_dict(&self, name: &str) -> Option<text::DictPart> {
        self.dict.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(name)
    }

    fn take_num(&self, name: &str) -> Option<numeric::NumData> {
        self.num.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(name)
    }
}

/// A version of the index. A write batch makes the next version from a clone of the current one (a clone shares
/// everything: sealed segments, column chunks and vector fields, `cow`) and publishes it; searches keep the version
/// they started with.
#[derive(Debug, Default, Clone)]
pub struct Index {
    pub seq_ids: RoaringBitmap,
    /// Keyed by `Field::faceted_name()` (a non-string facet's tokens live under `_fstr_<name>`).
    pub text: HashMap<String, TextField>,
    pub num: HashMap<String, NumField>,
    pub facets: HashMap<String, FacetField>,
    /// v31 `sort_index`: seq_id → value (floats via `float_to_int64`, bools 0/1).
    pub sort: HashMap<String, columns::SortColumn>,
    /// v31 `str_sort_index`: each document's sort key and rank.
    pub str_sort: HashMap<String, columns::StrSortColumn>,
    /// v31 `reference_index`: seq_id → referenced seq_ids (reference helper fields).
    pub reference: HashMap<String, columns::RefColumn>,
    /// v31 `object_array_reference_index`: (seq_id, object index) → referenced seq_id.
    pub object_array_reference: HashMap<String, columns::PairColumn>,
    /// v31 `field_missing_index` for `track_missing_values` fields.
    pub missing: HashMap<String, RoaringBitmap>,
    /// v31 `sort_index` / `geo_array_index` of geopoint fields: each document's points, packed
    /// (`geo::pack`).
    pub geo: HashMap<String, columns::RefColumn>,
    /// v31 `GeoPolygonIndex` of each geopolygon field.
    pub geopolygons: HashMap<String, std::sync::Arc<geo::PolygonIndex>>,
    /// v31 `vector_index`: one per `float[]` field with `num_dim`.
    pub vectors: HashMap<String, std::sync::Arc<vectors::VectorField>>,
    /// Each document's default-sorting-field score (v31 `art_document::score`), when it has one: a term's
    /// best score for `MAX_SCORE` token ordering is the best over its documents.
    pub points: columns::SortColumn,
    /// Where vector fields keep their f32 vectors (memory when None).
    vector_dir: Option<std::path::PathBuf>,
    /// A load runs (`start_loading` .. `build_vectors`).
    loading: bool,
}

impl Index {
    /// Heap bytes of each part of the index by kind and field, biggest first (approximate: allocator rounding is
    /// left out; mapped posting blocks, numeric arrays and vectors are page cache, not heap).
    pub fn heap_report(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        out.extend(self.text.iter().map(|(n, f)| {
            (
                format!("text {} ({} segments)", n.replace(analyze::CASE_SUFFIX, " as written"), f.num_segments()),
                f.heap_bytes(),
            )
        }));
        out.extend(
            self.num
                .iter()
                .map(|(n, f)| (format!("numeric {}", n.replace(geo::CELLS_SUFFIX, " geo cells")), f.heap_bytes())),
        );
        out.extend(self.facets.iter().map(|(n, f)| (format!("facet {n}"), f.heap_bytes())));
        out.extend(
            self.sort.iter().map(|(n, c)| {
                (format!("sort {}", n.replace(analyze::LEAD_SUFFIX, " first paragraph")), c.heap_bytes())
            }),
        );
        out.extend(self.str_sort.iter().map(|(n, c)| (format!("string sort {n}"), c.heap_bytes())));
        out.extend(self.reference.iter().map(|(n, c)| (format!("reference {n}"), c.heap_bytes())));
        out.extend(self.object_array_reference.iter().map(|(n, c)| (format!("object reference {n}"), c.heap_bytes())));
        out.extend(self.geo.iter().map(|(n, c)| (format!("geo {n}"), c.heap_bytes())));
        out.extend(self.missing.iter().map(|(n, b)| (format!("missing {n}"), b.serialized_size())));
        out.extend(self.vectors.iter().map(|(n, v)| (format!("vector {n}"), v.bytes())));
        out.push(("points".into(), self.points.heap_bytes()));
        out.push(("seq ids".into(), self.seq_ids.serialized_size()));
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }
}

/// v31's string sort key (index.cpp:1225): the first token of `Tokenizer("", normalize, …, symbols {' '})`
/// (lowercased, punctuation dropped, spaces kept), cut to 2000 bytes (a character may be cut, as in v31).
pub fn str_sort_key(s: &str) -> Vec<u8> {
    let opts = ts_text::TokenizerOptions { normalize: true, symbols_to_index: b" ", ..Default::default() };
    let first = ts_text::Tokenizer::new(s, opts).ok().and_then(|mut t| t.next()).map_or_default(|t| t.text);
    let mut key = first.into_bytes();
    key.truncate(2000);
    key
}

/// v31 `Index::float_to_int64_t` (index.cpp:278): an order-preserving map of float bits to an integer.
pub fn float_to_int64(f: f32) -> i64 {
    let mut i = f.to_bits() as i32;
    if i < 0 {
        i ^= i32::MAX;
    }
    i64::from(i)
}

/// v31 `Index::int64_t_to_float`.
pub fn int64_to_float(n: i64) -> f32 {
    let mut i = n as i32;
    if i < 0 {
        i ^= i32::MAX;
    }
    f32::from_bits(i as u32)
}

/// v31 `Index::get_points_from_doc` (index.cpp:258).
pub fn points_from_doc(doc: &Map<String, Value>, default_sorting_field: &str) -> i64 {
    let Some(v) = doc.get(default_sorting_field) else { return i64::MIN };
    match v {
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0) as f32;
            let mut points = i64::from(f.to_bits() as i32 as u32);
            points ^= (points >> (i32::BITS - 2)) | i64::from(i32::MIN);
            -(i64::from(i32::MAX) - points)
        }
        Value::String(_) => 0,
        Value::Bool(b) => i64::from(*b),
        Value::Number(n) => n.as_i64().unwrap_or(0),
        _ => 0,
    }
}

/// Facet value string of one element, as v31 builds `facet_value_id_t` (index.cpp:803–877).
fn facet_value(field: &Field, v: &Value) -> Option<String> {
    let t = field.get_single_field_type();
    Some(match t {
        types::INT32 => (v.as_i64()? as i32).to_string(),
        types::INT64 => v.as_i64()?.to_string(),
        types::STRING => {
            let s = v.as_str()?;
            // facet_index_t::MAX_FACET_VAL_LEN = 255 bytes.
            let max = 255.min(s.len());
            String::from_utf8_lossy(&s.as_bytes()[..max]).into_owned()
        }
        types::FLOAT => ts_json::cnum::float_to_str(v.as_f64()? as f32),
        types::BOOL => (if v.as_bool()? { "true" } else { "false" }).to_string(),
        _ => return None,
    })
}

fn numeric_value(field: &Field, v: &Value) -> Option<i64> {
    match field.get_single_field_type() {
        types::INT32 => Some(i64::from(v.as_i64()? as i32)),
        types::INT64 => v.as_i64().or_else(|| v.as_array().and_then(|p| p.get(1)).and_then(Value::as_i64)),
        types::FLOAT => Some(float_to_int64(v.as_f64()? as f32)),
        types::BOOL => Some(i64::from(v.as_bool()?)),
        _ => None,
    }
}

/// A document's string fields tokenized ahead of `insert_analyzed` / `remove_analyzed`: the costly part of
/// indexing, done before taking the index lock so searches are held only while the postings change.
#[derive(Default)]
pub struct Analyzed {
    /// Field name → token offsets (insert).
    offsets: HashMap<String, analyze::Offsets>,
    /// Field name → tokens (remove).
    tokens: HashMap<String, Vec<String>>,
    /// `analyze::lead_column` → the first paragraph's end (insert).
    pub(crate) leads: Vec<(String, u32)>,
}

/// Text postings to take out (`remove_analyzed_with`), by field: each document's distinct tokens.
#[derive(Default)]
pub struct TextRemovals(HashMap<String, Vec<(u32, Vec<String>)>>);

impl TextRemovals {
    fn add(&mut self, field: &str, seq_id: u32, mut tokens: Vec<String>) {
        // A word's token comes once per place it is in the value: kept once, it holds far less for a batch.
        tokens.sort_unstable();
        tokens.dedup();
        match self.0.get_mut(field) {
            Some(docs) => docs.push((seq_id, tokens)),
            None => {
                self.0.insert(field.to_string(), vec![(seq_id, tokens)]);
            }
        }
    }
}

/// The text postings of a write batch grouped by field and term, built before taking the index lock:
/// `apply_text` then looks each term up once and writes its documents in id order. Each document appears
/// once in a batch, and an update's old values are removed before (`remove_analyzed`), so the postings end as they
/// would with the documents inserted one by one.
#[derive(Default)]
pub struct TextBatch {
    /// Field → term → its postings in the batch, and the batch's documents with a term there.
    fields: HashMap<String, (rustc_hash::FxHashMap<String, PostingList>, RoaringBitmap)>,
}

impl TextBatch {
    /// Moves the text offsets out of `a` (the document `seq_id`'s) into the batch's postings. Documents taken in
    /// ascending id order are appended to each list (any order gives the same lists, slower).
    pub fn take(&mut self, seq_id: u32, a: &mut Analyzed, fields: &[Field]) {
        for (name, offsets) in a.offsets.drain() {
            let key = if name.ends_with(analyze::CASE_SUFFIX) {
                name
            } else {
                let Some(f) = fields.iter().find(|f| f.name == name) else { continue };
                f.faceted_name()
            };
            let (terms, ids) = self.fields.entry(key).or_default();
            if !offsets.is_empty() {
                ids.insert(seq_id);
            }
            for (tok, offs) in offsets {
                terms.entry(tok).or_default().upsert(seq_id, &offs);
            }
        }
    }
}

/// A background merge planned on an index version (`Index::background_merge`).
pub enum MergeJob {
    Text(String, text::TextMerge),
    Num(String, numeric::NumMerge),
}

/// A background merge made, for `Index::commit_merge`.
pub enum MergeDone {
    Text(String, text::TextMerge, text::TextMerged),
    Num(String, numeric::NumMerge, numeric::NumMerged),
}

impl MergeJob {
    /// Makes the merged segment (with no lock held).
    pub fn run(self) -> MergeDone {
        match self {
            MergeJob::Text(name, m) => {
                let out = m.run();
                MergeDone::Text(name, m, out)
            }
            MergeJob::Num(name, m) => {
                let out = m.run();
                MergeDone::Num(name, m, out)
            }
        }
    }

    /// Live documents it covers.
    pub fn docs(&self) -> u64 {
        match self {
            MergeJob::Text(_, m) => m.docs(),
            MergeJob::Num(_, m) => m.docs(),
        }
    }
}

pub struct IndexSettings<'a> {
    pub symbols_to_index: &'a [u8],
    pub token_separators: &'a [u8],
}

impl Index {
    pub fn new() -> Self {
        Self::default()
    }

    /// Indexes the fields present in `doc` for `seq_id` (v31 `batch_memory_index` for one record).
    /// `doc` is the full document for a new record, or only the changed values for an update.
    pub fn insert(
        &mut self,
        seq_id: u32,
        doc: &Map<String, Value>,
        fields: &[Field],
        points: i64,
        is_update: bool,
        s: &IndexSettings<'_>,
    ) {
        let a = Self::analyze_insert(doc, fields, s);
        self.insert_analyzed(seq_id, doc, fields, points, is_update, a);
    }

    /// The tokens `insert` would compute for `doc` (no index needed).
    pub fn analyze_insert(doc: &Map<String, Value>, fields: &[Field], s: &IndexSettings<'_>) -> Analyzed {
        let mut a = Analyzed::default();
        for f in fields {
            let is_facet_field = f.facet && !f.is_geopoint() && !f.is_geopolygon();
            if f.index
                && (f.is_string() || is_facet_field)
                && let Some(offsets) = analyze::field_offsets(doc, f, s.symbols_to_index, s.token_separators)
            {
                a.offsets.insert(f.name.clone(), offsets);
            }
            if f.case_sensitive
                && let Some(offsets) = analyze::case_offsets(doc, f, s.symbols_to_index, s.token_separators)
            {
                a.offsets.insert(analyze::case_field(&f.name), offsets);
            }
            if f.ingress
                && f.index
                && f.type_ == types::STRING
                && let Some(end) = doc
                    .get(&f.name)
                    .and_then(Value::as_str)
                    .and_then(|t| analyze::lead_end(t, f, s.symbols_to_index, s.token_separators))
            {
                a.leads.push((analyze::lead_column(&f.name), end));
            }
        }
        a
    }

    /// The tokens `remove` would compute for `doc`.
    pub fn analyze_remove(doc: &Map<String, Value>, fields: &[Field], s: &IndexSettings<'_>) -> Analyzed {
        let mut a = Analyzed::default();
        for (name, v) in doc {
            let Some(f) = fields.iter().find(|f| &f.name == name) else { continue };
            if !f.index || !f.is_string() || (f.optional && v.is_null()) {
                continue;
            }
            let (symbols, seps) = analyze::field_chars(f, s.symbols_to_index, s.token_separators);
            a.tokens.insert(name.clone(), analyze::string_field_tokens(v, f, &symbols, &seps, false));
            if f.case_sensitive {
                a.tokens.insert(analyze::case_field(name), analyze::string_field_tokens(v, f, &symbols, &seps, true));
            }
        }
        a
    }

    /// The tokens of an update: `del_doc` (the changed fields' old values) to remove, `doc` (their new
    /// values) to insert. A changed value is removed whole and written whole: its document's entries for the field
    /// move to the open segment (`TextField`).
    pub fn analyze_update(
        del_doc: &Map<String, Value>,
        doc: &Map<String, Value>,
        fields: &[Field],
        s: &IndexSettings<'_>,
    ) -> (Analyzed, Analyzed) {
        (Self::analyze_remove(del_doc, fields, s), Self::analyze_insert(doc, fields, s))
    }

    /// `insert` with the tokens computed by `analyze_insert` for the same document.
    pub fn insert_analyzed(
        &mut self,
        seq_id: u32,
        doc: &Map<String, Value>,
        fields: &[Field],
        points: i64,
        is_update: bool,
        mut a: Analyzed,
    ) {
        if !is_update {
            self.seq_ids.insert(seq_id);
        }
        if points == i64::MIN {
            self.points.remove(seq_id);
        } else {
            self.points.set(seq_id, points);
        }
        for (column, end) in a.leads.drain(..) {
            self.sort.entry(column).or_default().set(seq_id, i64::from(end));
        }
        for f in fields {
            if !f.index || !doc.contains_key(&f.name) {
                continue;
            }
            let offsets = a.offsets.remove(&f.name);
            self.insert_field(seq_id, doc, f, offsets);
            if f.case_sensitive
                && let Some((name, offsets)) = a.offsets.remove_entry(&analyze::case_field(&f.name))
            {
                let tf = self.text.entry(name).or_default();
                tf.claim(seq_id);
                for (tok, offs) in offsets {
                    tf.upsert(tok, seq_id, &offs);
                }
            }
        }
    }

    /// Writes the postings of a `TextBatch` (the documents' other values went in with `insert_analyzed`) and seals
    /// them (the end of a write).
    pub fn apply_text(&mut self, batch: TextBatch) {
        for (field, (terms, ids)) in batch.fields {
            let tf = self.text.entry(field).or_default();
            for id in &ids {
                tf.claim(id);
            }
            if tf.open_is_empty() {
                tf.seal_lists(terms);
            } else {
                for (tok, l) in terms {
                    tf.upsert_list(tok, l);
                }
            }
        }
        self.seal();
    }

    /// Writes the postings of a `TextBatch` into the open segments and leaves them open: a rebuild from the store
    /// writes a batch at a time and seals once at the end, as inserting the documents one by one did.
    pub fn write_text(&mut self, batch: TextBatch) {
        for (field, (terms, ids)) in batch.fields {
            let tf = self.text.entry(field).or_default();
            for id in &ids {
                tf.claim(id);
            }
            for (tok, l) in terms {
                tf.upsert_list(tok, l);
            }
        }
    }

    /// Heap bytes of the sealed segments not in a file yet: what a snapshot would write out and map.
    pub fn unfiled_segment_bytes(&self) -> usize {
        self.text.values().map(text::TextField::unfiled_bytes).sum::<usize>()
            + self.num.values().map(numeric::NumField::unfiled_bytes).sum::<usize>()
    }

    /// Seals what the writes since the last seal put in the open segments of the text and numeric fields (the end
    /// of a write).
    pub fn seal(&mut self) {
        for tf in self.text.values_mut() {
            tf.seal();
        }
        for nf in self.num.values_mut() {
            nf.seal();
        }
    }

    /// The final state of tracked-missing fields (end of `batch_memory_index`).
    pub fn update_missing(&mut self, seq_id: u32, final_doc: &Map<String, Value>, fields: &[Field]) {
        for f in fields.iter().filter(|f| f.track_missing_values) {
            let missing = final_doc.get(&f.name).is_none_or(Value::is_null);
            let b = self.missing.entry(f.name.clone()).or_default();
            if missing {
                b.insert(seq_id);
            } else {
                b.remove(seq_id);
            }
        }
    }

    /// The vector index of a `float[]` field with `num_dim`, made when missing (v31 makes it with the field:
    /// `Index` constructor and `refresh_schemas`).
    fn vector_field_mut(&mut self, f: &Field) -> &vectors::VectorField {
        let param = |k: &str, d: usize| f.hnsw_params.get(k).and_then(Value::as_u64).map_or(d, |x| x as usize);
        let (m, efc) = (param("M", 16), param("ef_construction", 200));
        let cosine = f.vec_dist == ts_schema::VecDist::Cosine;
        let (loading, file) = (self.loading, self.vector_dir.as_ref().map(|d| d.join(vectors::file_name(&f.name))));
        self.vectors.entry(f.name.clone()).or_insert_with(|| {
            let vf = vectors::VectorField::new(f.num_dim, cosine, m, efc, file);
            if loading {
                vf.start_loading();
            }
            std::sync::Arc::new(vf)
        })
    }

    /// Takes in the structures of `other`, an index of other fields (`BulkLoad`: one per field); its documents and
    /// points are not taken.
    /// Takes `other`'s field indexes in (a field of both keeps `other`'s): a bulk load's per-field indexes, an
    /// altered field built on the side.
    pub fn absorb(&mut self, other: Index) {
        let Index {
            seq_ids: _,
            text,
            num,
            facets,
            sort,
            str_sort,
            reference,
            object_array_reference,
            missing,
            geo,
            geopolygons,
            vectors,
            points: _,
            vector_dir: _,
            loading: _,
        } = other;
        self.text.extend(text);
        self.num.extend(num);
        self.facets.extend(facets);
        self.sort.extend(sort);
        self.str_sort.extend(str_sort);
        self.reference.extend(reference);
        self.object_array_reference.extend(object_array_reference);
        self.missing.extend(missing);
        self.geo.extend(geo);
        self.geopolygons.extend(geopolygons);
        self.vectors.extend(vectors);
    }

    /// v31 `Index::refresh_schemas` for added fields: a vector field's index exists from the start (empty).
    pub fn add_fields(&mut self, fields: &[Field]) {
        for f in fields.iter().filter(|f| f.type_ == types::FLOAT_ARRAY && f.num_dim > 0) {
            self.vector_field_mut(f);
        }
    }

    /// This index without any document: what a collection of `fields` with none loads to (`add_fields`). Its vector
    /// fields stay, their documents removed in place as `remove_analyzed` removes them (the vectors' file and slots
    /// are shared with the versions searches still hold).
    pub fn emptied(&self, fields: &[Field]) -> Index {
        for vf in self.vectors.values() {
            for seq_id in &self.seq_ids {
                vf.remove(seq_id);
            }
        }
        let mut ix = Index { vectors: self.vectors.clone(), vector_dir: self.vector_dir.clone(), ..Index::default() };
        ix.add_fields(fields);
        ix
    }

    fn insert_field(&mut self, seq_id: u32, doc: &Map<String, Value>, f: &Field, offsets: Option<analyze::Offsets>) {
        let v = &doc[&f.name];
        let is_facet_field = f.facet && !f.is_geopoint() && !f.is_geopolygon();
        if f.is_string() || is_facet_field {
            if f.facet {
                let vals: Vec<&Value> =
                    if f.is_array() { v.as_array().map_or_default(|a| a.iter().collect()) } else { vec![v] };
                let strs: Vec<String> = vals.into_iter().filter_map(|x| facet_value(f, x)).collect();
                self.facets.entry(f.name.clone()).or_default().insert(seq_id, &strs);
            }
            if let Some(offsets) = offsets {
                let tf = self.text.entry(f.faceted_name()).or_default();
                tf.claim(seq_id);
                for (tok, offs) in offsets {
                    tf.upsert(tok, seq_id, &offs);
                }
            }
        }
        if f.is_string() {
            if f.is_str_sortable()
                && let Some(st) = v.as_str()
            {
                self.str_sort.entry(f.name.clone()).or_default().set(seq_id, &str_sort_key(st));
            }
            return;
        }
        if f.is_geopoint() {
            let col = self.geo.entry(f.name.clone()).or_default();
            let cells = self.num.entry(geo::cells_field(&f.name)).or_default();
            cells.claim(seq_id);
            for (lat, lng) in geo::value_points(v) {
                let packed = geo::pack(lat, lng);
                col.push(seq_id, packed);
                cells.insert(geo::cell(packed), seq_id);
            }
            return;
        }
        if f.is_geopolygon() {
            let coords: Vec<f64> = v.as_array().map_or_default(|a| a.iter().filter_map(Value::as_f64).collect());
            let _ = std::sync::Arc::make_mut(self.geopolygons.entry(f.name.clone()).or_default()).add(&coords, seq_id);
            return;
        }
        if f.type_ == types::FLOAT_ARRAY && f.num_dim > 0 {
            let vals: Option<Vec<f32>> =
                v.as_array().map(|a| a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect());
            if let Some(vals) = vals.filter(|x| x.len() == f.num_dim) {
                self.vector_field_mut(f).upsert(seq_id, &vals);
            }
            return;
        }
        let nf = self.num.entry(f.name.clone()).or_default();
        nf.claim(seq_id);
        let vals: Vec<&Value> =
            if f.is_array() { v.as_array().map_or_default(|a| a.iter().collect()) } else { vec![v] };
        let is_obj_arr_ref = f.is_array() && f.nested && f.is_reference_helper;
        for x in &vals {
            if let Some(n) = numeric_value(f, x) {
                nf.insert(n, seq_id);
                if f.is_reference_helper {
                    self.reference.entry(f.name.clone()).or_default().push(seq_id, n);
                }
                if is_obj_arr_ref && let Some(idx) = x.get(0).and_then(Value::as_u64) {
                    self.object_array_reference.entry(f.name.clone()).or_default().insert((seq_id, idx as u32), n);
                }
            }
        }
        if f.is_num_sortable()
            && !f.is_array()
            && let Some(n) = vals.first().and_then(|x| numeric_value(f, x))
        {
            let n = if f.is_integer() { vals[0].as_i64().unwrap_or(n) } else { n };
            self.sort.entry(f.name.clone()).or_default().set(seq_id, n);
        }
    }

    /// v31 `Index::remove` / `remove_field`: removes the values in `doc` for `seq_id`.
    pub fn remove(
        &mut self,
        seq_id: u32,
        doc: &Map<String, Value>,
        fields: &[Field],
        is_update: bool,
        s: &IndexSettings<'_>,
    ) {
        let a = Self::analyze_remove(doc, fields, s);
        self.remove_analyzed(seq_id, doc, fields, is_update, a);
    }

    /// `remove` with the tokens computed by `analyze_remove` for the same document.
    pub fn remove_analyzed(
        &mut self,
        seq_id: u32,
        doc: &Map<String, Value>,
        fields: &[Field],
        is_update: bool,
        a: Analyzed,
    ) {
        let mut text = TextRemovals::default();
        self.remove_analyzed_with(seq_id, doc, fields, is_update, a, &mut text);
        self.remove_text(text);
    }

    /// `remove_analyzed` with the document's text postings left in `text`, for `remove_text` to take out with those
    /// of the other documents of a delete.
    pub fn remove_analyzed_with(
        &mut self,
        seq_id: u32,
        doc: &Map<String, Value>,
        fields: &[Field],
        is_update: bool,
        mut a: Analyzed,
        text: &mut TextRemovals,
    ) {
        for (name, v) in doc {
            let Some(f) = fields.iter().find(|f| &f.name == name) else { continue };
            if !f.index {
                continue;
            }
            if f.track_missing_values
                && let Some(b) = self.missing.get_mut(name)
            {
                b.remove(seq_id);
            }
            if f.optional && v.is_null() {
                continue;
            }
            if f.is_string() {
                if self.text.contains_key(name) {
                    text.add(name, seq_id, a.tokens.remove(name).unwrap_or_default());
                }
                if f.case_sensitive {
                    let case = analyze::case_field(name);
                    if self.text.contains_key(&case) {
                        let tokens = a.tokens.remove(&case).unwrap_or_default();
                        text.add(&case, seq_id, tokens);
                    }
                }
            } else if f.num_dim > 0 {
                if let Some(vf) = self.vectors.get_mut(name) {
                    vf.remove(seq_id);
                }
            } else if f.is_geopoint() {
                if let Some(c) = self.geo.get_mut(name) {
                    if let Some(cells) = self.num.get_mut(&geo::cells_field(name)) {
                        let of_doc: Vec<i64> = c.get(seq_id).iter().map(|p| geo::cell(*p)).collect();
                        cells.remove_doc(seq_id, &of_doc);
                    }
                    c.remove(seq_id);
                }
            } else if f.is_geopolygon() {
                if let Some(m) = self.geopolygons.get_mut(name) {
                    std::sync::Arc::make_mut(m).remove(seq_id);
                }
            } else {
                let vals: Vec<&Value> =
                    if f.is_array() { v.as_array().map_or_default(|a| a.iter().collect()) } else { vec![v] };
                let mut facet_tokens: Vec<String> = Vec::new();
                let mut nums: Vec<i64> = Vec::new();
                for x in vals {
                    let Some(n) = numeric_value(f, x) else { continue };
                    nums.push(n);
                    if f.facet {
                        // `remove_facet_token`: the value's string token under `_fstr_<name>`.
                        let tok = match f.get_single_field_type() {
                            types::FLOAT => ts_json::cnum::float_to_str(x.as_f64().unwrap_or(0.0) as f32),
                            types::BOOL => (if x.as_bool().unwrap_or(false) { "1" } else { "0" }).to_string(),
                            _ => n.to_string(),
                        };
                        facet_tokens.push(tok);
                    }
                    if let Some(r) = self.reference.get_mut(name) {
                        r.remove(seq_id);
                    }
                    if let (Some(oar), Some(idx)) =
                        (self.object_array_reference.get_mut(name), x.get(0).and_then(Value::as_u64))
                    {
                        oar.remove(&(seq_id, idx as u32));
                    }
                }
                if let Some(nf) = self.num.get_mut(name) {
                    nf.remove_doc(seq_id, &nums);
                }
                if !facet_tokens.is_empty() {
                    let faceted = f.faceted_name();
                    if self.text.contains_key(&faceted) {
                        text.add(&faceted, seq_id, facet_tokens);
                    }
                }
            }
            if let Some(ff) = self.facets.get_mut(name) {
                ff.remove(seq_id);
            }
            if let Some(m) = self.sort.get_mut(name) {
                m.remove(seq_id);
            }
            if let Some(m) = self.str_sort.get_mut(name) {
                m.remove(seq_id);
            }
            if f.ingress
                && let Some(m) = self.sort.get_mut(&analyze::lead_column(name))
            {
                m.remove(seq_id);
            }
        }
        if !is_update {
            for b in self.missing.values_mut() {
                b.remove(seq_id);
            }
            self.seq_ids.remove(seq_id);
            self.points.remove(seq_id);
        }
    }

    /// Takes the text postings `remove_analyzed_with` left in `text` out of their fields.
    pub fn remove_text(&mut self, text: TextRemovals) {
        for (field, docs) in text.0 {
            if let Some(tf) = self.text.get_mut(&field) {
                let docs: Vec<(u32, &[String])> = docs.iter().map(|(id, t)| (*id, &t[..])).collect();
                tf.remove_docs(&docs);
            }
        }
    }

    /// v31 `Index::refresh_schemas` for a dropped field (index.cpp:7877): every structure that held its values
    /// (postings, the facet-string postings of a non-string facet, numeric, facet, sort, reference, vector and
    /// missing-value indexes).
    pub fn drop_field(&mut self, f: &Field) {
        self.text.remove(&f.name);
        self.text.remove(&f.faceted_name());
        self.text.remove(&analyze::case_field(&f.name));
        self.sort.remove(&analyze::lead_column(&f.name));
        self.num.remove(&f.name);
        self.facets.remove(&f.name);
        self.sort.remove(&f.name);
        self.str_sort.remove(&f.name);
        self.reference.remove(&f.name);
        self.geo.remove(&f.name);
        self.num.remove(&geo::cells_field(&f.name));
        self.geopolygons.remove(&f.name);
        self.object_array_reference.remove(&f.name);
        self.missing.remove(&f.name);
        self.vectors.remove(&f.name);
    }

    /// A term's best default-sorting-field score (v31 `art_leaf::max_score`), over its current documents.
    pub fn max_points(&self, postings: &Postings<'_>) -> i64 {
        if self.points.is_empty() {
            return i64::MIN;
        }
        postings.ids().map(|id| self.points.get(id).unwrap_or(i64::MIN)).max().unwrap_or(i64::MIN)
    }

    /// The next merge too big for a write, if a field has one (text fields first, by name): planned on this
    /// version, `MergeJob::run` makes it with no lock held, and `commit_merge` puts it in a later version.
    pub fn background_merge(&self) -> Option<MergeJob> {
        let mut text: Vec<&String> = self.text.keys().collect();
        text.sort();
        for name in text {
            if let Some(m) = self.text[name].background_merge() {
                return Some(MergeJob::Text(name.clone(), m));
            }
        }
        let mut num: Vec<&String> = self.num.keys().collect();
        num.sort();
        for name in num {
            if let Some(m) = self.num[name].background_merge() {
                return Some(MergeJob::Num(name.clone(), m));
            }
        }
        None
    }

    /// Puts a background merge in place (false when its field or segments are gone).
    pub fn commit_merge(&mut self, done: MergeDone) -> bool {
        match done {
            MergeDone::Text(name, m, out) => match self.text.get_mut(&name) {
                Some(tf) => tf.commit_merge(&m, out),
                None => {
                    m.release();
                    false
                }
            },
            MergeDone::Num(name, m, out) => match self.num.get_mut(&name) {
                Some(nf) => nf.commit_merge(&m, out),
                None => {
                    m.release();
                    false
                }
            },
        }
    }

    /// Releases the spare capacity a bulk load leaves behind.
    pub fn shrink_to_fit(&mut self) {
        for tf in self.text.values_mut() {
            tf.shrink_to_fit();
        }
        for ff in self.facets.values_mut() {
            ff.shrink_to_fit();
        }
        for c in self.sort.values_mut() {
            c.shrink_to_fit();
        }
        for c in self.reference.values_mut() {
            c.shrink_to_fit();
        }
        for c in self.object_array_reference.values_mut() {
            c.shrink_to_fit();
        }
        for c in self.str_sort.values_mut() {
            c.shrink_to_fit();
        }
        for c in self.geo.values_mut() {
            c.shrink_to_fit();
        }
    }

    /// Where vector fields keep their f32 vectors (`<data-dir>/vectors/<collection id>`; memory when None).
    pub fn set_vector_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.vector_dir = dir;
    }

    /// Starts a bulk load: vector fields write their f32 vectors straight to their files until
    /// `build_vectors`.
    pub fn start_loading(&mut self) {
        self.loading = true;
    }

    /// Makes the vector fields' f32 files durable.
    pub fn sync_vectors(&self) -> std::io::Result<()> {
        for vf in self.vectors.values() {
            vf.sync()?;
        }
        Ok(())
    }

    /// The end of a write batch: the vectors it wrote go into the graphs (`reuse`: see `grow_vectors`).
    pub fn commit_vectors(&mut self, reuse: bool) {
        let links = self.grow_vectors(reuse);
        self.link_vectors(&links);
    }

    /// The exclusive half of `commit_vectors`: the batch's vectors go into their files and graphs (in hidden
    /// nodes' slots when `reuse`, false while the f32 files are being copied; appended otherwise), unlinked.
    /// `link_vectors` (under a shared borrow, while searches run) links them.
    pub fn grow_vectors(&mut self, reuse: bool) -> Vec<(String, vectors::Grown)> {
        self.vectors.iter_mut().filter_map(|(name, vf)| vf.commit_grow(reuse).map(|g| (name.clone(), g))).collect()
    }

    pub fn link_vectors(&self, links: &[(String, vectors::Grown)]) {
        for (name, g) in links {
            if let Some(vf) = self.vectors.get(name) {
                vf.link_from(g);
            }
        }
    }

    /// Links the vectors written so far into their HNSW graphs (after a load).
    pub fn build_vectors(&mut self) {
        self.loading = false;
        for vf in self.vectors.values_mut() {
            vf.build();
        }
    }

    /// Writes the whole index (the snapshot body), every map in key order, the text segments inline.
    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        self.save_to(w, None)
    }

    /// `save` with the sealed text segments in files of their own (`text::SegFiles`; written for those not in one).
    pub fn save_with_files(&self, w: &mut dyn std::io::Write, files: &mut text::SegFiles) -> std::io::Result<()> {
        self.save_to(w, Some(files))
    }

    /// The segments a snapshot wrote, read back from their files, in place of their heap copies (D1: the posting
    /// blocks go to the page cache).
    pub fn adopt_segment_files(&mut self, written: &[text::Adopted]) -> usize {
        written
            .iter()
            .filter(|a| match a {
                text::Adopted::Text(field, old, new) => self.text.get_mut(field).is_some_and(|tf| tf.adopt(old, new)),
                text::Adopted::Num(field, old, new) => self.num.get_mut(field).is_some_and(|nf| nf.adopt(old, new)),
            })
            .count()
    }

    fn save_to(&self, w: &mut dyn std::io::Write, mut files: Option<&mut text::SegFiles>) -> std::io::Result<()> {
        use persist::*;
        fn sorted<V>(m: &HashMap<String, V>) -> Vec<(&String, &V)> {
            let mut v: Vec<(&String, &V)> = m.iter().collect();
            v.sort_by(|a, b| a.0.cmp(b.0));
            v
        }
        put_bitmap(w, &self.seq_ids)?;
        let text = sorted(&self.text);
        put_u64(w, text.len() as u64)?;
        for (name, tf) in text {
            put_str(w, name)?;
            tf.save(w, name, files.as_deref_mut())?;
        }
        let num = sorted(&self.num);
        put_u64(w, num.len() as u64)?;
        for (name, nf) in num {
            put_str(w, name)?;
            nf.save(w, name, files.as_deref_mut())?;
        }
        let facets = sorted(&self.facets);
        put_u64(w, facets.len() as u64)?;
        for (name, ff) in facets {
            put_str(w, name)?;
            ff.save(w)?;
        }
        let sort = sorted(&self.sort);
        put_u64(w, sort.len() as u64)?;
        for (name, c) in sort {
            put_str(w, name)?;
            c.save(w)?;
        }
        let str_sort = sorted(&self.str_sort);
        put_u64(w, str_sort.len() as u64)?;
        for (name, m) in str_sort {
            put_str(w, name)?;
            m.save(w)?;
        }
        let reference = sorted(&self.reference);
        put_u64(w, reference.len() as u64)?;
        for (name, c) in reference {
            put_str(w, name)?;
            c.save(w)?;
        }
        let oar = sorted(&self.object_array_reference);
        put_u64(w, oar.len() as u64)?;
        for (name, m) in oar {
            put_str(w, name)?;
            let v = m.sorted();
            put_u64(w, v.len() as u64)?;
            for ((seq, idx), r) in v {
                put_u32(w, seq)?;
                put_u32(w, idx)?;
                put_i64(w, r)?;
            }
        }
        let missing = sorted(&self.missing);
        put_u64(w, missing.len() as u64)?;
        for (name, b) in missing {
            put_str(w, name)?;
            put_bitmap(w, b)?;
        }
        let vectors = sorted(&self.vectors);
        put_u64(w, vectors.len() as u64)?;
        for (name, vf) in vectors {
            put_str(w, name)?;
            vf.save(w)?;
        }
        let points = self.points.entries();
        put_u64(w, points.len() as u64)?;
        for (seq, p) in points {
            put_u32(w, seq)?;
            put_i64(w, p)?;
        }
        let geo = sorted(&self.geo);
        put_u64(w, geo.len() as u64)?;
        for (name, c) in geo {
            put_str(w, name)?;
            c.save(w)?;
        }
        let polygons = sorted(&self.geopolygons);
        put_u64(w, polygons.len() as u64)?;
        for (name, m) in polygons {
            put_str(w, name)?;
            let v = m.coords();
            put_u64(w, v.len() as u64)?;
            for (seq, coords) in v {
                put_u32(w, seq)?;
                let bits: Vec<i64> = coords.iter().map(|x| x.to_bits() as i64).collect();
                put_i64s(w, &bits)?;
            }
        }
        Ok(())
    }

    /// An index written by `save`; vector fields map their f32 files from `vector_dir`, text segments in files of
    /// their own are read (mapped) from `seg_dir`.
    pub fn load(
        r: &mut persist::Source<'_>,
        vector_dir: Option<std::path::PathBuf>,
        seg_dir: Option<&std::path::Path>,
    ) -> std::io::Result<Self> {
        use persist::*;
        // The segment files parsed on every core first (a restart of 8.85M documents spent half of its 47 s parsing
        // them one after another), and the facet fields' value maps built side by side at the end.
        let pre = seg_dir.map(Prefetched::read);
        let mut ix = Index { seq_ids: get_bitmap(r)?, vector_dir: vector_dir.clone(), ..Index::default() };
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.text.insert(name, TextField::load_with(r, seg_dir, pre.as_ref())?);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.num.insert(name, NumField::load_with(r, seg_dir, pre.as_ref())?);
        }
        drop(pre);
        let mut facets = Vec::new();
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            facets.push((name, FacetField::load_raw(r)?));
        }
        {
            use rayon::prelude::*;
            ix.facets = facets.into_par_iter().map(|(name, f)| (name, f.finish())).collect();
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.sort.insert(name, columns::SortColumn::load(r)?);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.str_sort.insert(name, columns::StrSortColumn::load(r)?);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.reference.insert(name, columns::RefColumn::load(r)?);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            let mut m = columns::PairColumn::default();
            for _ in 0..get_len(r)? {
                let seq = get_u32(r)?;
                let idx = get_u32(r)?;
                m.insert((seq, idx), get_i64(r)?);
            }
            ix.object_array_reference.insert(name, m);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.missing.insert(name, get_bitmap(r)?);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            let file = vector_dir.as_ref().map(|d| d.join(vectors::file_name(&name)));
            ix.vectors.insert(name, std::sync::Arc::new(vectors::VectorField::load(r, file)?));
        }
        for _ in 0..get_len(r)? {
            let seq = get_u32(r)?;
            ix.points.set(seq, get_i64(r)?);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            ix.geo.insert(name, columns::RefColumn::load(r)?);
        }
        // A snapshot from before the cell indexes (`geo::CELLS_SUFFIX`) has the points only.
        for (name, col) in &ix.geo {
            let key = geo::cells_field(name);
            if ix.num.contains_key(&key) {
                continue;
            }
            let mut cells = NumField::default();
            for seq in &ix.seq_ids {
                cells.claim(seq);
                for p in col.get(seq) {
                    cells.insert(geo::cell(*p), seq);
                }
            }
            cells.seal();
            ix.num.insert(key, cells);
        }
        for _ in 0..get_len(r)? {
            let name = get_str(r)?;
            let mut m = geo::PolygonIndex::default();
            for _ in 0..get_len(r)? {
                let seq = get_u32(r)?;
                let coords: Vec<f64> = get_i64s(r)?.into_iter().map(|b| f64::from_bits(b as u64)).collect();
                let _ = m.add(&coords, seq);
            }
            ix.geopolygons.insert(name, std::sync::Arc::new(m));
        }
        Ok(ix)
    }

    /// The index's contents as sorted lines (documents, postings with offsets, values), whatever the layout:
    /// for checks that two indexes built different ways hold the same thing.
    pub fn canonical(&self) -> Vec<String> {
        let mut out = vec![format!("seq_ids {:?}", self.seq_ids.iter().collect::<Vec<_>>())];
        for (name, tf) in &self.text {
            for (term, list) in tf.iter() {
                list.for_each(|id, offs| out.push(format!("text {name} {term} {id} {offs:?}")));
            }
        }
        for (name, nf) in &self.num {
            for (v, ids) in nf.entries() {
                out.push(format!("num {name} {v} {:?}", ids.iter().collect::<Vec<_>>()));
            }
        }
        for seq in &self.seq_ids {
            for (name, ff) in &self.facets {
                let vals: Vec<&str> = ff.doc_values(seq).iter().map(|v| ff.value(*v)).collect();
                if !vals.is_empty() {
                    out.push(format!("facet {name} {seq} {vals:?}"));
                }
            }
            for (name, c) in &self.sort {
                if let Some(v) = c.get(seq) {
                    out.push(format!("sort {name} {seq} {v}"));
                }
            }
            for (name, m) in &self.str_sort {
                if let Some(v) = m.get(seq) {
                    out.push(format!("str_sort {name} {seq} {}", String::from_utf8_lossy(v)));
                }
            }
            for (name, c) in &self.reference {
                if !c.get(seq).is_empty() {
                    out.push(format!("reference {name} {seq} {:?}", c.get(seq)));
                }
            }
            for (name, vf) in &self.vectors {
                if let Some(v) = vf.get(seq) {
                    out.push(format!("vector {name} {seq} {v:?}"));
                }
            }
            if let Some(p) = self.points.get(seq) {
                out.push(format!("points {seq} {p}"));
            }
        }
        for (name, m) in &self.object_array_reference {
            for ((seq, idx), r) in m.sorted() {
                out.push(format!("oar {name} {seq} {idx} {r}"));
            }
        }
        for (name, b) in &self.missing {
            out.push(format!("missing {name} {:?}", b.iter().collect::<Vec<_>>()));
        }
        out.sort();
        out
    }

    pub fn num_docs(&self) -> u64 {
        self.seq_ids.len()
    }
}

/// The tests' random numbers: xorshift64 from `seed`, each call a number below its `n` (repeatable, no crate).
#[cfg(test)]
pub(crate) fn xorshift(mut seed: u64) -> impl FnMut(u64) -> u64 {
    move |n| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A geopoint field's cell index (`geo::CELLS_SUFFIX`) holds the documents' points through inserts, updates
    /// and removes, and a snapshot from before the cell indexes gets them at load.
    #[test]
    fn geopoint_cells_follow_the_points() {
        let mut loc = Field::new("loc", types::GEOPOINT_ARRAY, false);
        loc.index = true;
        let fields = vec![loc];
        let s = IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let mut next = crate::xorshift(0x5EED_6E0C);
        let mut deg = |lo: f64, hi: f64| lo + next(1_000_000) as f64 / 1_000_000.0 * (hi - lo);
        // Half the points around one city, the rest anywhere.
        let mut points = |n: u64| -> Vec<(f64, f64)> {
            (0..1 + n % 3)
                .map(|i| {
                    if (n + i).is_multiple_of(2) {
                        (deg(-35.0, -32.0), deg(149.5, 152.5))
                    } else {
                        (deg(-90.0, 90.0), deg(-180.0, 180.0))
                    }
                })
                .collect()
        };
        let doc = |ps: &[(f64, f64)]| {
            json!({"loc": ps.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>()}).as_object().unwrap().clone()
        };
        let mut ix = Index::new();
        let mut docs: HashMap<u32, Vec<(f64, f64)>> = HashMap::new();
        for id in 0..400u32 {
            let ps = points(u64::from(id));
            ix.insert(id, &doc(&ps), &fields, 0, false, &s);
            docs.insert(id, ps);
        }
        ix.seal();
        for round in 0..600u32 {
            let id = (round * 7919) % 450;
            if let Some(old) = docs.remove(&id) {
                let removed = round % 5 == 0;
                ix.remove(id, &doc(&old), &fields, !removed, &s);
                if removed {
                    continue;
                }
            }
            let ps = points(u64::from(round));
            ix.insert(id, &doc(&ps), &fields, 0, ix.seq_ids.contains(id), &s);
            docs.insert(id, ps);
            if round % 50 == 49 {
                ix.seal();
            }
        }
        let near = |ix: &Index, b: ((f64, f64), Option<(f64, f64)>)| -> RoaringBitmap {
            let cells = &ix.num[&geo::cells_field("loc")];
            geo::cell_ranges(&[b])
                .into_iter()
                .map(|(lo, hi)| cells.range(std::ops::Bound::Included(lo), std::ops::Bound::Included(hi)))
                .fold(RoaringBitmap::new(), |a, b| a | b)
        };
        let mut old = ix.clone();
        old.num.remove(&geo::cells_field("loc"));
        let mut bytes = Vec::new();
        old.save(&mut bytes).expect("save");
        let mut loaded = Index::load(&mut persist::Source::stream(&mut &bytes[..]), None, None).expect("load");
        // A write after the load, and the background merges: the segment the load made keeps its documents.
        let ps = points(7);
        for x in [&mut ix, &mut loaded] {
            for write in [false, true] {
                if write {
                    x.insert(1000, &doc(&ps), &fields, 0, false, &s);
                    x.seal();
                }
                while let Some(job) = x.background_merge() {
                    assert!(x.commit_merge(job.run()));
                }
            }
        }
        docs.insert(1000, ps);
        assert!(loaded.canonical() == ix.canonical());
        let mut rand = crate::xorshift(0xB0C5);
        for round in 0..200u64 {
            let (lat, lng) = (-33.5 - rand(1000) as f64 / 500.0, 151.0 + rand(1000) as f64 / 500.0);
            let half = rand(3000) as f64 / 1000.0;
            let b = ((lat - half, lat + half), (round % 4 != 0).then_some((lng, half)));
            let ranges = geo::cell_ranges(&[b]);
            let want: RoaringBitmap = docs
                .iter()
                .filter(|(_, ps)| {
                    ps.iter()
                        .any(|(a, o)| ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&geo::cell(geo::pack(*a, *o)))))
                })
                .map(|(id, _)| *id)
                .collect();
            assert_eq!(near(&ix, b), want, "box {b:?}");
            assert_eq!(near(&loaded, b), want, "box {b:?} after a load");
        }
    }

    #[test]
    fn float_bits_preserve_order() {
        let vals = [-3.5f32, -1.0, -0.0, 0.0, 0.5, 2.0, 1e9];
        for w in vals.windows(2) {
            assert!(float_to_int64(w[0]) <= float_to_int64(w[1]), "{w:?}");
        }
        assert_eq!(int64_to_float(float_to_int64(2.5)), 2.5);
    }

    #[test]
    fn an_analyzed_update_leaves_the_postings_a_remove_and_insert_leaves() {
        let mut title = Field::new("title", types::STRING, false);
        title.index = true;
        let mut tags = Field::new("tags", types::STRING_ARRAY, true);
        tags.facet = true;
        let fields = vec![title, tags];
        let s = IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let mut next = crate::xorshift(0x9E37_79B9_7F4A_7C15u64);
        let words = ["rates", "rise", "bank", "the", "of", "inflation", "budget", "cut", "court", "rules"];
        let mut text =
            |len: u64| (0..len).map(|_| words[next(words.len() as u64) as usize]).collect::<Vec<_>>().join(" ");
        let mut docs: Vec<Map<String, Value>> = Vec::new();
        let (mut plain, mut diffed) = (Index::new(), Index::new());
        for id in 0..300u32 {
            let d = json!({"title": text(12), "tags": [text(2), text(3)]}).as_object().unwrap().clone();
            plain.insert(id, &d, &fields, 0, false, &s);
            diffed.insert(id, &d, &fields, 0, false, &s);
            docs.push(d);
        }
        let plain_docs_at_start = docs.clone();
        // Each batch of 50 edits touches 50 different documents, as a write batch does.
        let mut edits: Vec<(u32, Map<String, Value>)> = Vec::new();
        for round in 0..900u32 {
            let id = round % 300;
            let old = docs[id as usize].clone();
            // Small edits (a word appended or swapped) and whole new values.
            let mut new = old.clone();
            let t = old["title"].as_str().unwrap_or("").to_string();
            new["title"] = json!(match round % 3 {
                0 => format!("{t} {}", text(1)),
                1 => t.replacen("the", "a", 1),
                _ => text(10),
            });
            if round % 4 == 0 {
                new["tags"] = json!([text(2)]);
            }
            plain.remove(id, &old, &fields, true, &s);
            plain.insert(id, &new, &fields, 0, true, &s);
            let (rm, ins) = Index::analyze_update(&old, &new, &fields, &s);
            diffed.remove_analyzed(id, &old, &fields, true, rm);
            diffed.insert_analyzed(id, &new, &fields, 0, true, ins);
            edits.push((id, new.clone()));
            docs[id as usize] = new;
            if round % 50 == 49 {
                plain.seal();
            }
        }
        assert!(plain.canonical() == diffed.canonical());
        // The same rounds again as batches of 50 with their postings grouped by term.
        let mut batched = Index::new();
        let mut docs2: Vec<Map<String, Value>> = Vec::new();
        for (id, d) in plain_docs_at_start.iter().enumerate() {
            batched.insert(id as u32, d, &fields, 0, false, &s);
            docs2.push(d.clone());
        }
        for chunk in edits.chunks(50) {
            let mut text = TextBatch::default();
            let mut ops = Vec::new();
            for (id, new) in chunk {
                let old = docs2[*id as usize].clone();
                let (rm, mut ins) = Index::analyze_update(&old, new, &fields, &s);
                text.take(*id, &mut ins, &fields);
                ops.push((*id, old, new.clone(), rm, ins));
                docs2[*id as usize] = new.clone();
            }
            for (id, old, new, rm, ins) in ops {
                batched.remove_analyzed(id, &old, &fields, true, rm);
                batched.insert_analyzed(id, &new, &fields, 0, true, ins);
            }
            batched.apply_text(text);
        }
        assert!(batched.canonical() == diffed.canonical());
    }

    #[test]
    fn insert_and_remove() {
        let mut title = Field::new("title", types::STRING, false);
        title.index = true;
        let mut n = Field::new("n", types::INT64, true);
        n.facet = true;
        let fields = vec![title, n];
        let s = IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let doc = json!({"id": "a", "title": "Hello World", "n": 5}).as_object().unwrap().clone();
        let mut ix = Index::new();
        ix.insert(1, &doc, &fields, 0, false, &s);
        assert!(ix.text["title"].contains_term("hello"));
        assert!(ix.num["n"].get(5).contains(1));
        assert_eq!(ix.facets["n"].occurrences("5"), 1);
        assert_eq!(ix.sort["n"].get(1), Some(5));
        ix.remove(1, &doc, &fields, false, &s);
        assert!(ix.text["title"].is_empty());
        assert!(ix.num["n"].is_empty());
        assert!(ix.seq_ids.is_empty());
    }

    #[test]
    fn a_saved_index_loads_byte_for_byte() {
        let dir = std::env::temp_dir().join(format!("ts-index-snapshot-{}", std::process::id()));
        let mut title = Field::new("title", types::STRING, false);
        title.index = true;
        let mut n = Field::new("n", types::INT64, true);
        n.facet = true;
        n.sort = true;
        let mut tags = Field::new("tags", types::STRING_ARRAY, true);
        tags.facet = true;
        tags.index = true;
        let mut opt = Field::new("opt", types::STRING, false);
        opt.optional = true;
        opt.track_missing_values = true;
        let mut v = Field::new("v", types::FLOAT_ARRAY, false);
        v.num_dim = 4;
        let fields = vec![title, n, tags, opt, v];
        let s = IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let mut ix = Index::new();
        ix.set_vector_dir(Some(dir.clone()));
        ix.start_loading();
        let make = |i: u32| {
            let doc = json!({
                "id": i.to_string(),
                "title": format!("story {} about {}", i, ["rates", "pears", "plums"][i as usize % 3]),
                "n": i64::from(i % 17) - 5,
                "tags": [format!("t{}", i % 7), "all"],
                "v": [f64::from(i % 5), 1.0, f64::from(i % 3), 0.5],
            });
            let mut doc = doc.as_object().cloned().expect("object");
            if i.is_multiple_of(4) {
                doc.insert("opt".into(), json!("x"));
            }
            doc
        };
        for i in 0..300u32 {
            let doc = make(i);
            ix.insert(i, &doc, &fields, i64::from(i), false, &s);
            ix.update_missing(i, &doc, &fields);
        }
        ix.build_vectors();
        let first = {
            let mut b = Vec::new();
            ix.save(&mut b).expect("save");
            b
        };
        let loaded =
            Index::load(&mut persist::Source::stream(&mut first.as_slice()), Some(dir.clone()), None).expect("load");
        let second = {
            let mut b = Vec::new();
            loaded.save(&mut b).expect("save");
            b
        };
        assert_eq!(first, second);
        assert_eq!(loaded.text["title"].get("pears").map(|p| p.len()), Some(100));
        assert_eq!(loaded.facets["tags"].occurrences("all"), 300);
        assert_eq!(loaded.sort["n"].get(20), Some(3 - 5));
        let q = loaded.vectors["v"].prepare_query(&[1.0, 1.0, 0.0, 0.5]);
        assert_eq!(loaded.vectors["v"].search(&q, 5, 10, &|_| true), ix.vectors["v"].search(&q, 5, 10, &|_| true));
        // Mapped (D1): the posting blocks stay in the file; the index is the same, and changes copy the blocks they
        // touch to the heap, leaving the file as it was.
        let snap = dir.join("snapshot.idx");
        std::fs::write(&snap, &first).expect("write");
        let mut mapped = Index::load(&mut persist::Source::map_file(&snap).expect("map"), Some(dir.clone()), None)
            .expect("load mapped");
        assert_eq!(mapped.canonical(), ix.canonical());
        let heap = |ix: &Index| ix.text["title"].iter().map(|(_, p)| p.heap_bytes()).sum::<usize>();
        let pears = |ix: &Index| ix.text["title"].get("pears").map_or(0, |p| p.heap_bytes());
        let pears_before = pears(&mapped);
        assert!(
            heap(&mapped) * 4 < heap(&ix),
            "the blocks' bytes stay in the file: {} vs {}",
            heap(&mapped),
            heap(&ix)
        );
        let doc = json!({"id": "300", "title": "pears over plums", "n": 1, "tags": ["all"], "v": [1.0, 1.0, 0.0, 0.5]});
        let doc = doc.as_object().cloned().expect("object");
        mapped.insert(300, &doc, &fields, 300, false, &s);
        mapped.remove(5, &make(5), &fields, false, &s);
        ix.insert(300, &doc, &fields, 300, false, &s);
        ix.remove(5, &make(5), &fields, false, &s);
        assert_eq!(mapped.canonical(), ix.canonical());
        assert!(pears(&mapped) > pears_before, "the new entry is in the open segment, in the heap");
        assert_eq!(std::fs::read(&snap).expect("read"), first, "the mapped file is unchanged");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
