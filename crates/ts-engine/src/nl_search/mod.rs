//! v31 natural-language search (src/natural_language_search_model_manager.cpp): the models (`/nl_search_models`,
//! stored as `$NLSP_<id>`), the schema prompt each collection gives the model (cached per collection and prompt
//! params for `nl_query_prompt_cache_ttl` seconds), turning a search's `q` into the params the model generates
//! (`nl_query=true`), and the `parsed_nl_query` part of the answer.
//!
//! Deviations from v31: a generated param that is a number or boolean becomes its text (v31 throws on
//! anything but a string) and one that is an array or object is left out; a model's validation call runs without
//! holding the models lock.

pub mod model;

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

use crate::htrie::HtrieMap;
use crate::manager::CollectionManager;
use crate::model_registry::{ModelRegistry, patched};
pub use model::{CapturedRequest, NlModel};

/// `MODEL_KEY_PREFIX`.
pub const MODEL_KEY_PREFIX: &str = "$NLSP";
/// `DEFAULT_SCHEMA_PROMPT_TTL_SEC`.
pub const DEFAULT_SCHEMA_PROMPT_TTL_SEC: u64 = 86_400;

/// v31 `schema_prompt_params_t`: which facet fields the prompt lists and how many values each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaPromptParams {
    pub max_facet_values: usize,
    pub schema_sample_values: usize,
    pub facet_sample_percent: usize,
    pub facet_sample_threshold: usize,
    /// Empty: every string facet field.
    pub facet_fields: Vec<String>,
}

impl Default for SchemaPromptParams {
    fn default() -> Self {
        SchemaPromptParams {
            max_facet_values: 20,
            schema_sample_values: 10,
            facet_sample_percent: 20,
            facet_sample_threshold: 1000,
            facet_fields: Vec::new(),
        }
    }
}

/// `MAX_FACET_VALUES_LIMIT`.
pub const MAX_FACET_VALUES_LIMIT: usize = 10_000;

impl SchemaPromptParams {
    /// v31 `schema_prompt_params_t::parse`.
    pub fn parse(req: &BTreeMap<String, String>) -> ApiResult<Self> {
        let mut p = SchemaPromptParams::default();
        for name in
            ["nl_max_facet_values", "nl_schema_sample_values", "nl_facet_sample_percent", "nl_facet_sample_threshold"]
        {
            let Some(v) = req.get(name).filter(|v| !v.is_empty()) else { continue };
            if !crate::cnum::is_uint32(v) {
                return Err(ApiError::new(400, format!("Parameter `{name}` must be a positive integer.")));
            }
            let n = crate::cnum::atoll(v) as usize;
            match name {
                "nl_max_facet_values" => p.max_facet_values = n,
                "nl_schema_sample_values" => p.schema_sample_values = n,
                "nl_facet_sample_percent" => p.facet_sample_percent = n,
                _ => p.facet_sample_threshold = n,
            }
        }
        if p.max_facet_values > MAX_FACET_VALUES_LIMIT {
            return Err(ApiError::new(
                400,
                format!("Parameter `nl_max_facet_values` cannot exceed {MAX_FACET_VALUES_LIMIT}."),
            ));
        }
        if p.schema_sample_values > MAX_FACET_VALUES_LIMIT {
            return Err(ApiError::new(
                400,
                format!("Parameter `nl_schema_sample_values` cannot exceed {MAX_FACET_VALUES_LIMIT}."),
            ));
        }
        if p.facet_sample_percent > 100 {
            return Err(ApiError::new(400, "Parameter `nl_facet_sample_percent` must be between 0 and 100."));
        }
        if let Some(f) = req.get("nl_facet_fields") {
            p.facet_fields = f.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
        }
        Ok(p)
    }

