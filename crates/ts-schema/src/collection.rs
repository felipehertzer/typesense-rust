//! A collection's schema and settings: creation from a request (v31 `CollectionManager::create_collection`,
//! src/collection_manager.cpp:3728 and :886), the meta record kept in the store (`$CM_<name>`), loading it back
//! (`init_collection`, :127) and the summary returned by the API (`Collection::get_summary_json`,
//! src/collection.cpp:875).

use crate::error::{ApiError, ApiResult};
use crate::field::{Field, REFERENCE_HELPER_FIELD_SUFFIX, VecDist};
use crate::parse::{self, SchemaContext};
use serde_json::{Map, Value, json};

pub const DEFAULT_NUM_MEMORY_SHARDS: u64 = 4;

#[derive(Debug, Clone)]
pub struct CollectionSchema {
    pub name: String,
    pub id: u32,
    pub fields: Vec<Field>,
    pub default_sorting_field: String,
    pub created_at: u64,
    pub num_memory_shards: u64,
    pub fallback_field_type: String,
    pub symbols_to_index: Vec<String>,
    pub token_separators: Vec<String>,
    pub enable_nested_fields: bool,
    pub synonym_sets: Vec<String>,
    pub curation_sets: Vec<String>,
    /// An object, or `Value::Null` when there is none.
    pub metadata: Value,
    pub voice_query_model: Option<String>,
}

