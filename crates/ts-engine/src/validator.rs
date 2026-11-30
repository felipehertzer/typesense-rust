//! Document validation and value coercion before indexing, a port of v31 `src/validator.cpp`.

use serde_json::{Map, Value, json};
use ts_json::cnum;
use ts_schema::{ApiError, ApiResult, Field, types};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtyValues {
    Reject,
    Drop,
    CoerceOrReject,
    CoerceOrDrop,
}

impl DirtyValues {
    /// v31 `Collection::parse_dirty_values_option` (collection.cpp:8542): upper-cased name, else REJECT when the
    /// collection has no `.*` field and no dynamic fields, COERCE_OR_REJECT otherwise.
    pub fn parse(s: &str, has_auto_fields: bool) -> DirtyValues {
        match s.to_ascii_uppercase().as_str() {
            "REJECT" => DirtyValues::Reject,
            "DROP" => DirtyValues::Drop,
            "COERCE_OR_REJECT" => DirtyValues::CoerceOrReject,
            "COERCE_OR_DROP" => DirtyValues::CoerceOrDrop,
            _ if has_auto_fields => DirtyValues::CoerceOrReject,
            _ => DirtyValues::Reject,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexOperation {
    Create,
    Upsert,
    Update,
    Emplace,
    Delete,
}

impl IndexOperation {
    /// v31 `get_index_operation`.
    pub fn parse(action: &str) -> IndexOperation {
        match action {
            "upsert" => IndexOperation::Upsert,
            "update" => IndexOperation::Update,
            "emplace" => IndexOperation::Emplace,
            "delete" => IndexOperation::Delete,
            _ => IndexOperation::Create,
        }
    }
}

const HINT: &str = "has an incorrect type. Hint: field inside an array of objects must be an array type as well.";

fn is_integer(v: &Value) -> bool {
    matches!(v, Value::Number(n) if n.is_i64() || n.is_u64())
}

fn is_number(v: &Value) -> bool {
    v.is_number()
}

fn type_error(field: &Field, item: &Value, suffix: &str, kind: &str) -> ApiError {
    if field.nested && item.is_array() {
        ApiError::bad_request(format!("Field `{}` {HINT}", field.name))
    } else {
        ApiError::bad_request(format!("Field `{}` must be {suffix} {kind}.", field.name))
    }
}

/// Where the value being coerced lives: the field itself or one element of its array.
enum Slot {
    Single,
    Elem(usize),
}

/// Outcome of coercing one array element: keep going, or the element was removed.
enum Elem {
    Kept,
    Erased,
}

fn item_mut<'a>(doc: &'a mut Map<String, Value>, name: &str, slot: &Slot) -> &'a mut Value {
    let v = doc.get_mut(name).expect("field present");
    match slot {
        Slot::Single => v,
        Slot::Elem(i) => &mut v.as_array_mut().expect("array")[*i],
    }
}

fn erase(doc: &mut Map<String, Value>, name: &str, slot: &Slot) -> Elem {
    match slot {
        Slot::Single => {
            doc.remove(name);
            Elem::Erased
        }
        Slot::Elem(i) => {
            if let Some(a) = doc.get_mut(name).and_then(Value::as_array_mut) {
                a.remove(*i);
            }
            Elem::Erased
        }
    }
}

/// The REJECT / DROP prologue shared by the scalar coercions: `Some` when it decides the outcome.
fn reject_or_drop(
    dv: DirtyValues,
    field: &Field,
    doc: &mut Map<String, Value>,
    slot: &Slot,
    suffix: &str,
    kind: &str,
) -> Option<ApiResult<Elem>> {
    let item = item_mut(doc, &field.name, slot).clone();
    match dv {
        DirtyValues::Reject => Some(Err(type_error(field, &item, suffix, kind))),
        DirtyValues::Drop if !field.optional => Some(Err(type_error(field, &item, suffix, kind))),
        DirtyValues::Drop => Some(Ok(erase(doc, &field.name, slot))),
        _ => None,
    }
}

/// The COERCE_OR_DROP / COERCE_OR_REJECT epilogue when the value could not be coerced.
fn not_coercible(
    dv: DirtyValues,
    field: &Field,
    doc: &mut Map<String, Value>,
    slot: &Slot,
    suffix: &str,
    kind: &str,
) -> ApiResult<Elem> {
    let item = item_mut(doc, &field.name, slot).clone();
    if dv == DirtyValues::CoerceOrDrop {
        if !field.optional {
            return Err(type_error(field, &item, suffix, kind));
        }
        Ok(erase(doc, &field.name, slot))
    } else {
        Err(type_error(field, &item, suffix, kind))
    }
}

/// Whether an integer value lies outside int32's range.
fn outside_int32(v: &Value) -> bool {
    v.as_i64().map_or_else(|| v.as_u64().is_some(), |x| x < i64::from(i32::MIN) || x > i64::from(i32::MAX))
}

/// An integer outside int32's range in an int32 field: dropped where a value that does not coerce is (an optional
/// field under `drop` / `coerce_or_drop`), else refused. v31 stored it, and its filters then refused the value
/// (typesense#2803).
fn int32_out_of_range(dv: DirtyValues, field: &Field, doc: &mut Map<String, Value>, slot: &Slot) -> ApiResult<Elem> {
    if field.optional && matches!(dv, DirtyValues::Drop | DirtyValues::CoerceOrDrop) {
        return Ok(erase(doc, &field.name, slot));
    }
    Err(ApiError::bad_request(format!("Field `{}` is outside the range of int32.", field.name)))
}

fn coerce_string(dv: DirtyValues, field: &Field, doc: &mut Map<String, Value>, slot: &Slot) -> ApiResult<Elem> {
    let suffix = if matches!(slot, Slot::Elem(_)) { "an array of" } else { "a" };
    if let Some(r) = reject_or_drop(dv, field, doc, slot, suffix, "string") {
        return r;
    }
    let item = item_mut(doc, &field.name, slot);
    let coerced = match &*item {
        Value::Number(n) if n.is_i64() || n.is_u64() => {
            let i = n.as_i64().unwrap_or_else(|| n.as_u64().unwrap_or(0) as i64);
            Some(i.to_string())
        }
        Value::Number(n) => Some(cnum::float_to_str(n.as_f64().unwrap_or(0.0) as f32)),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        _ => None,
    };
    match coerced {
        Some(s) => {
            *item = Value::String(s);
            Ok(Elem::Kept)
        }
        None => not_coercible(dv, field, doc, slot, suffix, "string"),
    }
}

fn coerce_int32(dv: DirtyValues, field: &Field, doc: &mut Map<String, Value>, slot: &Slot) -> ApiResult<Elem> {
    let suffix = if matches!(slot, Slot::Elem(_)) { "an array of" } else { "an" };
    if let Some(r) = reject_or_drop(dv, field, doc, slot, suffix, "int32") {
        return r;
    }
    let item = item_mut(doc, &field.name, slot);
    let coerced = match &*item {
        Value::Number(n) if n.is_f64() => Some(json!((n.as_f64().unwrap_or(0.0) as f32) as i32)),
        Value::Bool(b) => Some(json!(i32::from(*b))),
        Value::String(s) if cnum::is_int32(s) => Some(json!(cnum::atoll(s))),
        _ => None,
    };
    let r = match coerced {
        Some(v) => {
            *item = v;
            Elem::Kept
        }
        None => not_coercible(dv, field, doc, slot, suffix, "int32")?,
    };
    // collection v31 reads `document[field_name]` here even for array elements (validator.cpp:323); for an
    // array that conversion throws in v31. Only the single-value case is reproduced.
    if matches!(slot, Slot::Single)
        && let Some(v) = doc.get(&field.name)
        && v.as_i64().is_some_and(|x| x > i64::from(i32::MAX))
    {
        if field.optional && matches!(dv, DirtyValues::Drop | DirtyValues::CoerceOrReject) {
            doc.remove(&field.name);
        } else {
            return Err(ApiError::bad_request(format!("Field `{}` exceeds maximum value of int32.", field.name)));
        }
    }
    Ok(r)
}

fn coerce_int64(dv: DirtyValues, field: &Field, doc: &mut Map<String, Value>, slot: &Slot) -> ApiResult<Elem> {
    let suffix = if matches!(slot, Slot::Elem(_)) { "an array of" } else { "an" };
    if matches!(slot, Slot::Elem(_)) && field.nested && field.is_reference_helper {
        let item = item_mut(doc, &field.name, slot);
        let ok = item.as_array().is_some_and(|a| a.len() == 2 && a[0].is_u64() && a[1].is_u64());
        if !ok {
            return Err(ApiError::bad_request(format!(
                "`{}` object array reference helper field has wrong value `{}`.",
                field.name,
                ts_json::to_string(item)
            )));
        }
        return Ok(Elem::Kept);
    }
    if let Some(r) = reject_or_drop(dv, field, doc, slot, suffix, "int64") {
        return r;
    }
    let item = item_mut(doc, &field.name, slot);
    let coerced = match &*item {
        Value::Number(n) if n.is_f64() => Some(json!((n.as_f64().unwrap_or(0.0) as f32) as i64)),
        Value::Bool(b) => Some(json!(i64::from(*b))),
        Value::String(s) if cnum::is_int64(s) => Some(json!(cnum::atoll(s))),
        _ => None,
    };
    match coerced {
        Some(v) => {
            *item = v;
            Ok(Elem::Kept)
        }
        None => not_coercible(dv, field, doc, slot, suffix, "int64"),
    }
}

fn coerce_bool(dv: DirtyValues, field: &Field, doc: &mut Map<String, Value>, slot: &Slot) -> ApiResult<Elem> {
    let suffix = if matches!(slot, Slot::Elem(_)) { "a array of" } else { "a" };
    if let Some(r) = reject_or_drop(dv, field, doc, slot, suffix, "bool") {
        return r;
    }
    let item = item_mut(doc, &field.name, slot);
    match &*item {
        Value::Number(n) if (n.is_i64() || n.is_u64()) && matches!(n.as_i64(), Some(0 | 1)) => {
            *item = json!(n.as_i64() == Some(1));
            Ok(Elem::Kept)
        }
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "true" => {
                *item = json!(true);
                Ok(Elem::Kept)
            }
            "false" => {
                *item = json!(false);
                Ok(Elem::Kept)
            }
            _ => Err(ApiError::bad_request(format!("Field `{}` must be {suffix} bool.", field.name))),
        },
        _ => not_coercible(dv, field, doc, slot, suffix, "bool"),
    }
}