    /// v31 `cache_key`: the collection, a unit separator, then the params.
    pub fn cache_key(&self, collection: &str) -> String {
        format!(
            "{collection}\x1f{}_{}_{}_{}_{}",
            self.max_facet_values,
            self.schema_sample_values,
            self.facet_sample_percent,
            self.facet_sample_threshold,
            self.facet_fields.join(",")
        )
    }
}

/// A cached schema prompt (v31 `SchemaPromptEntry`).
#[derive(Debug, Clone)]
struct PromptEntry {
    prompt: String,
    collection: String,
    created_at: SystemTime,
}

/// v31's `LRU::Cache<std::string, SchemaPromptEntry>`: a lookup or an insert makes the entry the newest; past the
/// capacity the oldest goes.
#[derive(Debug)]
struct PromptCache {
    capacity: usize,
    entries: Vec<(String, PromptEntry)>,
}

impl PromptCache {
    fn find(&mut self, key: &str) -> Option<PromptEntry> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let e = self.entries.remove(i);
        let entry = e.1.clone();
        self.entries.push(e);
        Some(entry)
    }

    fn insert(&mut self, key: String, entry: PromptEntry) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push((key, entry));
        self.trim();
    }

    fn trim(&mut self) {
        while self.entries.len() > self.capacity {
            self.entries.remove(0);
        }
    }
}

/// v31 `NaturalLanguageSearchModelManager` (one per collection manager).
pub struct NlSearch {
    pub model: NlModel,
    models: ModelRegistry,
    prompts: Mutex<PromptCache>,
    mock_time: Mutex<Option<SystemTime>>,
}

impl Default for NlSearch {
    fn default() -> Self {
        NlSearch {
            model: NlModel::new(),
            models: ModelRegistry::new(MODEL_KEY_PREFIX),
            prompts: Mutex::new(PromptCache { capacity: 1000, entries: Vec::new() }),
            mock_time: Mutex::new(None),
        }
    }
}

/// The params `process_nl_query_and_augment_params` takes from a preset (`NL_PRESET_PARAMS`).
const NL_PRESET_PARAMS: [&str; 9] = [
    "collection",
    "nl_query",
    "q",
    "nl_model_id",
    "nl_max_facet_values",
    "nl_schema_sample_values",
    "nl_facet_sample_percent",
    "nl_facet_sample_threshold",
    "nl_facet_fields",
];

fn fail(req: &mut BTreeMap<String, String>, message: &str) {
    req.insert("error".into(), message.to_string());
    req.insert("_nl_processing_failed".into(), "true".into());
    req.insert("_fallback_q_used".into(), "true".into());
}

impl NlSearch {
    pub fn new() -> Self {
        Self::default()
    }

    /// v31 `get_model`.
    pub fn get_model(&self, id: &str) -> ApiResult<Value> {
        self.models.get(id)
    }

    /// v31 `add_model`: 409 when the id is taken; the id set (a UUID when empty); validated (with a call to the
    /// model unless skipped); stored when asked.
    pub fn add_model(&self, model: &mut Value, id: &str, write_to_disk: bool, skip_api_call: bool) -> ApiResult<()> {
        if self.models.contains(id) {
            return Err(ApiError::new(409, "Model already exists"));
        }
        let id = if id.is_empty() { crate::conversation::uuid4() } else { id.to_string() };
        if let Value::Object(o) = model {
            o.insert("id".into(), json!(id));
        }
        self.model.validate_model(model, skip_api_call)?;
        self.models.add(id, model, write_to_disk)
    }

    /// v31 `delete_model`.
    pub fn delete_model(&self, id: &str) -> ApiResult<Value> {
        self.models.delete(id)
    }

    /// v31 `get_all_models`: in the models map's (libstdc++) order.
    pub fn get_all_models(&self) -> Value {
        self.models.all()
    }

    /// v31 `update_model`: the given properties over the stored ones, validated again (with a call to the model);
    /// a new `id` moves the model (409 when taken).
    pub fn update_model(&self, id: &str, patch: &Value) -> ApiResult<Value> {
        let merged = patched(self.get_model(id)?, patch);
        self.model.validate_model(&merged, false)?;
        self.models.update(id, merged)
    }

