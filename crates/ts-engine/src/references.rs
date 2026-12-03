//! References between collections: the helper fields written at import (v31
//! `Join::populate_reference_helper_fields`, src/join.cpp:110) and the joins in `filter_by`
//! (`do_filtering_with_reference_ids`, `get_reference_filter_ids`).

use crate::collection::{Collection, SchemaState};
use roaring::RoaringBitmap;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use ts_schema::field::{REFERENCE_HELPER_FIELD_SUFFIX, REFERENCE_HELPER_FIELDS};
use ts_schema::{ApiError, ApiResult, Field, types};

/// v31 `Join::reference_helper_sentinel_value` (UINT32_MAX): an async reference not resolved yet.
pub const SENTINEL: u64 = u32::MAX as u64;

/// Access to the other collections of the server.
pub trait Peers: Sync {
    /// The collection a join names: `name` (or the alias), else, for `coll.field`, `coll` (a join through the
    /// reference field `field`: [`join_field`]).
    fn collection(&self, name: &str) -> Option<Arc<Collection>>;

    /// The collection (or alias) named exactly `name`.
    fn collection_exact(&self, name: &str) -> Option<Arc<Collection>> {
        self.collection(name)
    }

    /// Every collection of the server (the referencing collections of an async reference).
    fn collections(&self) -> Vec<Arc<Collection>> {
        Vec::new()
    }

    /// The embedding model of a field (v31 `EmbedderManager::get_text_embedder(model_config, num_dim)`).
    fn embedder(&self, model_config: &Value, _num_dim: usize) -> ApiResult<crate::embedders::Embedder> {
        Err(ApiError::bad_request(format!(
            "Model not found: {}",
            model_config.get("model_name").and_then(Value::as_str).unwrap_or("")
        )))
    }

    /// The collection a name stands for: the alias's target, else the name (v31 `resolve_symlink`).
    fn resolve(&self, name: &str) -> String {
        name.to_string()
    }

    /// The personalization model `id` (v31 `PersonalizationModelManager::get_model`).
    fn personalization_model(&self, _id: &str) -> ApiResult<Value> {
        Err(ApiError::not_found("Model not found"))
    }

    /// The loaded personalization model `id` (v31 `PersonalizationModelManager::get_model_embedder`).
    fn personalization_embedder(&self, _id: &str) -> Option<Arc<ts_embed::personalization::PersonalizationModel>> {
        None
    }

    /// The loaded voice query model `name` (v31 `Collection::vq_model`).
    fn voice_model(&self, _name: &str) -> Option<Arc<dyn ts_embed::voice::VoiceModel>> {
        None
    }

    /// The user's last `n` events of the analytics rule `name` (v31 `AnalyticsManager::get_events`).
    fn user_events(&self, _user_id: &str, _name: &str, _n: usize) -> ApiResult<Value> {
        Err(ApiError::bad_request("Rule not found"))
    }

    /// v31 `CollectionManager::process_embedding_field_delete`: an embedding field using `model_name` is gone;
    /// the model leaves memory when no field uses it any more.
    fn embedding_model_released(&self, _model_name: &str) {}

    /// v31 `EmbedderManager::update_remote_model_apikey`: the field's remote embedder takes the new key.
    fn update_remote_api_key(&self, _model_config: &Value, _api_key: &str, _num_dim: usize) -> ApiResult<()> {
        Err(ApiError::not_found("Text embedder was not found."))
    }

    /// The search limits (v31 `Config`).
    fn limits(&self) -> crate::limits::Limits {
        crate::limits::Limits::default()
    }

    /// The words of the stopword set `name`, None when there is no such set.
    fn stopwords(&self, _name: &str) -> Option<std::collections::BTreeSet<String>> {
        None
    }

    /// The synonym set `name` (v31 `SynonymIndexManager::get_synonym_index`: 404 "Synonym index not found").
    fn synonym_set(&self, _name: &str) -> ApiResult<Arc<crate::synonyms::SynonymIndex>> {
        Err(ApiError::not_found("Synonym index not found"))
    }

    /// The curation set `name` (v31 `CurationIndexManager::get_curation_index`).
    fn curation_set(&self, _name: &str) -> ApiResult<Arc<crate::curation::CurationIndex>> {
        Err(ApiError::not_found("Curation index not found"))
    }
}

/// A reference field inside an `object[]` (`author.id` of `author: object[]`): the array's name and the member's.
/// Its helper holds an `[object index, sequence id]` pair per object with the member (as
/// `populate_reference_helper_fields` writes it), and the stored document keeps the objects as written.
pub(crate) fn object_array_member<'f>(field: &'f Field, state: &SchemaState) -> Option<(&'f str, &'f str)> {
    let (parent, member) = field.name.split_once('.')?;
    state.search_field(parent).is_some_and(|p| p.type_ == types::OBJECT_ARRAY).then_some((parent, member))
}