/// First half of creation: everything v31 checks before looking at whether the name is taken.
pub struct ValidatedRequest {
    pub schema: CollectionSchema,
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array().map_or_default(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
}

/// v31 `CollectionManager::create_collection(nlohmann::json& req_json)`.
pub fn validate_create_request(
    req: &mut Value,
    ctx: &dyn SchemaContext,
    created_at: u64,
) -> ApiResult<ValidatedRequest> {
    const NUM_MEMORY_SHARDS: &str = "num_memory_shards";
    const SYMBOLS_TO_INDEX: &str = "symbols_to_index";
    const TOKEN_SEPARATORS: &str = "token_separators";
    const ENABLE_NESTED_FIELDS: &str = "enable_nested_fields";
    const DEFAULT_SORTING_FIELD: &str = "default_sorting_field";
    const SYNONYM_SETS: &str = "synonym_sets";
    const CURATION_SETS: &str = "curation_sets";

    let Value::Object(r) = req else {
        return Err(ApiError::bad_request("Parameter `name` is required."));
    };
    let Some(name) = r.get("name") else {
        return Err(ApiError::bad_request("Parameter `name` is required."));
    };
    let name = match name {
        Value::String(s) if !s.is_empty() => s.clone(),
        _ => return Err(ApiError::bad_request("Parameter `name` must be a non-empty string.")),
    };
    r.entry(NUM_MEMORY_SHARDS).or_insert(json!(DEFAULT_NUM_MEMORY_SHARDS));
    r.entry(SYMBOLS_TO_INDEX).or_insert(json!([]));
    r.entry(TOKEN_SEPARATORS).or_insert(json!([]));
    r.entry(SYNONYM_SETS).or_insert(json!([]));
    r.entry(CURATION_SETS).or_insert(json!([]));
    r.entry(ENABLE_NESTED_FIELDS).or_insert(json!(false));
    if !r.contains_key("fields") {
        return Err(ApiError::bad_request("Parameter `fields` is required."));
    }
    r.entry(DEFAULT_SORTING_FIELD).or_insert(json!(""));
    if !r[DEFAULT_SORTING_FIELD].is_string() {
        return Err(ApiError::bad_request(
            "`default_sorting_field` should be a string. It should be the name of an int32/float field.",
        ));
    }
    if !r[NUM_MEMORY_SHARDS].is_u64() {
        return Err(ApiError::bad_request("`num_memory_shards` should be a positive integer."));
    }
    if !r[SYMBOLS_TO_INDEX].is_array() {
        return Err(ApiError::bad_request("`symbols_to_index` should be an array of character symbols."));
    }
    if !r[TOKEN_SEPARATORS].is_array() {
        return Err(ApiError::bad_request("`token_separators` should be an array of character symbols."));
    }
    if !r[ENABLE_NESTED_FIELDS].is_boolean() {
        return Err(ApiError::bad_request("`enable_nested_fields` should be a boolean."));
    }
    if !r[SYNONYM_SETS].is_array() {
        return Err(ApiError::bad_request("`synonym_sets` should be an array of synonym sets."));
    }
    if !r[CURATION_SETS].is_array() {
        return Err(ApiError::bad_request("`curation_sets` should be an array of curation sets."));
    }
    for s in r[SYNONYM_SETS].as_array().expect("checked") {
        match s {
            Value::String(n) if !n.is_empty() => {
                if !ctx.synonym_set_exists(n) {
                    return Err(ApiError::not_found(format!("Synonym set `{n}` not found.")));
                }
            }
            _ => return Err(ApiError::bad_request("`synonym_sets` should be an array of non-empty strings.")),
        }
    }
    for s in r[CURATION_SETS].as_array().expect("checked") {
        match s {
            Value::String(n) if !n.is_empty() => {
                if !ctx.curation_set_exists(n) {
                    return Err(ApiError::not_found(format!("Curation set `{n}` not found.")));
                }
            }
            _ => return Err(ApiError::bad_request("`curation_sets` should be an array of non-empty strings.")),
        }
    }
    for (key, msg) in [
        (SYMBOLS_TO_INDEX, "`symbols_to_index` should be an array of character symbols."),
        (TOKEN_SEPARATORS, "`token_separators` should be an array of character symbols."),
    ] {
        for v in r[key].as_array().expect("checked") {
            match v {
                Value::String(s) if s.len() == 1 => {}
                _ => return Err(ApiError::bad_request(msg)),
            }
        }
    }
    let num_memory_shards = r[NUM_MEMORY_SHARDS].as_u64().expect("checked");
    if num_memory_shards == 0 {
        return Err(ApiError::bad_request("`num_memory_shards` should be a positive integer."));
    }
    match &r["fields"] {
        Value::Array(a) if !a.is_empty() => {}
        _ => {
            return Err(ApiError::bad_request(
                "The `fields` value should be an array of objects containing `name`, `type` and optionally, `facet` properties.",
            ));
        }
    }
    match r.get("metadata") {
        Some(Value::Object(_)) => {}
        Some(_) => return Err(ApiError::bad_request("The `metadata` value should be an object.")),
        None => {
            r.insert("metadata".into(), Value::Null);
        }
    }
    let default_sorting_field = r[DEFAULT_SORTING_FIELD].as_str().expect("checked").to_string();
    if default_sorting_field == "id" {
        return Err(ApiError::bad_request("Invalid `default_sorting_field` value: cannot be `id`."));
    }
    let enable_nested_fields = r[ENABLE_NESTED_FIELDS].as_bool().expect("checked");
    let mut fallback_field_type = String::new();
    let mut fields = Vec::new();
    {
        let fields_json = r.get_mut("fields").and_then(Value::as_array_mut).expect("checked");
        parse::json_fields_to_fields(
            enable_nested_fields,
            fields_json,
            &mut fallback_field_type,
            &mut fields,
            &name,
            ctx,
        )?;
    }
    let mut voice_query_model = None;
    if let Some(vq) = r.get("voice_query_model") {
        if !vq.is_object() {
            return Err(ApiError::bad_request("Parameter `voice_query_model` must be an object."));
        }
        let Some(model_name) = vq.get("model_name") else {
            return Err(ApiError::bad_request("Parameter `voice_query_model.model_name` is required."));
        };
        match model_name {
            Value::String(m) if !m.is_empty() => {
                ctx.init_voice_query_model(m)?;
                voice_query_model = Some(m.clone());
            }
            _ => {
                return Err(ApiError::bad_request(
                    "Parameter `voice_query_model.model_name` must be a non-empty string.",
                ));
            }
        }
    }
    let metadata = match &r["metadata"] {
        Value::Object(m) if !m.is_empty() => Value::Object(m.clone()),
        _ => Value::Null,
    };
    Ok(ValidatedRequest {
        schema: CollectionSchema {
            name,
            id: 0,
            fields,
            default_sorting_field,
            created_at,
            num_memory_shards,
            fallback_field_type,
            symbols_to_index: str_list(&r[SYMBOLS_TO_INDEX]),
            token_separators: str_list(&r[TOKEN_SEPARATORS]),
            enable_nested_fields,
            synonym_sets: str_list(&r[SYNONYM_SETS]),
            curation_sets: str_list(&r[CURATION_SETS]),
            metadata,
            voice_query_model,
        },
    })
}

impl CollectionSchema {
    /// Second half of creation, after the name was found free (src/collection_manager.cpp:904–918).
    /// Returns the fields in their meta form.
    pub fn finish_create(&self) -> ApiResult<Vec<Value>> {
        if !self.fallback_field_type.is_empty()
            && !Field::new("temp", &self.fallback_field_type, false).has_valid_type()
        {
            return Err(ApiError::bad_request("Field `.*` has an invalid type."));
        }
        parse::fields_to_json_fields(&self.fields, &self.default_sorting_field)
    }