    /// v31 `init`: the stored models, each added without a call to the model (one that fails validation is
    /// skipped with a log line). Returns how many loaded.
    pub fn init(&self, store: Arc<Store>) -> usize {
        let mut loaded = 0;
        let stored = self.models.open(store);
        if !stored.is_empty() {
            eprintln!("Found {} natural language search model(s).", stored.len());
        }
        for v in stored {
            let Ok(mut m) = serde_json::from_slice::<Value>(&v) else { continue };
            let id = m.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
            match self.add_model(&mut m, &id, false, true) {
                Ok(()) => loaded += 1,
                Err(e) => eprintln!("Error while loading natural language search model: {id}, error: {}", e.message),
            }
        }
        loaded
    }

    /// v31 `dispose`: the models and the cached prompts.
    pub fn dispose(&self) {
        self.models.clear();
        self.prompts.lock().expect("nl prompts").entries.clear();
    }

    /// v31 `now()`: the mocked time when set.
    pub fn now(&self) -> SystemTime {
        self.mock_time.lock().expect("nl time").unwrap_or_else(SystemTime::now)
    }

    pub fn set_mock_time(&self, t: SystemTime) {
        *self.mock_time.lock().expect("nl time") = Some(t);
    }

    pub fn advance_mock_time(&self, seconds: u64) {
        let mut t = self.mock_time.lock().expect("nl time");
        let base = t.unwrap_or_else(SystemTime::now);
        *t = Some(base + Duration::from_secs(seconds));
    }

    /// v31 `clear_schema_prompt`: every prompt cached for the collection.
    pub fn clear_schema_prompt(&self, collection: &str) {
        self.prompts.lock().expect("nl prompts").entries.retain(|(_, e)| e.collection != collection);
    }

    pub fn has_cached_schema_prompt(&self, collection: &str) -> bool {
        self.prompts.lock().expect("nl prompts").entries.iter().any(|(_, e)| e.collection == collection)
    }

    /// v31 `get_schema_prompt`: the cached prompt while younger than `ttl_seconds` (0: never cached).
    pub fn get_schema_prompt(
        &self,
        mgr: &CollectionManager,
        collection: &str,
        ttl_seconds: u64,
        params: &SchemaPromptParams,
    ) -> ApiResult<String> {
        if ttl_seconds > 0 {
            let cached = self.prompts.lock().expect("nl prompts").find(&params.cache_key(collection));
            if let Some(e) = cached {
                let age = self.now().duration_since(e.created_at).map_or(0, |d| d.as_secs());
                if age <= ttl_seconds {
                    return Ok(e.prompt);
                }
            }
        }
        self.generate_schema_prompt(mgr, collection, params)
    }

