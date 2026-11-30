//! Field definitions from and to JSON, with v31's checks and messages in the same order
//! (src/field.cpp: `add_default_json_values` :10, `json_field_to_field` :107, `json_fields_to_fields` :817,
//! `validate_and_init_embed_field` :852, `field_to_json_field` :921, `fields_to_json_fields` :984).

use crate::error::{ApiError, ApiResult};
use crate::field::{Field, REFERENCE_HELPER_FIELD_SUFFIX, VecDist, types};
use serde_json::{Map, Value, json};

/// What schema parsing needs from the rest of the server.
pub trait SchemaContext {
    /// Alias (symlink) name to collection name.
    fn resolve_symlink(&self, name: &str) -> Option<String>;
    fn synonym_set_exists(&self, name: &str) -> bool;
    fn curation_set_exists(&self, name: &str) -> bool;
    /// v31 `EmbedderManager::validate_and_init_model`: loads the model and returns its number of dimensions.
    fn init_embed_model(&self, model_config: &Value, num_dim: usize) -> ApiResult<usize>;
    /// The model of a stored field, at load (v31 `init_collection`: a remote model with its dimensions is
    /// not validated again); `custom_dims` when `num_dim` was asked of the model, not chosen by it.
    fn load_embed_model(&self, model_config: &Value, num_dim: usize, _custom_dims: bool) -> ApiResult<usize> {
        self.init_embed_model(model_config, num_dim)
    }
    /// v31 `PersonalizationModelManager::validate_personalization_model`: the model's number of dimensions.
    fn validate_personalization_model(&self, model_config: &Value, num_dim: usize) -> ApiResult<usize>;
    /// v31 `VQModelManager::validate_and_init_model`.
    fn init_voice_query_model(&self, model_name: &str) -> ApiResult<()>;
}

fn is_unsigned(v: &Value) -> bool {
    matches!(v, Value::Number(n) if n.is_u64())
}

fn json_eq_num(v: &Value, n: u64) -> bool {
    match v {
        Value::Number(x) => x.as_u64() == Some(n) || x.as_i64() == Some(n as i64) || x.as_f64() == Some(n as f64),
        _ => false,
    }
}

fn json_gt_zero(v: &Value) -> bool {
    match v {
        Value::Number(x) => x.as_f64().is_some_and(|f| f > 0.0),
        _ => false,
    }
}

fn s<'a>(m: &'a Map<String, Value>, k: &str) -> &'a str {
    m.get(k).and_then(Value::as_str).unwrap_or("")
}