fn coerce_float(dv: DirtyValues, field: &Field, doc: &mut Map<String, Value>, slot: &Slot) -> ApiResult<Elem> {
    let suffix = if matches!(slot, Slot::Elem(_)) { "a array of" } else { "a" };
    if let Some(r) = reject_or_drop(dv, field, doc, slot, suffix, "float") {
        return r;
    }
    let item = item_mut(doc, &field.name, slot);
    let coerced = match &*item {
        Value::String(s) if cnum::is_float(s) => Some(json!(cnum::atof(s))),
        Value::Bool(b) => Some(json!(if *b { 1.0 } else { 0.0 })),
        _ => None,
    };
    match coerced {
        Some(v) => {
            *item = v;
            Ok(Elem::Kept)
        }
        None => not_coercible(dv, field, doc, slot, suffix, "float"),
    }
}

/// Coerces a `[lat, lng]` pair living at `pair` (the field itself, or an element of a geopoint array).
fn coerce_geopoint(
    dv: DirtyValues,
    field: &Field,
    doc: &mut Map<String, Value>,
    slot: &Slot,
    pair: &mut Value,
) -> ApiResult<Elem> {
    let suffix = if matches!(slot, Slot::Elem(_)) { "an array of" } else { "a" };
    let err = || ApiError::bad_request(format!("Field `{}` must be {suffix} geopoint.", field.name));
    match dv {
        DirtyValues::Reject => return Err(err()),
        DirtyValues::Drop if !field.optional => return Err(err()),
        DirtyValues::Drop => return Ok(erase(doc, &field.name, slot)),
        _ => {}
    }
    for i in 0..2 {
        if let Value::String(s) = &pair[i]
            && cnum::is_float(s)
        {
            pair[i] = json!(f64::from(cnum::stof(s)));
        }
    }
    if !is_number(&pair[0]) || !is_number(&pair[1]) {
        if dv == DirtyValues::CoerceOrDrop {
            if !field.optional {
                return Err(err());
            }
            return Ok(erase(doc, &field.name, slot));
        }
        return Err(err());
    }
    Ok(Elem::Kept)
}