    /// The `$CM_<name>` record (src/collection_manager.cpp:923).
    pub fn meta_json(&self, fields_json: Vec<Value>) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), json!(self.name));
        m.insert("id".into(), json!(self.id));
        m.insert("fields".into(), Value::Array(fields_json));
        m.insert("default_sorting_field".into(), json!(self.default_sorting_field));
        m.insert("created_at".into(), json!(self.created_at));
        m.insert("num_memory_shards".into(), json!(self.num_memory_shards));
        m.insert("fallback_field_type".into(), json!(self.fallback_field_type));
        m.insert("symbols_to_index".into(), json!(self.symbols_to_index));
        m.insert("token_separators".into(), json!(self.token_separators));
        m.insert("enable_nested_fields".into(), json!(self.enable_nested_fields));
        m.insert("synonym_sets".into(), json!(self.synonym_sets));
        m.insert("curation_sets".into(), json!(self.curation_sets));
        if let Some(vq) = &self.voice_query_model {
            m.insert("voice_query_model".into(), json!({"model_name": vq}));
        }
        if self.metadata.as_object().is_some_and(|o| !o.is_empty()) {
            m.insert("metadata".into(), self.metadata.clone());
        }
        Value::Object(m)
    }

    /// Fields as stored in meta, current state (used when the schema changes or is written again).
    pub fn fields_meta_json(&self) -> Vec<Value> {
        self.fields.iter().filter(|f| f.name != "id").map(parse::field_to_json_field).collect()
    }

    /// v31 `CollectionManager::init_collection`: a schema from its stored meta record.
    pub fn from_meta(meta: &Value, ctx: &dyn SchemaContext) -> ApiResult<CollectionSchema> {
        let name = meta
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::new(500, "collection meta without name"))?;
        let mut fields = Vec::new();
        for fo in meta.get("fields").and_then(Value::as_array).into_iter().flatten() {
            let mut j = fo.as_object().cloned().unwrap_or_default();
            j.entry("optional").or_insert(json!(false));
            j.entry("index").or_insert(json!(true));
            j.entry("locale").or_insert(json!(""));
            j.entry("infix").or_insert(json!(-1));
            j.entry("nested").or_insert(json!(false));
            j.entry("nested_array").or_insert(json!(0));
            j.entry("num_dim").or_insert(json!(0));
            j.entry("reference").or_insert(json!(""));
            j.entry("async_reference").or_insert(json!(false));
            j.entry("embed").or_insert(json!({}));
            j.entry("model_config").or_insert(json!({}));
            j.entry("hnsw_params").or_insert(json!({"ef_construction": 200, "M": 16}));
            j.entry("stem").or_insert(json!(false));
            j.entry("stem_dictionary").or_insert(json!(""));
            j.entry("range_index").or_insert(json!(false));
            j.entry("store").or_insert(json!(true));
            j.entry("truncate_len").or_insert(json!(100));
            j.entry("token_separators").or_insert(json!([]));
            j.entry("symbols_to_index").or_insert(json!([]));
            j.entry("cascade_delete").or_insert(json!(true));
            j.entry("track_missing_values").or_insert(json!(false));
            let vec_dist = match j.get("vec_dist").and_then(Value::as_str).map(str::to_lowercase).as_deref() {
                Some("ip") => VecDist::Ip,
                _ => VecDist::Cosine,
            };
            let has_embed = j.get("embed").is_some_and(|e| e.as_object().is_some_and(|o| !o.is_empty()));
            if has_embed {
                let num_dim = j["num_dim"].as_u64().unwrap_or(0) as usize;
                let model_config = j["embed"].get("model_config").cloned().unwrap_or(Value::Null);
                let custom_dims = num_dim > 0 && !j.get("num_dim_from_model").is_some_and(|v| v == true);
                match ctx.load_embed_model(&model_config, num_dim, custom_dims) {
                    Ok(dim) => {
                        if num_dim == 0 {
                            j.insert("num_dim".into(), json!(dim));
                        }
                    }
                    // v31 logs the error and skips the field (`continue`).
                    Err(_) => continue,
                }
            }
            let explicit_sort = j.get("sort").cloned();
            j.remove("sort");
            let mut f = parse::field_from_json(&Value::Object(j.clone()));
            f.vec_dist = vec_dist;
            f.sort = match explicit_sort {
                Some(Value::Bool(s)) => s,
                Some(_) | None => f.is_num_sort_field(),
            };
            fields.push(f);
        }
        let strs = |k: &str| meta.get(k).map_or_default(str_list);
        Ok(CollectionSchema {
            name: name.to_string(),
            id: meta.get("id").and_then(Value::as_u64).unwrap_or(0) as u32,
            fields,
            default_sorting_field: meta.get("default_sorting_field").and_then(Value::as_str).unwrap_or("").to_string(),
            created_at: meta.get("created_at").and_then(Value::as_u64).unwrap_or(0),
            num_memory_shards: meta
                .get("num_memory_shards")
                .and_then(Value::as_u64)
                .unwrap_or(DEFAULT_NUM_MEMORY_SHARDS),
            fallback_field_type: meta.get("fallback_field_type").and_then(Value::as_str).unwrap_or("").to_string(),
            symbols_to_index: strs("symbols_to_index"),
            token_separators: strs("token_separators"),
            enable_nested_fields: meta.get("enable_nested_fields").and_then(Value::as_bool).unwrap_or(false),
            synonym_sets: strs("synonym_sets"),
            curation_sets: strs("curation_sets"),
            metadata: meta.get("metadata").cloned().unwrap_or(Value::Null),
            voice_query_model: meta
                .get("voice_query_model")
                .and_then(|v| v.get("model_name"))
                .and_then(Value::as_str)
                .map(str::to_string),
        })
    }

    /// v31 `Collection::get_summary_json`.
    pub fn summary_json(&self, num_documents: u64) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), json!(self.name));
        m.insert("num_documents".into(), json!(num_documents));
        m.insert("created_at".into(), json!(self.created_at));
        m.insert("enable_nested_fields".into(), json!(self.enable_nested_fields));
        m.insert(
            "token_separators".into(),
            json!(self.token_separators.iter().map(|s| first_byte(s)).collect::<Vec<_>>()),
        );
        m.insert(
            "symbols_to_index".into(),
            json!(self.symbols_to_index.iter().map(|s| first_byte(s)).collect::<Vec<_>>()),
        );
        m.insert("synonym_sets".into(), json!(self.synonym_sets));
        m.insert("curation_sets".into(), json!(self.curation_sets));
        let mut fields = Vec::new();
        for f in &self.fields {
            if f.name.ends_with(REFERENCE_HELPER_FIELD_SUFFIX) {
                continue;
            }
            let mut fj = Map::new();
            fj.insert("name".into(), json!(f.name));
            fj.insert("type".into(), json!(f.type_));
            fj.insert("facet".into(), json!(f.facet));
            fj.insert("optional".into(), json!(f.optional));
            fj.insert("index".into(), json!(f.index));
            fj.insert("sort".into(), json!(f.sort));
            fj.insert("infix".into(), json!(f.infix));
            fj.insert("locale".into(), json!(f.locale));
            fj.insert("stem".into(), json!(f.stem));
            fj.insert("store".into(), json!(f.store));
            fj.insert("truncate_len".into(), json!(f.truncate_len));
            fj.insert("stem_dictionary".into(), json!(f.stem_dictionary));
            fj.insert("track_missing_values".into(), json!(f.track_missing_values));
            if f.range_index {
                fj.insert("range_index".into(), json!(true));
            }
            if f.case_sensitive {
                fj.insert("case_sensitive".into(), json!(true));
            }
            if f.ingress {
                fj.insert("ingress".into(), json!(true));
            }
            if f.num_dim > 0 {
                fj.insert("hnsw_params".into(), f.hnsw_params.clone());
            }
            if f.embed.get("from").is_some() {
                let mut embed = f.embed.clone();
                if let Some(mc) = embed.get_mut("model_config") {
                    for k in ["api_key", "access_token", "refresh_token", "client_id", "client_secret", "project_id"] {
                        hide_credential(mc, k);
                    }
                    if let Some(sa) = mc.get_mut("service_account").filter(|v| v.is_object()) {
                        hide_credential(sa, "private_key");
                        hide_credential(sa, "client_email");
                    }
                }
                fj.insert("embed".into(), embed);
            }
            crate::parse::insert_vector_reference_symbols(&mut fj, f);
            fields.push(Value::Object(fj));
        }
        // nlohmann: an array that never got an element is `null`.
        m.insert("fields".into(), if fields.is_empty() { Value::Null } else { Value::Array(fields) });
        m.insert("default_sorting_field".into(), json!(self.default_sorting_field));
        if self.metadata.as_object().is_some_and(|o| !o.is_empty()) {
            m.insert("metadata".into(), self.metadata.clone());
        }
        if let Some(vq) = &self.voice_query_model {
            m.insert("voice_query_model".into(), json!({"model_name": vq}));
        }
        Value::Object(m)
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

fn first_byte(s: &str) -> String {
    s.chars().next().map_or_default(|c| c.to_string())
}

/// v31 `Collection::hide_credential` (src/collection.cpp:9112): keeps the first 5 bytes of a secret and masks
/// every other byte with `*`; a secret of 5 bytes or fewer becomes 11 `*`.
pub fn hide_credential(obj: &mut Value, key: &str) {
    if let Some(Value::String(s)) = obj.get_mut(key) {
        let masked = if s.len() > 5 {
            let mut bytes = s.as_bytes()[..5].to_vec();
            bytes.resize(s.len(), b'*');
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            "*".repeat(11)
        };
        *s = masked;
    }
}