fn b(m: &Map<String, Value>, k: &str) -> bool {
    m.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// v31 `field::add_default_json_values`.
pub fn add_default_json_values(json: &mut Map<String, Value>) {
    if !json.contains_key("name") || !json.contains_key("type") {
        return;
    }
    if !json.contains_key("facet") {
        json.insert("facet".into(), Value::Bool(false));
    }
    if !json.contains_key("optional") {
        let name = s(json, "name");
        let type_ = s(json, "type");
        let is_dynamic = name == ".*" || Field::is_dynamic_def(name, type_);
        json.insert("optional".into(), Value::Bool(is_dynamic));
    }
    if !json.contains_key("index") {
        json.insert("index".into(), Value::Bool(true));
    }
    if !json.contains_key("locale") {
        json.insert("locale".into(), Value::String(String::new()));
    }
    if !json.contains_key("sort") {
        let t = s(json, "type");
        let numeric_like = matches!(
            t,
            types::INT32
                | types::INT64
                | types::FLOAT
                | types::BOOL
                | types::GEOPOINT
                | types::GEOPOINT_ARRAY
                | types::GEOPOLYGON
        );
        let sort = numeric_like
            && (!json.contains_key("num_dim") || json.get("facet").is_some_and(|f| f.as_bool() == Some(true)));
        json.insert("sort".into(), Value::Bool(sort));
    }
    if !json.contains_key("infix") {
        json.insert("infix".into(), Value::Bool(false));
    }
    if !json.contains_key("nested") {
        json.insert("nested".into(), Value::Bool(false));
    }
    if !json.contains_key("nested_array") {
        json.insert("nested_array".into(), json!(0));
    }
    if !json.contains_key("num_dim") {
        json.insert("num_dim".into(), json!(0u32));
        json.insert("vec_dist".into(), json!("cosine"));
    }
    if !json.contains_key("vec_dist") {
        json.insert("vec_dist".into(), json!("cosine"));
    }
    if !json.contains_key("reference") {
        json.insert("reference".into(), json!(""));
    }
    if !json.contains_key("embed") {
        json.insert("embed".into(), Value::Null);
    }
    if !json.contains_key("model_config") {
        json.insert("model_config".into(), json!({}));
    }
    if !json.contains_key("range_index") {
        json.insert("range_index".into(), json!(false));
    }
    if !json.contains_key("track_missing_values") {
        json.insert("track_missing_values".into(), json!(false));
    }
    if !json.contains_key("store") {
        json.insert("store".into(), json!(true));
    }
    if !json.contains_key("truncate_len") {
        json.insert("truncate_len".into(), json!(100u32));
    }
    if !json.contains_key("stem") {
        json.insert("stem".into(), json!(false));
    }
    if !json.contains_key("stem_dictionary") {
        json.insert("stem_dictionary".into(), json!(""));
    }
    if !json.contains_key("hnsw_params") {
        json.insert("hnsw_params".into(), json!({"M": 16, "ef_construction": 200}));
    }
    if !json.contains_key("async_reference") {
        json.insert("async_reference".into(), json!(false));
    }
    if !json.contains_key("cascade_delete") {
        json.insert("cascade_delete".into(), json!(true));
    }
    if !json.contains_key("token_separators") {
        json.insert("token_separators".into(), json!([]));
    }
    if !json.contains_key("symbols_to_index") {
        json.insert("symbols_to_index".into(), json!([]));
    }
}

/// An empty nlohmann value: null, `{}`, `[]` or `""`? nlohmann `empty()` is true for null and empty containers only.
fn nl_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Object(m) => m.is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

fn single_chars(v: &Value) -> Vec<char> {
    v.as_array().map_or_default(|a| a.iter().filter_map(|x| x.as_str().and_then(|s| s.chars().next())).collect())
}

/// Builds a `Field` from a JSON object that has gone through `add_default_json_values` (v31's `field(...)` call).
fn field_from_checked_json(j: &Map<String, Value>) -> Field {
    let mut f = Field::new(s(j, "name"), s(j, "type"), b(j, "facet"));
    f.optional = b(j, "optional");
    f.index = b(j, "index");
    f.locale = s(j, "locale").to_string();
    f.nested = b(j, "nested");
    f.nested_array = j.get("nested_array").and_then(Value::as_i64).unwrap_or(0) as i32;
    f.num_dim = j.get("num_dim").and_then(Value::as_u64).unwrap_or(0) as usize;
    f.vec_dist = if s(j, "vec_dist") == "ip" { VecDist::Ip } else { VecDist::Cosine };
    f.reference = s(j, "reference").to_string();
    f.embed = j.get("embed").cloned().unwrap_or(Value::Null);
    f.range_index = b(j, "range_index");
    f.track_missing_values = b(j, "track_missing_values");
    f.store = j.get("store").and_then(Value::as_bool).unwrap_or(true);
    f.truncate_len = j.get("truncate_len").and_then(Value::as_u64).unwrap_or(100) as u32;
    f.stem_dictionary = s(j, "stem_dictionary").to_string();
    f.stem = b(j, "stem") || !f.stem_dictionary.is_empty();
    f.case_sensitive = b(j, "case_sensitive");
    f.ingress = b(j, "ingress");
    f.from_dynamic = s(j, "from_dynamic").to_string();
    f.num_dim_from_model = b(j, "num_dim_from_model");
    f.hnsw_params = j.get("hnsw_params").cloned().unwrap_or(Value::Null);
    f.is_async_reference = b(j, "async_reference");
    f.cascade_delete = j.get("cascade_delete").and_then(Value::as_bool).unwrap_or(true);
    f.token_separators = single_chars(j.get("token_separators").unwrap_or(&Value::Null));
    f.symbols_to_index = single_chars(j.get("symbols_to_index").unwrap_or(&Value::Null));
    let sort = match j.get("sort") {
        Some(Value::Bool(x)) => i32::from(*x),
        Some(Value::Number(n)) => n.as_i64().unwrap_or(-1) as i32,
        _ => -1,
    };
    let infix = match j.get("infix") {
        Some(Value::Bool(x)) => i32::from(*x),
        Some(Value::Number(n)) => n.as_i64().unwrap_or(-1) as i32,
        _ => -1,
    };
    f.set_computed_defaults(sort, infix);
    f
}

/// v31 `field::field_from_json`: a field stored in collection meta.
pub fn field_from_json(json: &Value) -> Field {
    let mut j = json.as_object().cloned().unwrap_or_default();
    add_default_json_values(&mut j);
    field_from_checked_json(&j)
}

fn prop_err(prop: &str, name: &str, tail: &str) -> ApiError {
    ApiError::bad_request(format!("The `{prop}` property of the field `{name}` {tail}"))
}

/// v31 `field::json_field_to_field`.
#[allow(clippy::too_many_arguments)]
pub fn json_field_to_field(
    enable_nested_fields: bool,
    field_value: &mut Value,
    the_fields: &mut Vec<Field>,
    fallback_field_type: &mut String,
    num_auto_detect_fields: &mut usize,
    collection_name: &str,
    ctx: &dyn SchemaContext,
) -> ApiResult<()> {
    const WRONG_FORMAT: &str = "Wrong format for `fields`. It should be an array of objects containing `name`, `type`, `optional` and `facet` properties.";
    let Value::Object(j) = field_value else {
        return Err(ApiError::bad_request(WRONG_FORMAT));
    };
    add_default_json_values(j);
    if !j.get("name").is_some_and(Value::is_string) || !j.get("type").is_some_and(Value::is_string) {
        return Err(ApiError::bad_request(WRONG_FORMAT));
    }
    let name = s(j, "name").to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("Field name cannot be empty."));
    }
    if !j["store"].is_boolean() {
        return Err(prop_err("store", &name, "should be a boolean."));
    }
    if j.contains_key("drop") {
        return Err(ApiError::bad_request(format!(
            "Invalid property `drop` on field `{name}`: it is allowed only during schema update."
        )));
    }
    for prop in ["facet", "optional", "index", "sort", "infix"] {
        if !j[prop].is_boolean() {
            return Err(prop_err(prop, &name, "should be a boolean."));
        }
    }
    if !is_unsigned(&j["truncate_len"]) {
        return Err(prop_err("truncate_len", &name, "should be a non-negative integer."));
    }
    match &j["locale"] {
        Value::String(l) => {
            if !l.is_empty() && l.len() != 2 && l != "de_en" {
                return Err(ApiError::bad_request(format!("The `locale` value of the field `{name}` is not valid.")));
            }
        }
        _ => return Err(prop_err("locale", &name, "should be a string.")),
    }
    if !j["reference"].is_string() {
        return Err(ApiError::bad_request("Reference should be a string."));
    }
    let reference = s(j, "reference").to_string();
    match &j["async_reference"] {
        Value::Bool(true) if reference.is_empty() => {
            return Err(prop_err("async_reference", &name, "is only applicable if `reference` is specified."));
        }
        Value::Bool(_) => {}
        _ => return Err(prop_err("async_reference", &name, "should be a boolean.")),
    }
    match &j["cascade_delete"] {
        Value::Bool(false) => {
            if reference.is_empty() {
                return Err(prop_err("cascade_delete", &name, "is only applicable if `reference` is specified."));
            } else if !b(j, "async_reference") {
                return Err(ApiError::bad_request(format!(
                    "The `cascade_delete: false` option of the field `{name}` is only applicable if `async_reference` is true."
                )));
            }
        }
        Value::Bool(true) => {}
        _ => return Err(prop_err("cascade_delete", &name, "should be a boolean.")),
    }
    if !j["stem"].is_boolean() {
        return Err(prop_err("stem", &name, "should be a boolean."));
    }
    for prop in ["case_sensitive", "ingress"] {
        let Some(v) = j.get(prop) else { continue };
        if !v.is_boolean() {
            return Err(prop_err(prop, &name, "should be a boolean."));
        }
        let t = s(j, "type");
        if v.as_bool() == Some(true) && t != types::STRING && t != types::STRING_ARRAY {
            return Err(ApiError::bad_request(format!(
                "The `{prop}` property is only allowed for string and string[] fields."
            )));
        }
        // Its index is built from the field's own (an `index: false` field has none: the option would do nothing).
        if v.as_bool() == Some(true) && j.get("index").and_then(serde_json::Value::as_bool) == Some(false) {
            return Err(ApiError::bad_request(format!(
                "The `{prop}` property needs an indexed field (`\"index\": true`)."
            )));
        }
    }
    let type_ = s(j, "type").to_string();
    if b(j, "stem") && type_ != types::STRING && type_ != types::STRING_ARRAY {
        return Err(ApiError::bad_request("The `stem` property is only allowed for string and string[] fields."));
    }
    if b(j, "stem") && !crate::stem_language_supported(s(j, "locale")) {
        return Err(ApiError::bad_request(format!(
            "The `locale` value of the field `{name}` is not supported for stem."
        )));
    }
    if !j["range_index"].is_boolean() {
        return Err(prop_err("range_index", &name, "should be a boolean."));
    }
    if b(j, "range_index")
        && !matches!(
            type_.as_str(),
            types::INT32 | types::INT32_ARRAY | types::INT64 | types::INT64_ARRAY | types::FLOAT | types::FLOAT_ARRAY
        )
    {
        return Err(ApiError::bad_request("The `range_index` property is only allowed for the numerical fields`"));
    }
    if !j["track_missing_values"].is_boolean() {
        return Err(prop_err("track_missing_values", &name, "should be a boolean."));
    }
    if b(j, "track_missing_values") && !b(j, "optional") {
        return Err(ApiError::bad_request("The `track_missing_values` property can only be set on optional fields."));
    }
    if b(j, "track_missing_values") && !b(j, "index") {
        return Err(ApiError::bad_request(
            "The `track_missing_values` property can only be set on indexed optional fields.",
        ));
    }

    if name == ".*" {
        if !b(j, "optional") {
            return Err(ApiError::bad_request("Field `.*` must be an optional field."));
        }
        if b(j, "facet") {
            return Err(ApiError::bad_request("Field `.*` cannot be a facet field."));
        }
        if !b(j, "index") {
            return Err(ApiError::bad_request("Field `.*` must be an index field."));
        }
        if !reference.is_empty() {
            return Err(ApiError::bad_request("Field `.*` cannot be a reference field."));
        }
        let mut fallback = Field::new(&name, &type_, b(j, "facet"));
        fallback.optional = b(j, "optional");
        fallback.index = b(j, "index");
        fallback.locale = s(j, "locale").to_string();
        fallback.set_computed_defaults(i32::from(b(j, "sort")), i32::from(b(j, "infix")));
        fallback.track_missing_values = b(j, "track_missing_values");
        if fallback.has_valid_type() {
            fallback_field_type.clone_from(&fallback.type_);
            *num_auto_detect_fields += 1;
        } else {
            return Err(ApiError::bad_request("The `type` of field `.*` is invalid."));
        }
        the_fields.push(fallback);
        return Ok(());
    }

    if !b(j, "sort") && matches!(type_.as_str(), types::GEOPOINT | types::GEOPOINT_ARRAY | types::GEOPOLYGON) {
        return Err(ApiError::bad_request(format!(
            "The `sort` property of the field `{name}` having `{type_}` type cannot be `false`. The sort index is used during GeoSearch."
        )));
    }
    if (type_ == types::OBJECT || type_ == types::OBJECT_ARRAY) && !enable_nested_fields {
        return Err(ApiError::bad_request(
            "Type `object` or `object[]` can be used only when nested fields are enabled by setting` enable_nested_fields` to true.",
        ));
    }
    if b(j, "sort") && type_ == types::AUTO {
        return Err(ApiError::bad_request("The type `auto` is not sortable."));
    }

    if !nl_empty(&j["embed"]) {
        if type_ != types::FLOAT_ARRAY {
            return Err(ApiError::bad_request("Fields with the `embed` parameter can only be of type `float[]`."));
        }
        let Value::Object(embed) = &j["embed"] else {
            return Err(ApiError::bad_request("Property `embed` must be an object."));
        };
        let Some(from) = embed.get("from") else {
            return Err(ApiError::bad_request("Property `embed` must contain a `from` property."));
        };
        let Value::Array(from) = from else {
            return Err(ApiError::bad_request("Property `embed.from` must be an array."));
        };
        if from.is_empty() {
            return Err(ApiError::bad_request("Property `embed.from` must have at least one element."));
        }
        let Some(model_config) = embed.get("model_config") else {
            return Err(ApiError::bad_request("Property `embed.model_config` not found."));
        };
        let model_name = model_config.get("model_name");
        match model_name {
            None => return Err(ApiError::bad_request("Property `embed.model_config.model_name`not found")),
            Some(Value::String(m)) if m.is_empty() => {
                return Err(ApiError::bad_request("Property `embed.model_config.model_name` cannot be empty."));
            }
            Some(Value::String(_)) => {}
            Some(_) => return Err(ApiError::bad_request("Property `embed.model_config.model_name` must be a string.")),
        }
        for p in ["indexing_prefix", "query_prefix"] {
            if model_config.get(p).is_some_and(|v| !v.is_string()) {
                return Err(ApiError::bad_request(format!("Property `embed.model_config.{p}` must be a string.")));
            }
        }
        if from.iter().any(|f| !f.is_string()) {
            return Err(ApiError::bad_request("Property `embed.from` must contain only field names as strings."));
        }
    }

    if !is_unsigned(&j["num_dim"]) {
        return Err(ApiError::bad_request("Property `num_dim` must be a positive integer."));
    } else if json_gt_zero(&j["num_dim"]) {
        if type_ != types::FLOAT_ARRAY {
            return Err(ApiError::bad_request("Property `num_dim` is only allowed on a float array field."));
        }
        if b(j, "facet") {
            return Err(ApiError::bad_request("Property `facet` is not allowed on a vector field."));
        }
        if b(j, "sort") {
            return Err(ApiError::bad_request("Property `sort` cannot be enabled on a vector field."));
        }
        match &j["vec_dist"] {
            Value::String(d) if d == "cosine" || d == "ip" => {}
            Value::String(_) => return Err(ApiError::bad_request("Property `vec_dist` is invalid.")),
            _ => return Err(ApiError::bad_request("Property `vec_dist` must be a string.")),
        }
    }

    {
        let Value::Object(h) = j.get_mut("hnsw_params").expect("default added") else {
            return Err(ApiError::bad_request("Property `hnsw_params` must be an object."));
        };
        if let Some(efc) = h.get("ef_construction")
            && (!is_unsigned(efc) || json_eq_num(efc, 0))
        {
            return Err(ApiError::bad_request("Property `hnsw_params.ef_construction` must be a positive integer."));
        }
        if let Some(m) = h.get("M")
            && (!is_unsigned(m) || json_eq_num(m, 0))
        {
            return Err(ApiError::bad_request("Property `hnsw_params.M` must be a positive integer."));
        }
        h.retain(|k, _| k == "max_elements" || k == "ef_construction" || k == "M" || k == "ef");
        h.entry("ef_construction").or_insert(json!(200));
        h.entry("M").or_insert(json!(16));
    }

    let is_obj = type_ == types::OBJECT || type_ == types::OBJECT_ARRAY;
    let is_regexp_name = name.contains(".*");
    if is_regexp_name && !reference.is_empty() {
        return Err(ApiError::bad_request("Wildcard field cannot have a reference."));
    }
    if is_obj || (!is_regexp_name && enable_nested_fields && name.contains('.')) {
        j.insert("nested".into(), json!(true));
        j.insert("nested_array".into(), json!(Field::VAL_UNKNOWN));
    } else {
        j.insert("nested".into(), json!(false));
        j.insert("nested_array".into(), json!(0));
    }
    if type_ == types::GEOPOINT && !b(j, "sort") {
        j.insert("sort".into(), json!(true));
    }
    if !matches!(s(j, "vec_dist"), "cosine" | "ip") {
        // v31 calls `.value()` on the failed enum cast here and the request fails.
        return Err(ApiError::bad_request("Property `vec_dist` is invalid."));
    }

    if !reference.is_empty() {
        let tokens = crate::split_trimmed(&reference, '.');
        if tokens.len() < 2 {
            return Err(ApiError::bad_request(format!("Invalid reference `{reference}`.")));
        }
        let mut ref_coll_name = tokens[0].clone();
        if let Some(target) = ctx.resolve_symlink(&ref_coll_name) {
            ref_coll_name = target;
        }
        if ref_coll_name == collection_name {
            return Err(ApiError::bad_request(format!(
                "Referencing a field of the same collection is not allowed: `{name}` field references `{collection_name}` collection."
            )));
        }
        if crate::split_trimmed(&name, '.').len() > 2 {
            return Err(ApiError::bad_request(format!(
                "`{name}` field cannot have a reference. Only the top-level field of an object is allowed."
            )));
        }
    }
    for (prop, msg) in [
        ("token_separators", "The `token_separators` must be an array of characters."),
        ("symbols_to_index", "The `symbols_to_index` must be an array of characters."),
    ] {
        if let Some(Value::Array(items)) = j.get(prop) {
            for item in items {
                match item {
                    Value::String(x) if x.len() == 1 => {}
                    _ => return Err(ApiError::bad_request(msg)),
                }
            }
        }
    }

    let f = field_from_checked_json(j);
    let nested = f.nested;
    let optional = f.optional;
    the_fields.push(f);
    if !reference.is_empty() {
        let helper_type = if types::is_array(&type_) { types::INT64_ARRAY } else { types::INT64 };
        let mut helper = Field::new(&format!("{name}{REFERENCE_HELPER_FIELD_SUFFIX}"), helper_type, false);
        helper.optional = optional;
        helper.index = true;
        helper.nested = nested;
        the_fields.push(helper);
    }
    Ok(())
}