/// v31 `validator_t::coerce_element`.
pub fn coerce_element(field: &Field, doc: &mut Map<String, Value>, dv: DirtyValues) -> ApiResult<()> {
    let name = field.name.as_str();
    let t = field.type_.as_str();
    let ele = doc.get(name).cloned().unwrap_or(Value::Null);
    match t {
        types::STRING => {
            if !ele.is_string() {
                coerce_string(dv, field, doc, &Slot::Single)?;
            }
        }
        types::INT32 => {
            if !is_integer(&ele) {
                coerce_int32(dv, field, doc, &Slot::Single)?;
            } else if outside_int32(&ele) {
                int32_out_of_range(dv, field, doc, &Slot::Single)?;
            }
        }
        types::INT64 => {
            if !is_integer(&ele) {
                coerce_int64(dv, field, doc, &Slot::Single)?;
            }
        }
        types::FLOAT => {
            if !is_number(&ele) {
                coerce_float(dv, field, doc, &Slot::Single)?;
            }
        }
        types::BOOL => {
            if !ele.is_boolean() {
                coerce_bool(dv, field, doc, &Slot::Single)?;
            }
        }
        types::GEOPOINT => {
            let Some(a) = ele.as_array().filter(|a| a.len() == 2) else {
                return Err(ApiError::bad_request(format!("Field `{name}` must be a 2 element array: [lat, lng].")));
            };
            if !(is_number(&a[0]) && is_number(&a[1])) {
                let mut pair = ele.clone();
                if let Elem::Kept = coerce_geopoint(dv, field, doc, &Slot::Single, &mut pair)? {
                    doc.insert(name.to_string(), pair);
                }
            }
        }
        _ if field.is_array() => {
            if ele.is_null() {
                doc.insert(name.to_string(), json!([]));
            }
            let ele = doc.get(name).cloned().unwrap_or(Value::Null);
            if !ele.is_array() {
                let is_auto_embedding = t == types::FLOAT_ARRAY && field.embed.get("from").is_some();
                if (field.optional && matches!(dv, DirtyValues::Drop | DirtyValues::CoerceOrDrop)) || is_auto_embedding
                {
                    doc.remove(name);
                    return Ok(());
                }
                return Err(ApiError::bad_request(format!("Field `{name}` must be an array.")));
            }
            let arr = ele.as_array().expect("array");
            if field.nested && t == types::GEOPOINT_ARRAY && arr.first().is_some_and(Value::is_number) {
                if !arr.is_empty() && arr.len() % 2 != 0 {
                    return Err(ApiError::bad_request(format!(
                        "Nested field `{name}` does not contain valid geopoint values."
                    )));
                }
                // Flat [lat, lng, lat, lng, ...] form of a nested geopoint array.
                let mut flat = arr.clone();
                for ai in (0..flat.len()).step_by(2) {
                    if !(is_number(&flat[ai]) && is_number(&flat[ai + 1])) {
                        let mut pair = json!([flat[ai].clone(), flat[ai + 1].clone()]);
                        if let Elem::Erased = coerce_geopoint(dv, field, doc, &Slot::Single, &mut pair)? {
                            return Ok(());
                        }
                        flat[ai] = pair[0].clone();
                        flat[ai + 1] = pair[1].clone();
                    }
                }
                doc.insert(name.to_string(), Value::Array(flat));
                return Ok(());
            }
            if t == types::FLOAT_ARRAY && field.num_dim != 0 && field.num_dim != arr.len() {
                return Err(ApiError::bad_request(format!("Field `{name}` must have {} dimensions.", field.num_dim)));
            }
            let mut i = 0;
            loop {
                let Some(item) = doc.get(name).and_then(Value::as_array).and_then(|a| a.get(i)).cloned() else {
                    break;
                };
                if item.is_null() && field.nested {
                    i += 1;
                    continue;
                }
                let slot = Slot::Elem(i);
                let outcome = match t {
                    types::STRING_ARRAY if !item.is_string() => coerce_string(dv, field, doc, &slot)?,
                    types::INT32_ARRAY if !is_integer(&item) => coerce_int32(dv, field, doc, &slot)?,
                    types::INT32_ARRAY if outside_int32(&item) => int32_out_of_range(dv, field, doc, &slot)?,
                    types::INT64_ARRAY if !is_integer(&item) => coerce_int64(dv, field, doc, &slot)?,
                    types::FLOAT_ARRAY if !is_number(&item) => coerce_float(dv, field, doc, &slot)?,
                    types::BOOL_ARRAY if !item.is_boolean() => coerce_bool(dv, field, doc, &slot)?,
                    types::GEOPOINT_ARRAY => {
                        let Some(p) = item.as_array().filter(|p| p.len() == 2) else {
                            return Err(ApiError::bad_request(format!(
                                "Field `{name}` must contain 2 element arrays: [ [lat, lng],... ]."
                            )));
                        };
                        if !(is_number(&p[0]) && is_number(&p[1])) {
                            let mut pair = item.clone();
                            let r = coerce_geopoint(dv, field, doc, &slot, &mut pair)?;
                            if let Elem::Kept = r
                                && let Some(a) = doc.get_mut(name).and_then(Value::as_array_mut)
                            {
                                a[i] = pair;
                            }
                            r
                        } else {
                            Elem::Kept
                        }
                    }
                    _ => Elem::Kept,
                };
                if let Elem::Kept = outcome {
                    i += 1;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// What validation needs to know about the collection.
pub struct ValidationSchema<'a> {
    /// Fields in v31 `search_schema` iteration order.
    pub fields: &'a [Field],
    pub default_sorting_field: &'a str,
    /// Names of fields with `embed.from` (validated separately).
    pub embedding_fields: &'a [&'a Field],
    pub fallback_field_type: &'a str,
}

/// v31 `validator_t::validate_index_in_memory`.
pub fn validate_index_in_memory(
    doc: &mut Map<String, Value>,
    s: &ValidationSchema<'_>,
    op: IndexOperation,
    is_update: bool,
    dv: DirtyValues,
    validate_embedding_fields: bool,
) -> ApiResult<()> {
    let missing_default_sort_field = !s.default_sorting_field.is_empty() && !doc.contains_key(s.default_sorting_field);
    if matches!(op, IndexOperation::Create | IndexOperation::Upsert) && missing_default_sort_field {
        return Err(ApiError::bad_request(format!(
            "Field `{}` has been declared as a default sorting field, but is not found in the document.",
            s.default_sorting_field
        )));
    }
    for field in s.fields {
        let name = field.name.as_str();
        if s.embedding_fields.iter().any(|f| f.name == name) {
            continue;
        }
        if name == "id" || field.is_object() {
            continue;
        }
        let present = doc.contains_key(name);
        if (field.optional
            || op == IndexOperation::Update
            || (op == IndexOperation::Emplace && is_update)
            || field.is_reference_helper)
            && !present
        {
            continue;
        }
        let is_auto_embedding = field.type_ == types::FLOAT_ARRAY && field.embed.get("from").is_some();
        if !present && !is_auto_embedding && field.store {
            return Err(ApiError::bad_request(format!(
                "Field `{name}` has been declared in the schema, but is not found in the document."
            )));
        }
        // nlohmann `document[field_name]` inserts null when the key is absent.
        let ele = doc.entry(name.to_string()).or_insert(Value::Null).clone();
        if (field.optional || !field.store) && ele.is_null() {
            if !is_update {
                doc.remove(name);
            }
            continue;
        }
        coerce_element(field, doc, dv)?;
    }
    if validate_embedding_fields {
        validate_embed_fields(doc, s.embedding_fields, s.fields, is_update)?;
    }
    Ok(())
}

/// v31 `validator_t::validate_embed_fields`.
pub fn validate_embed_fields(
    doc: &Map<String, Value>,
    embedding_fields: &[&Field],
    fields: &[Field],
    is_update: bool,
) -> ApiResult<()> {
    for field in embedding_fields {
        if let Some(vec) = doc.get(&field.name)
            && !is_update
        {
            let bad = match vec {
                Value::Array(a) => a.is_empty() || !a[0].is_number() || a.len() != field.num_dim,
                _ => true,
            };
            if bad {
                let empty = match vec {
                    Value::Array(a) => a.is_empty(),
                    Value::Null => true,
                    Value::Object(o) => o.is_empty(),
                    _ => false,
                };
                if field.optional && empty {
                    continue;
                }
                return Err(ApiError::bad_request(format!("Field `{}` contains an invalid embedding.", field.name)));
            }
            if vec.as_array().is_some_and(|a| a.iter().any(|x| !x.is_number())) {
                return Err(ApiError::bad_request(format!("Field `{}` contains invalid float values.", field.name)));
            }
            continue;
        }
        let mut all_optional_and_null = true;
        for from in field.embed["from"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let Some(schema_field) = fields.iter().find(|f| f.name == from) else {
                return Err(ApiError::bad_request(format!(
                    "Field `{}` has invalid fields to create embeddings from.",
                    field.name
                )));
            };
            let v = doc.get(from);
            if v.is_none_or(Value::is_null) {
                if !is_update && !schema_field.optional {
                    return Err(ApiError::bad_request(format!("Field `{from}` is needed to create embedding.")));
                }
                continue;
            }
            let v = v.expect("present");
            all_optional_and_null = false;
            if (schema_field.type_ == types::STRING && !v.is_string())
                || (schema_field.type_ == types::STRING_ARRAY && !v.is_array())
            {
                return Err(ApiError::bad_request(format!("Field `{from}` has malformed data.")));
            }
            if let Value::Array(a) = v
                && a.iter().any(|x| !x.is_string())
            {
                return Err(ApiError::bad_request(format!("Field `{from}` has malformed data.")));
            }
        }
        if all_optional_and_null && !field.optional && !is_update {
            return Err(ApiError::bad_request(format!(
                "No valid fields found to create embedding for `{}`, please provide at least one valid field or make the embedding field optional.",
                field.name
            )));
        }
    }
    Ok(())
}