    /// v31 `generate_schema_prompt`: the fields in `search_schema` order with their type, index and facet flags,
    /// a string facet field's top values (one wildcard faceting search), then the fixed instructions.
    fn generate_schema_prompt(
        &self,
        mgr: &CollectionManager,
        collection: &str,
        params: &SchemaPromptParams,
    ) -> ApiResult<String> {
        let Some(c) = mgr.get(collection) else { return Err(ApiError::new(404, "Collection not found")) };
        let state = c.state();
        let mut schema: HtrieMap<&ts_schema::Field> = HtrieMap::new();
        for f in &state.search_fields {
            schema.emplace(&f.name, f);
        }
        let fields = schema.iter();
        let is_string = |t: &str| t == "string" || t == "string[]";
        let requested: HashSet<&str> = params.facet_fields.iter().map(String::as_str).collect();
        let string_facet_fields: Vec<String> = fields
            .iter()
            .filter(|(name, f)| {
                f.facet && is_string(&f.type_) && (requested.is_empty() || requested.contains(name.as_str()))
            })
            .map(|(name, _)| name.clone())
            .collect();
        for r in &params.facet_fields {
            if !string_facet_fields.contains(r) {
                return Err(ApiError::new(
                    400,
                    format!(
                        "Field `{r}` in `nl_facet_fields` is not a faceted string field in collection `{collection}`."
                    ),
                ));
            }
        }
        let mut facet_values: BTreeMap<String, Vec<String>> = BTreeMap::new();
        if !string_facet_fields.is_empty() {
            let search = BTreeMap::from([
                ("collection".to_string(), collection.to_string()),
                ("q".to_string(), "*".to_string()),
                ("facet_by".to_string(), string_facet_fields.join(",")),
                ("per_page".to_string(), "0".to_string()),
                ("max_facet_values".to_string(), params.max_facet_values.to_string()),
                ("facet_sample_percent".to_string(), params.facet_sample_percent.to_string()),
                ("facet_sample_threshold".to_string(), params.facet_sample_threshold.to_string()),
            ]);
            match crate::search::do_search_args(&c, &search, mgr) {
                Ok((res, _)) => {
                    for fc in res.get("facet_counts").and_then(Value::as_array).into_iter().flatten() {
                        let (Some(name), Some(counts)) =
                            (fc.get("field_name").and_then(Value::as_str), fc.get("counts").and_then(Value::as_array))
                        else {
                            continue;
                        };
                        let values = facet_values.entry(name.to_string()).or_default();
                        values.extend(
                            counts.iter().filter_map(|c| c.get("value").and_then(Value::as_str)).map(str::to_string),
                        );
                    }
                }
                Err(e) => {
                    eprintln!("Error collecting facet values for the schema prompt of `{collection}`: {}", e.message);
                }
            }
        }
        let mut p = String::new();
        p.push_str("You are given the database schema structure below. ");
        p.push_str("Your task is to extract relevant SQL-like query parameters from the user's search query.\n\n");
        p.push_str("Database Schema:\n");
        p.push_str("Table fields are listed in the format: [Field Name] [Data Type] [Is Indexed] [Is Faceted] [Enum Values]\n\n");
        p.push_str("| Field Name | Data Type | Is Indexed | Is Faceted | Enum Values |\n");
        p.push_str("|------------|-----------|------------|------------|-------------|\n");
        for (name, f) in &fields {
            let enum_values = if f.facet && is_string(&f.type_) {
                match facet_values.get(name).filter(|v| !v.is_empty()) {
                    Some(values) => {
                        let shown = values.len().min(params.schema_sample_values);
                        let mut s = format!("[{}", values[..shown].join(", "));
                        if values.len() > shown {
                            s.push_str(if shown > 0 { ", ..." } else { "..." });
                        }
                        s.push(']');
                        s
                    }
                    None => "[Faceted field with unique values]".to_string(),
                }
            } else {
                "N/A".to_string()
            };
            let yes = |b: bool| if b { "Yes" } else { "No" };
            let _ = writeln!(p, "| {name} | {} | {} | {} | {enum_values} |", f.type_, yes(f.index), yes(f.facet));
        }
        p.push_str("\nInstructions:\n");
        p.push_str("1. Find all search terms that match fields in the schema.\n");
        p.push_str(
            "2. Find filter values for faceted fields. Map user intent to the appropriate value when possible.\n",
        );
        p.push_str("3. Ensure that filter terms are properly associated with their fields.\n");
        p.push_str("4. For faceted fields, use the example values to interpret user intent even if the exact value isn't specified.\n");
        p.push_str("5. Infer query parameters from context, even if not explicitly mentioned.\n");
        p.push_str("\nTypesense Query Syntax:\n");
        p.push_str("\nFiltering:\n");
        p.push_str("- Matching values: {fieldName}:{value} or {fieldName}:[value1,value2] for OR conditions\n");
        p.push_str("- Numeric filters: {fieldName}:[min..max] for ranges, or {fieldName}:>, {fieldName}:<, {fieldName}:>=, {fieldName}:<=, {fieldName}:=\n");
        p.push_str("- Multiple conditions: {condition1} && {condition2}\n");
        p.push_str("- OR conditions across fields: {fieldName1}:{value1} || {fieldName2}:{value2}\n");
        p.push_str("- Negation: {fieldName}:!= or {fieldName}:!=[value1,value2]\n");
        p.push_str("- For values with parentheses, surround with backticks: {fieldName}:`value (with parentheses)`\n");
        p.push_str("\nSorting:\n");
        p.push_str("- Format: {fieldName}:asc or {fieldName}:desc, maximum 3 fields\n");
        p.push_str("- Multiple sort fields: {fieldName1}:asc,{fieldName2}:desc\n");
        p.push_str("\nThe output should be in JSON format like this:\n");
        p.push_str("{\n");
        p.push_str("  \"q\": \"Include query only if both filter_by and sort_by are inadequate, remove any other text converted into filter_by or sort_by from the query\",\n");
        p.push_str("  \"filter_by\": \"typesense filter syntax explained above\",\n");
        p.push_str("  \"sort_by\": \"typesense sort syntax explained above\"\n");
        p.push_str("}\n");
        let entry = PromptEntry { prompt: p.clone(), collection: collection.to_string(), created_at: self.now() };
        self.prompts.lock().expect("nl prompts").insert(params.cache_key(collection), entry);
        Ok(p)
    }