/// v31 `field::json_fields_to_fields`.
pub fn json_fields_to_fields(
    enable_nested_fields: bool,
    fields_json: &mut [Value],
    fallback_field_type: &mut String,
    the_fields: &mut Vec<Field>,
    collection_name: &str,
    ctx: &dyn SchemaContext,
) -> ApiResult<()> {
    let mut num_auto_detect_fields = 0usize;
    let snapshot: Vec<Value> = fields_json.to_vec();
    for field_json in fields_json.iter_mut() {
        if field_json.get("name").and_then(Value::as_str) == Some("id") {
            // v31 ignores a field named `id` (logs a warning) for backward compatibility.
            continue;
        }
        json_field_to_field(
            enable_nested_fields,
            field_json,
            the_fields,
            fallback_field_type,
            &mut num_auto_detect_fields,
            collection_name,
            ctx,
        )?;
        if the_fields.last().is_some_and(|f| !nl_empty(&f.embed)) {
            let last = the_fields.len() - 1;
            validate_and_init_embed_field(&[], field_json, &snapshot, &mut the_fields[last], ctx)?;
        }
    }
    if num_auto_detect_fields > 1 {
        return Err(ApiError::bad_request("There can be only one field named `.*`."));
    }
    Ok(())
}

/// v31 `field::validate_and_init_embed_field` (field.cpp:852): `embed.from` names a string, string array or
/// image field of `fields_json` (the request's fields) or else of `search_schema` (the collection's, for an
/// alter; empty at creation).
pub fn validate_and_init_embed_field(
    search_schema: &[Field],
    field_json: &mut Value,
    fields_json: &[Value],
    the_field: &mut Field,
    ctx: &dyn SchemaContext,
) -> ApiResult<()> {
    const ERR: &str =
        "Property `embed.from` can only refer to string, string array or image (for supported models) fields.";
    const MAPPING_ERR: &str =
        "Property `embed.from` can only refer to string or string array fields when mapping is provided.";
    let embed = field_json["embed"].clone();
    let found_mapping = embed.get("mapping").is_some();
    for from in embed["from"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let t = match fields_json.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(from)) {
            Some(target) => target.get("type").and_then(Value::as_str).unwrap_or("").to_string(),
            None => match search_schema.iter().find(|f| f.name == from) {
                Some(f) => f.type_.clone(),
                None => return Err(ApiError::bad_request(ERR)),
            },
        };
        let t = t.as_str();
        if t != types::STRING && t != types::STRING_ARRAY && t != types::IMAGE {
            return Err(ApiError::bad_request(ERR));
        } else if t != types::STRING && t != types::STRING_ARRAY && found_mapping {
            return Err(ApiError::bad_request(MAPPING_ERR));
        }
    }
    if let Some(mapping) = embed.get("mapping") {
        let ok = mapping
            .as_array()
            .is_some_and(|m| m.iter().all(Value::is_string) && m.len() == embed["from"].as_array().map_or(0, Vec::len));
        if !ok {
            return Err(ApiError::bad_request(
                "Field mapping must be a string array with same size as embed.from array",
            ));
        }
    }
    let model_config = &embed["model_config"];
    let mut num_dim = field_json["num_dim"].as_u64().unwrap_or(0) as usize;
    if let Some(pt) = model_config.get("personalization_type") {
        if pt == "recommendation" {
            num_dim = ctx.validate_personalization_model(model_config, num_dim)?;
        } else {
            return Err(ApiError::bad_request("Invalid personalization type."));
        }
    } else {
        the_field.num_dim_from_model = num_dim == 0;
        num_dim = ctx.init_embed_model(model_config, num_dim)?;
    }
    field_json["num_dim"] = json!(num_dim);
    the_field.num_dim = num_dim;
    Ok(())
}