/// The pairs of an object-array reference's helper with the member value each points from, read from the stored
/// document's objects (`object_array_member`): `(pair index, object index, value)`; a pair whose object has no
/// scalar value is left out.
pub(crate) fn object_pair_values(
    doc: &Map<String, Value>,
    helper: &[Value],
    parent: &str,
    member: &str,
) -> Vec<(usize, u64, String)> {
    let objects = doc.get(parent).and_then(Value::as_array);
    helper
        .iter()
        .enumerate()
        .filter_map(|(j, pair)| {
            let i = pair.as_array().filter(|p| p.len() == 2)?[0].as_u64()?;
            let value = match objects?.get(usize::try_from(i).ok()?)?.get(member)? {
                Value::String(s) => s.clone(),
                Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
                _ => return None,
            };
            Some((j, i, value))
        })
        .collect()
}

fn push_ref(doc: &mut Map<String, Value>, helper: &str) {
    match doc.get_mut(REFERENCE_HELPER_FIELDS) {
        Some(Value::Array(a)) => a.push(json!(helper)),
        _ => {
            doc.insert(REFERENCE_HELPER_FIELDS.into(), json!([helper]));
        }
    }
}

fn push_value(doc: &mut Map<String, Value>, helper: &str, v: Value) {
    match doc.get_mut(helper) {
        Some(Value::Array(a)) => a.push(v),
        _ => {
            doc.insert(helper.to_string(), json!([v]));
        }
    }
}

/// v31 `Join::single_value_filter_query` (join.cpp:52): the filter value for one reference value.
pub(crate) fn single_value_filter(
    v: &Value,
    field_name: &str,
    ref_type: &str,
    is_reference_value: bool,
) -> Result<String, ApiError> {
    if v.is_null() {
        return Err(ApiError::new(422, format!("Field `{field_name}` cannot have `null` value.")));
    }
    if let (Value::String(s), types::STRING) = (v, ref_type) {
        if s.is_empty() {
            return Err(ApiError::bad_request(format!("Error with field `{field_name}`: Value cannot be empty.")));
        }
        let b = s.as_bytes();
        let (mut has_tick, mut special, mut in_tick) = (false, false, false);
        for i in 0..b.len() {
            let c = b[i];
            if c == b'`' {
                in_tick = !in_tick;
                has_tick = true;
            } else if !in_tick
                && (c == b'('
                    || c == b')'
                    || (c == b'&' && b.get(i + 1) == Some(&b'&'))
                    || (c == b'|' && b.get(i + 1) == Some(&b'|')))
            {
                special = true;
                if has_tick {
                    break;
                }
            }
        }
        if has_tick && special {
            return Err(ApiError::bad_request(format!("Filter value `{s}` cannot be parsed.")));
        }
        return Ok(if has_tick { s.clone() } else { format!("`{s}`") });
    }
    if let Some(i) = v.as_i64().filter(|_| v.is_i64() || v.is_u64())
        && (ref_type == types::INT64 || (ref_type == types::INT32 && i32::try_from(i).is_ok()))
    {
        return Ok(i.to_string());
    }
    if is_reference_value {
        return Err(ApiError::bad_request(format!("Field `{field_name}` must have `{ref_type}` value.")));
    }
    if v.is_f64() && ref_type == types::FLOAT {
        return Ok(format!("{:.6}", v.as_f64().unwrap_or(0.0) as f32));
    }
    Err(ApiError::bad_request(format!(
        "Expected field `{field_name}` to have any of {{`int32`, `int64`, `float`, `string`}} types."
    )))
}