    /// v31 `process_natural_language_query`: the model (`nl_model_id`, or the first one when empty), the schema
    /// prompt, then the model's params.
    pub fn process_natural_language_query(
        &self,
        mgr: &CollectionManager,
        nl_query: &str,
        collection: &str,
        nl_model_id: &str,
        ttl_seconds: u64,
        params: &SchemaPromptParams,
    ) -> ApiResult<Value> {
        let cfg = if nl_model_id.is_empty() {
            match self.get_all_models().as_array().and_then(|a| a.first()).cloned() {
                Some(m) => m,
                None => {
                    return Err(ApiError::new(
                        404,
                        "No natural language search models found. Please configure at least one model.",
                    ));
                }
            }
        } else {
            self.get_model(nl_model_id).map_err(|e| {
                ApiError::new(e.code, format!("Error getting natural language search model: {}", e.message))
            })?
        };
        let prompt = self
            .get_schema_prompt(mgr, collection, ttl_seconds, params)
            .map_err(|e| ApiError::new(e.code, format!("Error generating schema prompt: {}", e.message)))?;
        self.model
            .generate_search_params(nl_query, &prompt, &cfg)
            .map_err(|e| ApiError::new(e.code, format!("Error generating search parameters: {}", e.message)))
    }

    /// v31 `process_nl_query_and_augment_params`: with `nl_query=true` and a `q`, the model's params replace or
    /// join the request's (`filter_by` ANDed after the request's own); the NL fields of a preset fill unset ones
    /// first. A failure is recorded in the params (the search then runs on the typed `q`). Returns the time it took.
    pub fn process_nl_query_and_augment_params(
        &self,
        mgr: &CollectionManager,
        req: &mut BTreeMap<String, String>,
        ttl_seconds: u64,
    ) -> ApiResult<u64> {
        let start = std::time::Instant::now();
        if let Some(preset_name) = req.get("preset").cloned() {
            let preset = mgr.presets().get(&preset_name).cloned();
            if let Some(Value::Object(p)) = preset
                && !p.contains_key("searches")
            {
                let mut keys: Vec<&String> = p.keys().collect();
                keys.sort();
                for k in keys {
                    if !req.contains_key(k.as_str())
                        && NL_PRESET_PARAMS.contains(&k.as_str())
                        && !ts_query::params::add_item_to_params(req, k, &p[k.as_str()], false)
                    {
                        let message = format!("Invalid value for `{k}` in preset `{preset_name}`.");
                        fail(req, &message);
                        return Err(ApiError::new(400, message));
                    }
                }
            }
        }
        let nl_query = match (req.get("nl_query").map(String::as_str), req.get("q")) {
            (Some("true"), Some(q)) if !q.is_empty() => q.clone(),
            _ => return Err(ApiError::new(400, "No nl_query found in either URL parameters or JSON body")),
        };
        req.insert("_original_nl_query".into(), nl_query.clone());
        let Some(collection) = req.get("collection").cloned() else {
            return Err(ApiError::new(400, "Parameter `collection` is required."));
        };
        let prompt_params = match SchemaPromptParams::parse(req) {
            Ok(p) => p,
            Err(e) => {
                fail(req, &e.message);
                return Err(e);
            }
        };
        let model_id = req.get("nl_model_id").cloned().unwrap_or_else(|| "default".to_string());
        let generated = match self.process_natural_language_query(
            mgr,
            &nl_query,
            &collection,
            &model_id,
            ttl_seconds,
            &prompt_params,
        ) {
            Ok(g) => g,
            Err(e) => {
                fail(req, &e.message);
                return Err(ApiError::new(400, e.message));
            }
        };
        let mut generated_names: Vec<String> = Vec::new();
        let mut keys: Vec<&String> = generated.as_object().map_or_default(|o| o.keys().collect());
        keys.sort();
        for k in keys {
            if k == "llm_response" {
                continue;
            }
            let Some(value) = ts_query::params::param_value_string(&generated[k.as_str()]) else { continue };
            match k.as_str() {
                "filter_by" => {
                    req.insert("_original_llm_filter_by".into(), value.clone());
                    req.insert("llm_generated_filter_by".into(), value.clone());
                    let merged = match req.get("filter_by").filter(|f| !f.is_empty()) {
                        None => value,
                        Some(existing) => match (existing.trim(), value.trim()) {
                            ("", "") => String::new(),
                            (e, "") => e.to_string(),
                            ("", g) => g.to_string(),
                            (e, g) => format!("{e} && {g}"),
                        },
                    };
                    req.insert("filter_by".into(), merged);
                }
                _ => {
                    req.insert(k.clone(), value);
                }
            }
            generated_names.push(k.clone());
        }
        req.insert("processed_by_nl_model".into(), "true".into());
        if let Some(r) = generated.get("llm_response") {
            req.insert("llm_response_str".into(), ts_json::to_string(r));
            req.insert("_llm_generated_params".into(), ts_json::to_string(&json!(generated_names)));
        }
        Ok(start.elapsed().as_millis() as u64)
    }