/// The keys both JSON forms of a field (`field_to_json_field`, the collection summary) end with, in v31's order:
/// the vector's `num_dim`/`vec_dist`, the reference, the field's own separators and symbols, each when set.
pub(crate) fn insert_vector_reference_symbols(v: &mut Map<String, Value>, f: &Field) {
    if f.num_dim > 0 {
        v.insert("num_dim".into(), json!(f.num_dim));
        v.insert("vec_dist".into(), json!(f.vec_dist.as_str()));
    }
    if !f.reference.is_empty() {
        v.insert("reference".into(), json!(f.reference));
        v.insert("async_reference".into(), json!(f.is_async_reference));
        v.insert("cascade_delete".into(), json!(f.cascade_delete));
    }
    if !f.token_separators.is_empty() {
        v.insert(
            "token_separators".into(),
            json!(f.token_separators.iter().map(std::string::ToString::to_string).collect::<Vec<_>>()),
        );
    }
    if !f.symbols_to_index.is_empty() {
        v.insert(
            "symbols_to_index".into(),
            json!(f.symbols_to_index.iter().map(std::string::ToString::to_string).collect::<Vec<_>>()),
        );
    }
}

/// v31 `field::field_to_json_field`: the form kept in collection meta.
pub fn field_to_json_field(f: &Field) -> Value {
    let mut v = Map::new();
    v.insert("name".into(), json!(f.name));
    v.insert("type".into(), json!(f.type_));
    v.insert("facet".into(), json!(f.facet));
    v.insert("optional".into(), json!(f.optional));
    v.insert("index".into(), json!(f.index));
    v.insert("sort".into(), json!(f.sort));
    v.insert("infix".into(), json!(f.infix));
    v.insert("locale".into(), json!(f.locale));
    v.insert("store".into(), json!(f.store));
    v.insert("truncate_len".into(), json!(f.truncate_len));
    v.insert("stem".into(), json!(f.stem));
    v.insert("range_index".into(), json!(f.range_index));
    v.insert("track_missing_values".into(), json!(f.track_missing_values));
    v.insert("stem_dictionary".into(), json!(f.stem_dictionary));
    if f.case_sensitive {
        v.insert("case_sensitive".into(), json!(true));
    }
    if f.ingress {
        v.insert("ingress".into(), json!(true));
    }
    if !f.from_dynamic.is_empty() {
        v.insert("from_dynamic".into(), json!(f.from_dynamic));
    }
    if f.embed.get("from").is_some() {
        v.insert("embed".into(), f.embed.clone());
        if f.num_dim_from_model {
            v.insert("num_dim_from_model".into(), json!(true));
        }
    }
    v.insert("nested".into(), json!(f.nested));
    if f.nested {
        v.insert("nested_array".into(), json!(f.nested_array));
    }
    insert_vector_reference_symbols(&mut v, f);
    if f.num_dim > 0 && !nl_empty(&f.hnsw_params) {
        v.insert("hnsw_params".into(), f.hnsw_params.clone());
    }
    Value::Object(v)
}