/// v31 `Join::populate_reference_helper_fields` (join.cpp:110).
pub fn populate_reference_helper_fields(
    doc: &mut Map<String, Value>,
    state: &SchemaState,
    peers: &dyn Peers,
    is_update: bool,
) -> ApiResult<()> {
    let flat: Vec<String> = doc
        .get(".flat")
        .and_then(Value::as_array)
        .map_or_default(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
    for field_name in &state.reference_fields {
        let helper = format!("{field_name}{REFERENCE_HELPER_FIELD_SUFFIX}");
        let Some(field) = state.search_field(field_name).cloned() else {
            return Err(ApiError::bad_request(format!("Could not find `{field_name}` in the schema.")));
        };
        let is_required = !is_update && !field.optional;
        let present = doc.contains_key(field_name);
        if is_required && !present {
            return Err(ApiError::bad_request(format!(
                "Missing the required reference field `{field_name}` in the document."
            )));
        } else if !present {
            if is_update {
                push_ref(doc, &helper);
            }
            continue;
        }
        let (ref_coll_name, ref_field_name) = field.reference.split_once('.').unwrap_or((&field.reference, ""));
        if is_update
            && doc.contains_key(&helper)
            && (!doc[field_name].is_array()
                || doc[field_name].as_array().map(Vec::len) == doc[&helper].as_array().map(Vec::len))
        {
            push_ref(doc, &helper);
            continue;
        }
        let Some(ref_coll) = peers.collection(ref_coll_name) else {
            if field.is_async_reference {
                push_ref(doc, &helper);
                if let Some((parent, member)) = object_array_member(&field, state).filter(|_| flat.contains(field_name))
                {
                    // Not in v31 (bare sentinels): a pair per object with the member, as when the collection exists.
                    let objects = doc.get(parent).and_then(Value::as_array).map_or(0, Vec::len);
                    let pairs: Vec<Value> = (0..objects)
                        .filter(|&i| doc[parent][i].get(member).is_some_and(|v| !v.is_null()))
                        .map(|i| json!([i, SENTINEL]))
                        .collect();
                    doc.insert(helper.clone(), Value::Array(pairs));
                } else if let Some(a) = doc[field_name].as_array() {
                    let n = a.len();
                    doc.insert(helper.clone(), json!(vec![SENTINEL; n]));
                } else {
                    doc.insert(helper.clone(), json!(SENTINEL));
                }
                continue;
            }
            return Err(ApiError::bad_request(format!("Referenced collection `{ref_coll_name}` not found.")));
        };
        let is_object_reference_field = flat.iter().any(|f| f == field_name);
        let mut is_object_array = false;
        if is_object_reference_field {
            let tokens = ts_schema::split_trimmed(field_name, '.');
            let Some(obj) = state.search_field(&tokens[0]) else {
                return Err(ApiError::bad_request(format!(
                    "Could not find `{}` object/object[] field in the schema.",
                    tokens[0]
                )));
            };
            is_object_array = obj.is_array();
        }
        if ref_field_name == "id" {
            reference_ids(doc, &field, &helper, &ref_coll, is_object_array, is_update)?;
            continue;
        }
        let ref_state = ref_coll.state();
        let Some(ref_field) = ref_state.search_field(ref_field_name).cloned() else {
            return Err(ApiError::bad_request(format!(
                "Referenced field `{ref_field_name}` not found in the collection `{ref_coll_name}`."
            )));
        };
        if !ref_field.index {
            return Err(ApiError::bad_request(format!(
                "Referenced field `{ref_field_name}` in the collection `{ref_coll_name}` must be indexed."
            )));
        }
        let ref_type = if ref_field.is_string() {
            types::STRING
        } else if ref_field.is_int32() {
            types::INT32
        } else if ref_field.is_int64() {
            types::INT64
        } else {
            return Err(ApiError::bad_request(format!(
                "Cannot add a reference to `{ref_coll_name}.{ref_field_name}` of type `{}`.",
                ref_field.type_
            )));
        };
        let lookup =
            |filter_query: &str| -> ApiResult<RoaringBitmap> { ref_coll.filter_ids(filter_query, peers, true) };
        let not_found_msg = |q: &str, count: u64| {
            if count < 1 {
                format!("Reference document having `{q}` not found in the collection `{ref_coll_name}`.")
            } else {
                format!("Multiple documents having `{q}` found in the collection `{ref_coll_name}`.")
            }
        };
        if is_object_array {
            if !doc[field_name].is_array() {
                return Err(ApiError::bad_request(format!("Expected `{field_name}` to be an array.")));
            }
            doc.insert(helper.clone(), json!([]));
            push_ref(doc, &helper);
            let keys = ts_schema::split_trimmed(field_name, '.');
            let objects = doc.get(&keys[0]).and_then(Value::as_array).cloned().unwrap_or_default();
            for (i, obj) in objects.iter().enumerate() {
                let member = obj.get(&keys[1]);
                if field.optional && member.is_none() {
                    continue;
                } else if member.is_none() {
                    return Err(ApiError::bad_request(format!("Object at index `{i}` is missing `{field_name}`.")));
                }
                let mut q = format!("{ref_field_name}:= ");
                match single_value_filter(member.expect("present"), field_name, ref_type, true) {
                    Ok(v) => q.push_str(&v),
                    Err(e) if field.optional && e.code == 422 => continue,
                    Err(e) => return Err(ApiError::bad_request(e.message)),
                }
                let ids = lookup(&q)?;
                if ids.is_empty() && field.is_async_reference {
                    push_value(doc, &helper, json!([i, SENTINEL]));
                } else if ids.len() != 1 {
                    return Err(ApiError::bad_request(not_found_msg(&q, ids.len())));
                } else {
                    push_value(doc, &helper, json!([i, ids.min().expect("one")]));
                }
            }
            continue;
        }
        let mut filter_values = Vec::new();
        if field.is_array() {
            if doc[field_name].is_null() {
                doc.insert(helper.clone(), json!([]));
                push_ref(doc, &helper);
                continue;
            }
            let Some(items) = doc[field_name].as_array().cloned() else {
                return Err(ApiError::bad_request(format!("Expected `{field_name}` to be an array.")));
            };
            for v in &items {
                filter_values.push(single_value_filter(v, field_name, ref_type, true)?);
            }
            doc.insert(helper.clone(), json!([]));
            push_ref(doc, &helper);
            if filter_values.is_empty() {
                continue;
            }
        } else {
            match single_value_filter(&doc[field_name], field_name, ref_type, true) {
                Ok(v) => filter_values.push(v),
                Err(e) if field.optional && e.code == 422 => {
                    if is_update {
                        doc.insert(helper.clone(), Value::Null);
                    }
                    continue;
                }
                Err(e) => return Err(ApiError::bad_request(e.message)),
            }
            push_ref(doc, &helper);
        }
        for fv in filter_values {
            let q = format!("{ref_field_name}{}{fv}", if field.is_string() { ":= " } else { ": " });
            let ids = lookup(&q)?;
            if ids.is_empty() && field.is_async_reference {
                if field.is_array() {
                    push_value(doc, &helper, json!(SENTINEL));
                } else {
                    doc.insert(helper.clone(), json!(SENTINEL));
                }
            } else if ids.len() != 1 {
                return Err(ApiError::bad_request(not_found_msg(&q, ids.len())));
            } else {
                let id = ids.min().expect("one");
                if field.is_array() {
                    push_value(doc, &helper, json!(id));
                } else {
                    doc.insert(helper.clone(), json!(id));
                }
            }
        }
    }
    Ok(())
}

/// v31 `populate_reference_helper_fields` for a reference to `id` (join.cpp:194): each value is a document id
/// of `ref_coll`, its sequence id goes to the helper field.
fn reference_ids(
    doc: &mut Map<String, Value>,
    field: &Field,
    helper: &str,
    ref_coll: &Collection,
    is_object_array: bool,
    is_update: bool,
) -> ApiResult<()> {
    let field_name = &field.name;
    let type_error = || ApiError::bad_request(format!("Field `{field_name}` must have string value."));
    let ref_name = ref_coll.name();
    // The sequence id of the referenced document; None = not there yet under an async reference.
    let seq_of = |id: &str| -> ApiResult<Option<u32>> {
        match ref_coll.doc_id_to_seq_id(id)? {
            Some(seq) => Ok(Some(seq)),
            None if field.is_async_reference => Ok(None),
            None => Err(ApiError::bad_request(format!(
                "Referenced document having `id: {id}` not found in the collection `{ref_name}`."
            ))),
        }
    };
    let sentinel_or = |seq: Option<u32>| seq.map_or_else(|| json!(SENTINEL), |s| json!(s));
    if is_object_array {
        if !doc[field_name].is_array() {
            return Err(ApiError::bad_request(format!("Expected `{field_name}` to be an array.")));
        }
        doc.insert(helper.to_string(), json!([]));
        push_ref(doc, helper);
        let keys = ts_schema::split_trimmed(field_name, '.');
        let objects = doc.get(&keys[0]).and_then(Value::as_array).cloned().unwrap_or_default();
        for (i, obj) in objects.iter().enumerate() {
            match obj.get(&keys[1]) {
                // A null like a missing value (v31 refused it on update: typesense#2852).
                None | Some(Value::Null) if field.optional => continue,
                None => return Err(ApiError::bad_request(format!("Object at index `{i}` is missing `{field_name}`."))),
                Some(Value::String(id)) => {
                    let seq = seq_of(id)?;
                    push_value(doc, helper, json!([i, sentinel_or(seq)]));
                }
                Some(_) => return Err(type_error()),
            }
        }
    } else if let Some(items) = doc[field_name].as_array().cloned() {
        doc.insert(helper.to_string(), json!([]));
        push_ref(doc, helper);
        for item in &items {
            match item {
                Value::Null if field.optional => continue,
                Value::String(id) => {
                    let seq = seq_of(id)?;
                    push_value(doc, helper, sentinel_or(seq));
                }
                _ => return Err(type_error()),
            }
        }
    } else if let Some(id) = doc[field_name].as_str().map(str::to_string) {
        push_ref(doc, helper);
        let seq = seq_of(&id)?;
        doc.insert(helper.to_string(), sentinel_or(seq));
    } else if field.optional && doc[field_name].is_null() {
        // The helper goes with the reference field.
        if is_update {
            doc.insert(helper.to_string(), Value::Null);
        }
    } else {
        return Err(type_error());
    }
    Ok(())
}

/// A reference to a collection: the referencing collection, its reference field, the referenced field.
pub struct Link {
    pub coll: Arc<Collection>,
    pub field: Field,
    pub ref_field: String,
}

/// v31 `referenced_in` of collection `name` (collection_manager.cpp:337, sync and async references): every
/// reference field of the server that points at it, by collection then field name.
pub fn referencing_fields(name: &str, peers: &dyn Peers) -> Vec<Link> {
    let mut links = Vec::new();
    for c in peers.collections() {
        let cs = c.state();
        for f in &cs.search_fields {
            if let Some((coll, ref_field)) = f.reference.split_once('.')
                && (coll == name || peers.resolve(coll) == name)
            {
                links.push(Link { coll: c.clone(), field: f.clone(), ref_field: ref_field.to_string() });
            }
        }
    }
    links.sort_by(|a, b| a.coll.name().cmp(&b.coll.name()).then_with(|| a.field.name.cmp(&b.field.name)));
    links
}

/// v31 `Collection::cascade_remove` + `cascade_remove_helper` (collection.cpp:10808): the documents of
/// `removed` (sequence id, stored document) are leaving a collection whose references are `links`; each
/// referencing collection updates or removes its documents that point at them, and what it removes cascades
/// on to the collections that reference it.
pub fn cascade_remove(
    links: &[Link],
    removed: &[(u32, Map<String, Value>)],
    remove_from_store: bool,
    peers: &dyn Peers,
) {
    if removed.is_empty() {
        return;
    }
    for l in links {
        let nested = l.coll.cascade_remove_refs(removed, &l.field, &l.ref_field, remove_from_store, peers);
        if !nested.is_empty() {
            cascade_remove(&referencing_fields(&l.coll.name(), peers), &nested, remove_from_store, peers);
        }
    }
}

/// The documents `seq_id` references through the reference field `f`, in the document's order (sentinels
/// left out); None when the index has no helper column for it.
pub fn doc_refs(ix: &ts_index::Index, f: &Field, seq_id: u32) -> Option<Vec<u32>> {
    let helper = format!("{}{}", f.name, ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX);
    let m = ix.reference.get(&helper)?;
    Some(m.get(seq_id).iter().filter(|x| **x >= 0 && (**x as u64) < SENTINEL).map(|x| *x as u32).collect())
}

/// The reference field a join names after its collection (`$people.editor_id(...)`; not when a collection is named
/// so). Not in v31 (typesense#3034): with two reference fields to one collection, v31 always joins through the first
/// in its field order and the other relationship cannot be reached.
pub fn join_field<'a>(name: &'a str, peers: &dyn Peers) -> Option<&'a str> {
    if peers.collection_exact(name).is_some() {
        return None;
    }
    let (coll, field) = name.rsplit_once('.')?;
    (!coll.is_empty() && !field.is_empty() && peers.collection_exact(coll).is_some()).then_some(field)
}

/// `name` with the join's reference field (`coll.field`), for a lookup in the other direction.
pub fn with_join_field(name: &str, field: Option<&str>) -> String {
    match field {
        Some(f) => format!("{name}.{f}"),
        None => name.to_string(),
    }
}

/// The field of `state` that references `ref_coll`, if any (v31 `Collection::references`): the first in v31's order,
/// or the one named by `ref_coll` as `coll.field` ([`join_field`]). A reference through an alias references the
/// alias's target (v31 resolves it, collection_manager.cpp `resolve_symlink`).
pub fn reference_field_to(state: &SchemaState, ref_coll: &str, peers: &dyn Peers) -> Option<Field> {
    let field = join_field(ref_coll, peers);
    let coll = field.map_or(ref_coll, |f| &ref_coll[..ref_coll.len() - f.len() - 1]);
    let want = peers.resolve(coll);
    state
        .reference_fields
        .iter()
        .filter_map(|n| state.search_field(n))
        .filter(|f| field.is_none_or(|q| f.name == q))
        .find(|f| f.reference.split_once('.').is_some_and(|(c, _)| c == coll || peers.resolve(c) == want))
        .cloned()
}