    /// v31 `build_augmented_params`: the request's `filter_by`, `q` and `sort_by` as the search ran them.
    fn augmented_params(req: &BTreeMap<String, String>) -> Value {
        let mut o = Map::new();
        for k in ["filter_by", "q", "sort_by"] {
            if let Some(v) = req.get(k) {
                o.insert(k.into(), json!(v));
            }
        }
        Value::Object(o)
    }

    /// v31 `build_generated_params`: what the model generated (`filter_by` as it came, before joining).
    fn generated_params(req: &BTreeMap<String, String>) -> Value {
        let mut keys: Vec<String> = req
            .get("_llm_generated_params")
            .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
            .unwrap_or_default();
        if keys.is_empty() {
            keys = vec!["q".into(), "filter_by".into(), "sort_by".into()];
        }
        let mut o = Map::new();
        for k in &keys {
            let src = if k == "filter_by" {
                if req.contains_key("_original_llm_filter_by") {
                    "_original_llm_filter_by"
                } else {
                    "llm_generated_filter_by"
                }
            } else {
                k.as_str()
            };
            if let Some(v) = req.get(src) {
                o.insert(k.clone(), json!(v));
            }
        }
        sort_object(Value::Object(o))
    }

    /// v31 `add_nl_query_data_to_results`: `request_params.q` back to the typed query and the NL time added to
    /// `search_time_ms` (not on an error), and `parsed_nl_query` (generated and augmented params, the error, the
    /// model's answer with `nl_query_debug`) unless `exclude_fields` names it.
    pub fn add_nl_query_data_to_results(results: &mut Value, req: &BTreeMap<String, String>, nl_ms: u64, error: bool) {
        let has_nl_data = [
            "processed_by_nl_model",
            "_llm_response",
            "llm_response_str",
            "_original_nl_query",
            "_fallback_q_used",
            "_nl_processing_failed",
        ]
        .iter()
        .any(|k| req.contains_key(*k));
        if !has_nl_data {
            return;
        }
        if !results.is_object() {
            *results = json!({});
        }
        if !error && results.get("request_params").is_none() {
            results["request_params"] = json!({});
        }
        if let Some(q) = req.get("_original_nl_query").or_else(|| req.get("q"))
            && !error
        {
            results["request_params"]["q"] = json!(q);
            if let Some(t) = results.get("search_time_ms").and_then(Value::as_u64) {
                results["search_time_ms"] = json!(t + nl_ms);
            }
        }
        let mut parsed = Map::new();
        if nl_ms > 0 {
            parsed.insert("parse_time_ms".into(), json!(nl_ms));
        }
        if req.contains_key("processed_by_nl_model") {
            parsed.insert("generated_params".into(), Self::generated_params(req));
        } else {
            parsed.insert("generated_params".into(), json!({}));
            if req.contains_key("_nl_processing_failed")
                && let Some(e) = req.get("error")
            {
                parsed.insert("error".into(), json!(e));
            }
        }
        parsed.insert("augmented_params".into(), Self::augmented_params(req));
        let debug = req.get("nl_query_debug").is_some_and(|d| d == "true" || d == "1");
        if debug {
            if let Some(r) = req.get("_llm_response") {
                parsed.insert("llm_response".into(), json!(r));
            } else if let Some(s) = req.get("llm_response_str") {
                match ts_json::nl::parse(s.as_bytes()) {
                    Ok(v) => parsed.insert("llm_response".into(), v),
                    Err(_) => parsed.insert("llm_response_str".into(), json!(s)),
                };
            }
        }
        let excluded =
            req.get("exclude_fields").is_some_and(|f| f.split(',').map(str::trim).any(|f| f == "parsed_nl_query"));
        if !excluded {
            results["parsed_nl_query"] = sort_object(Value::Object(parsed));
        }
    }
}