/// v31 `field::fields_to_json_fields`: validates the parsed fields and returns their meta form.
pub fn fields_to_json_fields(fields: &[Field], default_sorting_field: &str) -> ApiResult<Vec<Value>> {
    let mut out = Vec::with_capacity(fields.len());
    let mut found_default_sorting_field = false;
    let mut unique: std::collections::BTreeMap<&str, Vec<&Field>> = std::collections::BTreeMap::new();
    for f in fields {
        unique.entry(f.name.as_str()).or_default().push(f);
        if f.name == "id" {
            continue;
        }
        out.push(field_to_json_field(f));
        if !f.has_valid_type() {
            return Err(ApiError::bad_request(format!(
                "Field `{}` has an invalid data type `{}`, see docs for supported data types.",
                f.name, f.type_
            )));
        }
        if f.name == default_sorting_field && !f.is_sortable() {
            return Err(ApiError::bad_request(format!(
                "Default sorting field `{default_sorting_field}` is not a sortable type."
            )));
        }
        if f.name == default_sorting_field {
            if f.optional {
                return Err(ApiError::bad_request(format!(
                    "Default sorting field `{default_sorting_field}` cannot be an optional field."
                )));
            }
            if f.is_geopoint() {
                return Err(ApiError::bad_request("Default sorting field cannot be of type geopoint."));
            }
            if f.is_geopolygon() {
                return Err(ApiError::bad_request("Default sorting field cannot be of type geopolygon."));
            }
            found_default_sorting_field = true;
        }
        if f.is_dynamic() && !f.nested && !f.optional {
            return Err(ApiError::bad_request(format!("Field `{}` must be an optional field.", f.name)));
        }
        if f.name == ".*" && !f.index {
            return Err(ApiError::bad_request(format!("Field `{}` cannot be marked as non-indexable.", f.name)));
        }
        if !f.index && f.facet {
            return Err(ApiError::bad_request(format!(
                "Field `{}` cannot be a facet since it's marked as non-indexable.",
                f.name
            )));
        }
        if !f.is_sort_field() && f.sort {
            return Err(ApiError::bad_request(format!("Field `{}` cannot be a sortable field.", f.name)));
        }
    }
    if !default_sorting_field.is_empty() && !found_default_sorting_field {
        return Err(ApiError::bad_request(format!(
            "Default sorting field is defined as `{default_sorting_field}` but is not found in the schema."
        )));
    }
    for same in unique.values().filter(|v| v.len() > 1) {
        let num_dynamic = same.iter().filter(|f| f.name == ".*" || f.is_dynamic()).count();
        let num_static = same.len() - num_dynamic;
        if num_static > 1 || num_dynamic > 1 {
            return Err(ApiError::bad_request("There are duplicate field names in the schema."));
        }
    }
    Ok(out)
}