/// nlohmann keeps an object's keys sorted.
fn sort_object(v: Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut entries: Vec<(String, Value)> = o.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().collect())
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_params_parse_and_key() {
        let req = BTreeMap::from([
            ("nl_max_facet_values".to_string(), "5".to_string()),
            ("nl_facet_fields".to_string(), " a, ,b ".to_string()),
        ]);
        let p = SchemaPromptParams::parse(&req).expect("params");
        assert_eq!(p.max_facet_values, 5);
        assert_eq!(p.facet_fields, ["a", "b"]);
        assert_eq!(p.cache_key("c"), "c\x1f5_10_20_1000_a,b");
        let bad = BTreeMap::from([("nl_facet_sample_percent".to_string(), "101".to_string())]);
        assert_eq!(
            SchemaPromptParams::parse(&bad).expect_err("too big").message,
            "Parameter `nl_facet_sample_percent` must be between 0 and 100."
        );
        let neg = BTreeMap::from([("nl_schema_sample_values".to_string(), "-1".to_string())]);
        assert_eq!(
            SchemaPromptParams::parse(&neg).expect_err("negative").message,
            "Parameter `nl_schema_sample_values` must be a positive integer."
        );
    }

    #[test]
    fn uuid_shape() {
        let u = crate::conversation::uuid4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
    }
}
