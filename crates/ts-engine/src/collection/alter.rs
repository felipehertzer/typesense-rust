//! Schema alter (`PATCH /collections/:c` with `fields`): v31 `Collection::alter` (collection.cpp:7620),
//! `validate_alter_payload` (:7834) and `batch_alter_data` (:7354).
//!
//! The payload is checked against the schema and then against every stored document (with the new schema, as
//! v31 does: a field added as required must be in every document, a type change must coerce every value).
//! Then dropped fields leave the index, added and re-added fields are indexed from the stored documents, and
//! the collection meta is written. Writes to the collection wait meanwhile (its writer lock), as they wait
//! behind v31's alter.

use super::*;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use ts_schema::collection::hide_credential;
use ts_schema::field::{REFERENCE_HELPER_FIELD_SUFFIX, REFERENCE_HELPER_FIELDS, types};
use ts_schema::parse::{SchemaContext, json_field_to_field, validate_and_init_embed_field};

const FIELDS_ERR: &str =
    "The `fields` value should be an array of objects containing the field `name` and other properties.";
/// v31 `index_batch_size` in `batch_alter_data`.
const ALTER_BATCH_SIZE: usize = 1000;

/// v31 `is_dynamic_alter_type` (collection.cpp:44).
fn is_dynamic_alter_type(f: &Field) -> bool {
    f.is_dynamic() || f.is_auto() || f.is_string_star()
}

/// v31 `is_allowed_alter_type_transition` (collection.cpp:48): the same type, or an int32 widened to int64.
fn is_allowed_alter_type_transition(from: &str, to: &str) -> bool {
    from == to
        || (from == types::INT32 && to == types::INT64)
        || (from == types::INT32_ARRAY && to == types::INT64_ARRAY)
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError::bad_request(msg)
}

/// v31 `Collection::ALTER_STATUS_MSG_COUNT`: the outcomes kept.
const ALTER_STATUS_MSG_COUNT: usize = 5;

/// An alter in progress and the last outcomes (v31 `alter_in_progress`, `validated_docs`, `altered_docs`,
/// `alter_history`).
#[derive(Default)]
pub(super) struct AlterStatus {
    in_progress: bool,
    validated_docs: u64,
    altered_docs: u64,
    history: std::collections::VecDeque<Value>,
}

/// What `plan_alter` decided (and `check_documents` added).
#[derive(Default)]
struct AlterPlan {
    additions: Vec<Field>,
    /// Fields dropped and added back in the same payload (and fields a new dynamic or fallback type finds in the
    /// stored documents): indexed after the drops.
    reindex: Vec<Field>,
    deletions: Vec<Field>,
    /// Embedding fields whose `api_key` changes.
    updates: Vec<Field>,
    /// `.*` given in this payload.
    fallback_field_type: String,
}

/// What a stored document is checked against before an alter (`Collection::check_stored`).
struct DocCheck<'a> {
    /// The collection's state (its `store: false` values).
    state: &'a SchemaState,
    /// The schema the documents' new fields are detected against.
    check_state: &'a SchemaState,
    detect: bool,
    updated: &'a [Field],
    embedding: &'a [&'a Field],
    plan: &'a AlterPlan,
    default_sorting_field: &'a str,
    peers: &'a dyn Peers,
}

enum Checked {
    Fits,
    Error(ApiError),
    /// The document as detected, and the fields it brings (some may already be known).
    NewFields(Map<String, Value>, Vec<Field>),
}

/// Why `check_and_build` stopped: a stored document does not fit the new schema, one brings a field of its own, or
/// one could not be indexed.
enum Stop {
    Unfit(ApiError),
    Detected,
    Data(ApiError),
}

/// What the stored documents are checked against (`plan_alter`): the schema after the alter.
struct AlterChecks {
    /// The search fields after the alter.
    updated: Vec<Field>,
    updated_embedding: Vec<String>,
    /// The dynamic fields the payload adds.
    new_dynamic: Vec<Field>,
    /// Whether a document can bring fields of its own (`.*`, a new dynamic, nested or reference field): each one
    /// that does changes the schema the documents after it are checked against.
    detect: bool,
}

/// `fields` without the one named `name`; returns whether it was there.
fn remove_named(fields: &mut Vec<Field>, name: &str) -> bool {
    let n = fields.len();
    fields.retain(|f| f.name != name);
    fields.len() != n
}

/// v31 `htrie_map::operator[]` / `emplace`: replace or append. A dynamic definition and a concrete field of the
/// same name are two entries (a schema written before typesense#2653 was fixed lists a resolved `auto` field twice).
fn put(fields: &mut Vec<Field>, f: &Field, replace: bool) {
    match fields.iter_mut().find(|x| x.name == f.name && x.is_dynamic() == f.is_dynamic()) {
        Some(x) if replace => *x = f.clone(),
        Some(_) => {}
        None => fields.push(f.clone()),
    }
}

/// The fields of an alter made in one pass: a field dropped and added back leaves its place and goes last, as
/// v31's two passes leave it (the drop takes it out of `fields`, the addition appends it).
fn put_altered(fields: &mut Vec<Field>, alter_fields: &[Field], del_fields: &[Field]) {
    for d in del_fields.iter().filter(|d| alter_fields.iter().any(|a| a.name == d.name)) {
        remove_named(fields, &d.name);
    }
    for f in alter_fields {
        put(fields, f, true);
    }
}

impl Collection {
    /// v31 `Collection::alter`: validates `payload` (`{"fields": [...]}`) and applies it. `payload` comes back as
    /// v31 answers it (drops first, `num_dim` of new embedding fields filled in, credentials hidden).
    pub fn alter(&self, payload: &mut Value, ctx: &dyn SchemaContext, peers: &dyn Peers) -> ApiResult<()> {
        let _w = self.write_lock.lock().expect("write lock");
        self.alter_status.lock().expect("alter status").in_progress = true;
        let r = self.alter_locked(payload, ctx, peers);
        let mut st = self.alter_status.lock().expect("alter status");
        if st.history.len() == ALTER_STATUS_MSG_COUNT {
            st.history.pop_front();
        }
        let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let mut entry = json!({"timestamp": timestamp.to_string(), "success": r.is_ok()});
        if let Err((e, msg)) = &r {
            entry["message"] = json!(msg);
            let _ = e;
        }
        st.history.push_back(entry);
        st.in_progress = false;
        st.validated_docs = 0;
        st.altered_docs = 0;
        r.map_err(|(e, _)| e)
    }

    /// v31 `get_alter_in_progress` (core_api.cpp:88): an alter of this collection is running.
    pub fn alter_in_progress(&self) -> bool {
        self.alter_status.lock().expect("alter status").in_progress
    }

    /// v31 `Collection::get_alter_schema_status` (collection.cpp:9587).
    pub fn get_alter_schema_status(&self) -> ApiResult<Value> {
        let st = self.alter_status.lock().expect("alter status");
        if !st.in_progress {
            return Err(bad("No active alter operation running."));
        }
        Ok(json!({
            "collection": self.name(),
            "validated_docs": st.validated_docs,
            "altered_docs": st.altered_docs,
            "alter_history": st.history.iter().rev().cloned().collect::<Vec<_>>(),
        }))
    }

    /// The alter under the writer lock; an error comes with the message v31 keeps in the alter history.
    fn alter_locked(
        &self,
        payload: &mut Value,
        ctx: &dyn SchemaContext,
        peers: &dyn Peers,
    ) -> Result<(), (ApiError, String)> {
        let state = self.state();
        let unfit = |e: ApiError| (e.clone(), format!("Alter failed validation: {}", e.message));
        let data_err = |e: ApiError| (e.clone(), format!("Alter failed during alter data: {}", e.message));
        let (mut plan, checks) = self.plan_alter(payload, &state, ctx).map_err(unfit)?;
        Self::check_altered_schema(&state, &plan).map_err(unfit)?;
        let added: Vec<Field> = plan.additions.iter().chain(&plan.reindex).cloned().collect();
        // An alter built on the side: the documents checked and the new indexes built in one pass, unless a document
        // brings a field of its own (it changes the schema the documents after it are checked against, and what is
        // built): then the documents are checked again from the first, and the alter goes as before.
        let one_pass = if self.alters_on_the_side(&added, &plan.deletions) {
            let future = self.altered_state(&added, &plan.deletions);
            let indexable = resolved(&future, &added);
            match self.check_and_build(&plan, &checks, &state, &future, &indexable, peers) {
                Ok(built) => Some(built),
                Err(Stop::Unfit(e)) => return Err(unfit(e)),
                Err(Stop::Data(e)) => return Err(data_err(e)),
                Err(Stop::Detected) => {
                    let mut st = self.alter_status.lock().expect("alter status");
                    st.validated_docs = 0;
                    st.altered_docs = 0;
                    None
                }
            }
        } else {
            None
        };
        let built = match one_pass {
            Some(built) => Some(built),
            None => {
                self.check_documents(&mut plan, checks, &state, peers).map_err(unfit)?;
                // With the fields the documents brought.
                Self::check_altered_schema(&state, &plan).map_err(unfit)?;
                None
            }
        };
        if !plan.fallback_field_type.is_empty() && !state.schema.fallback_field_type.is_empty() {
            return Err((
                bad("The schema already contains a `.*` field."),
                "Alter failed: schema already contains a `.*` field.".into(),
            ));
        }
        if !plan.fallback_field_type.is_empty() {
            self.state_mut().schema.fallback_field_type.clone_from(&plan.fallback_field_type);
        }
        let added: Vec<Field> = plan.additions.iter().chain(&plan.reindex).cloned().collect();
        let mut released: Vec<String> = Vec::new();
        let passes = if let Some(built) = built {
            self.apply_on_the_side(&added, &plan.deletions, built, &mut released)
        } else if self.alters_on_the_side(&added, &plan.deletions) {
            // One pass: a field dropped and added back (a new `stem`, `token_separators`, …) changes at once; in two
            // passes it was missing from the schema between them, and a search on it answered 404.
            self.batch_alter_data(&added, &plan.deletions, peers, &mut released)
        } else {
            self.batch_alter_data(&plan.additions, &plan.deletions, peers, &mut released).and_then(|()| {
                if plan.reindex.is_empty() {
                    Ok(())
                } else {
                    self.batch_alter_data(&plan.reindex, &[], peers, &mut released)
                }
            })
        };
        // v31 (collection.cpp:9324): a dropped embedding field's model is unloaded when nothing uses it, once every
        // pass ran: an embedding field dropped and added back in one change keeps its model (typesense#3104; the
        // drop's pass unloaded the model the field added back had just loaded, and it answered "Text embedder was
        // not found.").
        for m in released {
            peers.embedding_model_released(&m);
        }
        passes.map_err(data_err)?;
        for f in &plan.updates {
            self.update_apikey(&f.embed["model_config"], &f.name, peers).map_err(|e| (e.clone(), e.message))?;
        }
        for field_json in payload["fields"].as_array_mut().into_iter().flatten() {
            // v31 reads `field_json[fields::embed]` with `operator[]`, which adds `"embed": null` to a field
            // without one (collection.cpp:7704).
            if let Some(o) = field_json.as_object_mut() {
                o.entry("embed").or_insert(Value::Null);
            }
            if let Some(mc) = field_json.get_mut("embed").and_then(|e| e.get_mut("model_config")) {
                for key in ["api_key", "access_token", "refresh_token", "client_id", "client_secret", "project_id"] {
                    hide_credential(mc, key);
                }
                if let Some(sa) = mc.get_mut("service_account").filter(|v| v.is_object()) {
                    hide_credential(sa, "private_key");
                    hide_credential(sa, "client_email");
                }
            }
        }
        Ok(())
    }

    /// v31 `Collection::update_apikey` (collection.cpp:7135): a new `api_key` for an embedding field's model.
    /// The model's embedder takes the new key first (v31 `update_remote_model_apikey`).
    fn update_apikey(&self, model_config: &Value, field_name: &str, peers: &dyn Peers) -> ApiResult<()> {
        let mut st = self.state_mut();
        let Some(f) = st.schema.fields.iter_mut().find(|f| f.name == field_name) else {
            return Ok(());
        };
        let num_dim = f.num_dim;
        let current = &mut f.embed["model_config"];
        if current.get("model_name").is_none() || current.get("model_name") != model_config.get("model_name") {
            return Err(bad("`model_name` mismatch for api_key updation."));
        }
        let Some(old_key) = current.get("api_key").cloned() else {
            return Err(bad("Invalid model for api_key updation."));
        };
        let api_key = model_config.get("api_key").cloned().unwrap_or(Value::Null);
        if old_key == api_key {
            return Err(bad("trying to update with same api_key."));
        }
        peers.update_remote_api_key(current, api_key.as_str().unwrap_or_default(), num_dim)?;
        current["api_key"] = api_key;
        st.rebuild();
        let meta = st.schema.meta_json(st.schema.fields_meta_json());
        self.store
            .insert(keys::meta_key(&st.schema.name), ts_json::to_string(&meta))
            .map_err(|_| ApiError::new(500, "Could not persist collection meta to store."))?;
        Ok(())
    }

    /// v31 `Collection::validate_alter_payload` (collection.cpp:7834), its first part: the payload against the
    /// schema, and what the stored documents are then checked against (`check_documents`, or `check_and_build`).
    fn plan_alter(
        &self,
        changes: &mut Value,
        state: &SchemaState,
        ctx: &dyn SchemaContext,
    ) -> ApiResult<(AlterPlan, AlterChecks)> {
        let Some(obj) = changes.as_object_mut() else { return Err(bad("Bad JSON.")) };
        if obj.len() != 1 {
            return Err(bad("Only `fields` and `metadata` can be updated at the moment."));
        }
        let Some(Value::Array(items)) = obj.get_mut("fields") else { return Err(bad(FIELDS_ERR)) };
        if items.is_empty() {
            return Err(bad(FIELDS_ERR));
        }
        // Drops first, for a drop and an add of the same field (v31 `std::sort`; stable here).
        items.sort_by_key(|v| v.get("drop").is_none());

        let enable_nested = state.schema.enable_nested_fields;
        let mut plan = AlterPlan::default();
        let mut updated: Vec<Field> = state.search_fields.clone();
        let mut updated_nested: Vec<Field> = state.nested_fields.clone();
        let mut updated_embedding: Vec<String> = state.embedding_fields.clone();
        let mut updated_refs: Vec<String> = state.reference_fields.clone();
        let mut num_auto_detect_fields = 0usize;
        let mut diff_fields: Vec<Field> = Vec::new();

        // The fields dropped (a field can be dropped and added back in one payload).
        let mut delete_names: BTreeSet<String> = BTreeSet::new();
        for item in items.iter() {
            let Some(name) = item.as_object().and_then(|o| o.get("name")).and_then(Value::as_str) else {
                return Err(bad(FIELDS_ERR));
            };
            if name == "id" {
                return Err(bad(format!("Field `{name}` cannot be altered.")));
            }
            if item.get("drop").is_none() {
                break;
            }
            delete_names.insert(name.to_string());
            if state.reference_fields.iter().any(|r| r == name) {
                let helper = format!("{name}{REFERENCE_HELPER_FIELD_SUFFIX}");
                if state.search_field(&helper).is_none() {
                    return Err(ApiError::not_found(format!(
                        "Reference helper field not found while altering field `{name}`."
                    )));
                }
                delete_names.insert(helper);
            }
        }

        let mut new_dynamic: Vec<Field> = Vec::new();
        let snapshot: Vec<Value> = items.clone();
        for item in items.iter_mut() {
            let name = item["name"].as_str().unwrap_or("").to_string();
            let found_field = state.search_field(&name).cloned();
            let found_dyn = state.dynamic_fields.iter().find(|(f, _)| f.name == name).cloned();

            if let Some(drop) = item.get("drop") {
                if drop.as_bool() != Some(true) {
                    return Err(bad(format!("Field `{name}` must have a drop value of `true`.")));
                }
                if name == ".*" {
                    plan.deletions.push(Field::new(".*", types::AUTO, false));
                    continue;
                }
                if found_field.is_none() && found_dyn.is_none() {
                    return Err(bad(format!("Field `{name}` is not part of collection schema.")));
                }
                if let Some(f) = &found_field {
                    plan.deletions.push(f.clone());
                    remove_named(&mut updated, &name);
                    remove_named(&mut updated_nested, &name);
                    if !f.reference.is_empty() {
                        updated_refs.retain(|r| *r != name);
                        let helper_name = format!("{name}{REFERENCE_HELPER_FIELD_SUFFIX}");
                        if let Some(helper) = state.search_field(&helper_name) {
                            plan.deletions.push(helper.clone());
                        }
                        remove_named(&mut updated, &helper_name);
                    }
                    if f.embed.get("from").is_some() {
                        updated_embedding.retain(|e| *e != name);
                    }
                    // An object takes its children along.
                    if f.nested && enable_nested {
                        let prefix = format!("{name}.");
                        for child in state.search_fields.iter().filter(|c| c.name.starts_with(&prefix)) {
                            plan.deletions.push(child.clone());
                            remove_named(&mut updated, &child.name);
                            remove_named(&mut updated_nested, &child.name);
                            if !child.reference.is_empty() {
                                updated_refs.retain(|r| *r != child.name);
                            }
                            if child.embed.get("from").is_some() {
                                updated_embedding.retain(|e| *e != child.name);
                            }
                        }
                    }
                }
                // A field of type `auto` or `string*` is in both the search schema and the dynamic fields.
                // The fields the pattern made, not every field its regex matches (typesense#2947).
                if let Some((dyn_field, _)) = &found_dyn {
                    plan.deletions.push(dyn_field.clone());
                    for f in state.search_fields.iter().filter(|f| f.from_dynamic == dyn_field.name) {
                        plan.deletions.push(f.clone());
                        remove_named(&mut updated, &f.name);
                    }
                }
                continue;
            }

            let is_addition = found_field.is_none() && found_dyn.is_none();
            let is_reindex = delete_names.contains(&name);
            if is_addition && is_reindex {
                return Err(bad(format!("Field `{name}` cannot be added and deleted at the same time.")));
            }
            if is_addition || is_reindex {
                json_field_to_field(
                    enable_nested,
                    &mut *item,
                    &mut diff_fields,
                    &mut plan.fallback_field_type,
                    &mut num_auto_detect_fields,
                    &state.schema.name,
                    ctx,
                )?;
                let Some(mut f) = diff_fields.last().cloned() else { continue };
                let n = diff_fields.len();
                let new_field = if f.is_reference_helper && n > 1 { diff_fields[n - 2].clone() } else { f.clone() };
                if !new_field.has_valid_type() {
                    return Err(bad(format!(
                        "Field `{}` has an invalid data type `{}`, see docs for supported data types.",
                        new_field.name, new_field.type_
                    )));
                }
                if is_reindex {
                    let old = found_field
                        .or_else(|| found_dyn.as_ref().map(|(f, _)| f.clone()))
                        .expect("dropped field exists");
                    if !is_dynamic_alter_type(&old)
                        && !is_dynamic_alter_type(&new_field)
                        && !is_allowed_alter_type_transition(&old.type_, &new_field.type_)
                    {
                        return Err(bad(format!(
                            "Field `{name}` cannot be altered from `{}` to `{}`: only widening or same-meaning type changes are allowed.",
                            old.type_, new_field.type_
                        )));
                    }
                }
                // A reference field comes with its helper field: the reference itself is the one before.
                if f.is_reference_helper && n > 1 && !diff_fields[n - 2].reference.is_empty() {
                    put(&mut updated, &new_field, true);
                    if !updated_refs.contains(&new_field.name) {
                        updated_refs.push(new_field.name.clone());
                    }
                    if is_reindex {
                        plan.reindex.push(new_field.clone());
                    } else {
                        plan.additions.push(new_field.clone());
                    }
                }
                if f.is_dynamic() {
                    if !f.is_reference_helper && new_dynamic.iter().any(|d| d.name == f.name) {
                        return Err(bad(format!("There can be only one field named `{}`.", f.name)));
                    }
                    put(&mut new_dynamic, &f, true);
                } else {
                    if !f.is_reference_helper && updated.iter().any(|u| u.name == f.name) {
                        return Err(bad(format!("There can be only one field named `{}`.", f.name)));
                    }
                    put(&mut updated, &f, true);
                }
                if !nl_empty(&f.embed) {
                    validate_and_init_embed_field(&state.search_fields, &mut *item, &snapshot, &mut f, ctx)?;
                    put(&mut updated, &f, true);
                }
                if is_reindex {
                    plan.reindex.push(f.clone());
                } else {
                    plan.additions.push(f.clone());
                }
                if f.embed.get("from").is_some() && !updated_embedding.contains(&f.name) {
                    updated_embedding.push(f.name.clone());
                }
                if f.nested && enable_nested {
                    check_and_add_nested_field(&mut updated_nested, &f);
                    let prefix = format!("{name}.");
                    for child in state.search_fields.iter().filter(|c| c.name.starts_with(&prefix)) {
                        put(&mut updated, child, false);
                        check_and_add_nested_field(&mut updated_nested, child);
                        if child.embed.get("from").is_some() && !updated_embedding.contains(&child.name) {
                            updated_embedding.push(child.name.clone());
                        }
                        if is_reindex {
                            plan.reindex.push(child.clone());
                        } else {
                            plan.additions.push(child.clone());
                        }
                    }
                }
            } else if let Some(existing) = found_field.as_ref().filter(|f| f.embed.get("from").is_some()) {
                // An embedding field: only its model's `api_key` can change.
                let new_embed = &item["embed"];
                let mut has_invalid_changes = existing.embed.get("from") != new_embed.get("from");
                let mut has_changes = has_invalid_changes;
                let existing_mc = &existing.embed["model_config"];
                if let Some(new_mc) = new_embed.get("model_config").and_then(Value::as_object) {
                    for (key, value) in new_mc {
                        if existing_mc.get(key) != Some(value) {
                            has_changes = true;
                            if key != "api_key" {
                                has_invalid_changes = true;
                            }
                            break;
                        }
                    }
                }
                if has_invalid_changes || !has_changes {
                    return Err(bad(format!(
                        "Field `{name}` is already part of the schema: To change this field, drop it first before adding it back to the schema."
                    )));
                }
                let mut f = Field::new(&name, &existing.type_, existing.facet);
                f.embed = new_embed.clone();
                plan.updates.push(f);
            } else {
                return Err(bad(format!(
                    "Field `{name}` is already part of the schema: To change this field, drop it first before adding it back to the schema."
                )));
            }
        }
        if num_auto_detect_fields > 1 {
            return Err(bad("There can be only one field named `.*`."));
        }
        let detect = !plan.fallback_field_type.is_empty()
            || !new_dynamic.is_empty()
            || !updated_nested.is_empty()
            || !updated_refs.is_empty();
        Ok((plan, AlterChecks { updated, updated_embedding, new_dynamic, detect }))
    }

    /// The new schema the documents are checked against (`check_documents`).
    fn check_schema(state: &SchemaState, plan: &AlterPlan, updated: &[Field], new_dynamic: &[Field]) -> SchemaState {
        let mut schema = state.schema.clone();
        schema.fields = updated.iter().chain(new_dynamic.iter()).cloned().collect();
        schema.fallback_field_type.clone_from(&plan.fallback_field_type);
        SchemaState::new(schema)
    }

    /// The second part of v31 `validate_alter_payload`: every stored document must fit the new schema; the fields
    /// the documents bring (`AlterChecks::detect`) join the plan.
    fn check_documents(
        &self,
        plan: &mut AlterPlan,
        checks: AlterChecks,
        state: &SchemaState,
        peers: &dyn Peers,
    ) -> ApiResult<()> {
        let AlterChecks { mut updated, updated_embedding, mut new_dynamic, detect } = checks;
        let mut check_state = Self::check_schema(state, plan, &updated, &new_dynamic);
        // v31 reads, detects and validates the documents one at a time (~1 s for 10k documents); here a chunk at a
        // time on every core, against the same schema, with the first error in document order. A document that
        // brings new fields changes the schema the next ones are checked against, so the rest of its chunk goes
        // one at a time after it, as before.
        const CHUNK: usize = 1024;
        let mut scan = self.store.scan_prefix(keys::seq_id_prefix(self.id));
        let mut chunk = Vec::with_capacity(CHUNK);
        loop {
            chunk.clear();
            for kv in scan.by_ref() {
                // A read error ends the scan, as before.
                let Ok((k, raw)) = kv else { break };
                chunk.push((keys::deserialize_u32(&k[k.len() - 4..]), raw));
                if chunk.len() == CHUNK {
                    break;
                }
            }
            if chunk.is_empty() {
                break;
            }
            let mut from = 0;
            while from < chunk.len() {
                let embedding_refs: Vec<&Field> =
                    updated.iter().filter(|f| updated_embedding.contains(&f.name)).collect();
                let check = DocCheck {
                    state,
                    check_state: &check_state,
                    detect,
                    updated: &updated,
                    embedding: &embedding_refs,
                    plan,
                    default_sorting_field: &state.schema.default_sorting_field,
                    peers,
                };
                // After a document with new fields, the rest of the chunk one at a time.
                let checked: Vec<Checked> = if from == 0 {
                    use rayon::prelude::*;
                    chunk.par_iter().map(|(seq, raw)| self.check_stored(&check, *seq, raw)).collect()
                } else {
                    vec![self.check_stored(&check, chunk[from].0, &chunk[from].1)]
                };
                let first = checked.iter().position(|c| !matches!(c, Checked::Fits)).map(|i| from + i);
                let Some((at, outcome)) = first.map(|i| (i, checked.into_iter().nth(i - from))) else {
                    // Every document checked fits: the chunk, or the one document after a document with new fields.
                    let n = if from == 0 { chunk.len() } else { 1 };
                    self.alter_status.lock().expect("alter status").validated_docs += n as u64;
                    from += n;
                    continue;
                };
                self.alter_status.lock().expect("alter status").validated_docs += (at + 1 - from) as u64;
                let Some(Checked::NewFields(mut doc, new_fields)) = outcome else {
                    return Err(match outcome {
                        Some(Checked::Error(e)) => e,
                        _ => ApiError::new(500, "Alter check lost its result."),
                    });
                };
                for nf in new_fields {
                    if updated.iter().any(|u| u.name == nf.name) {
                        continue;
                    }
                    // A child of an object being dropped (and not added back) is not added back by the documents.
                    if nf.nested
                        && plan.deletions.iter().any(|d| d.name == nf.name)
                        && !plan.reindex.iter().any(|r| r.name == nf.name)
                    {
                        continue;
                    }
                    // typesense#2653: a field declared `auto`/`string*` by this name is replaced by the field the
                    // stored documents resolve it to (v31 kept both).
                    if let Some(pos) =
                        new_dynamic.iter().position(|d| d.name == nf.name && (d.is_auto() || d.is_string_star()))
                    {
                        new_dynamic.remove(pos);
                        plan.reindex.retain(|f| !(f.name == nf.name && f.is_dynamic()));
                        plan.additions.retain(|f| !(f.name == nf.name && f.is_dynamic()));
                    }
                    plan.reindex.push(nf.clone());
                    updated.push(nf);
                }
                check_state = Self::check_schema(state, plan, &updated, &new_dynamic);
                let embedding_refs: Vec<&Field> =
                    updated.iter().filter(|f| updated_embedding.contains(&f.name)).collect();
                let vs = ValidationSchema {
                    fields: &updated,
                    default_sorting_field: &state.schema.default_sorting_field,
                    embedding_fields: &embedding_refs,
                    fallback_field_type: &plan.fallback_field_type,
                };
                if let Err(e) = validator::validate_index_in_memory(
                    &mut doc,
                    &vs,
                    IndexOperation::Create,
                    false,
                    DirtyValues::CoerceOrReject,
                    true,
                ) {
                    return Err(alter_validation_error(e));
                }
                from = at + 1;
            }
        }
        Ok(())
    }

    /// One stored document of `check_documents`: parsed, its new fields detected (`NewFields` when one
    /// would join the schema) and validated against the altered schema.
    fn check_stored(&self, c: &DocCheck<'_>, seq_id: u32, raw: &[u8]) -> Checked {
        let Some(mut doc) = Self::parse_stored(raw) else {
            return Checked::Error(bad_json(raw));
        };
        self.add_unstored(c.state, seq_id, &mut doc);
        self.check_parsed(c, doc)
    }

    /// `check_stored` of a document parsed, with its kept `store: false` values.
    fn check_parsed(&self, c: &DocCheck<'_>, mut doc: Map<String, Value>) -> Checked {
        if c.detect {
            let new_fields = match self.detect_new_fields(c.check_state, &mut doc, DirtyValues::Drop, false, c.peers) {
                Ok(f) => f,
                Err(e) => return Checked::Error(e),
            };
            // The fields the alter would add (the loop in `check_documents` skips the others).
            let known = |nf: &Field| c.updated.iter().any(|u| u.name == nf.name);
            let dropped_child = |nf: &Field| {
                nf.nested
                    && c.plan.deletions.iter().any(|d| d.name == nf.name)
                    && !c.plan.reindex.iter().any(|r| r.name == nf.name)
            };
            let joins = |nf: &Field| !known(nf) && !dropped_child(nf);
            if new_fields.iter().any(joins) {
                return Checked::NewFields(doc, new_fields);
            }
        }
        let vs = ValidationSchema {
            fields: c.updated,
            default_sorting_field: c.default_sorting_field,
            embedding_fields: c.embedding,
            fallback_field_type: &c.plan.fallback_field_type,
        };
        match validator::validate_index_in_memory(
            &mut doc,
            &vs,
            IndexOperation::Create,
            false,
            DirtyValues::CoerceOrReject,
            true,
        ) {
            Ok(()) => Checked::Fits,
            Err(e) => Checked::Error(alter_validation_error(e)),
        }
    }

    /// v31 `Collection::batch_alter_data` (collection.cpp:7354): `alter_fields` join the schema and are indexed
    /// from the stored documents; `del_fields` leave the index and the schema; the meta is written.
    fn batch_alter_data(
        &self,
        alter_fields: &[Field],
        del_fields: &[Field],
        peers: &dyn Peers,
        released: &mut Vec<String>,
    ) -> ApiResult<()> {
        // v31 `add_referenced_ins` (collection_manager.cpp:4349): a collection referenced by the one a new
        // reference field points to is refused.
        let this_name = self.name();
        for f in alter_fields.iter().filter(|f| !f.reference.is_empty()) {
            let target = f.reference.split_once('.').map_or(f.reference.as_str(), |(c, _)| c);
            if let Some(other) = peers.collection(target)
                && let Some(back) = references::reference_field_to(&other.state(), &this_name, peers)
            {
                return Err(bad(format!(
                    "Collections having reference to each other are not allowed. `{this_name}` collection is referenced by `{}` collection's `{}` field.",
                    other.name(),
                    back.name
                )));
            }
        }
        // Plain fields (no reference, embedding or vector field, none an embedding is made from): their new indexes
        // are built on the side, on every core, while searches go on with the old schema and indexes whole; both
        // change at once at the end. (Below, the old field's index went first and the new one filled in a batch at a
        // time on one core: searches on the field saw part of the documents for the whole alter.)
        if self.alters_on_the_side(alter_fields, del_fields) {
            let future = self.altered_state(alter_fields, del_fields);
            let indexable = resolved(&future, alter_fields);
            let built = if indexable.is_empty() { None } else { Some(self.build_fields_index(&future, &indexable)?) };
            return self.apply_on_the_side(alter_fields, del_fields, built, released);
        }
        let mut altered_helpers: BTreeSet<String> = BTreeSet::new();
        // The helpers of dropped reference fields: the schema still holds their fields while the documents are
        // rewritten (they leave it after), so the helpers repopulated from it are taken out again.
        let mut dropped_helpers: BTreeSet<String> = BTreeSet::new();
        {
            let mut st = self.state_mut();
            for f in alter_fields {
                if !f.reference.is_empty() {
                    altered_helpers.insert(format!("{}{REFERENCE_HELPER_FIELD_SUFFIX}", f.name));
                }
                put(&mut st.schema.fields, f, true);
            }
            // A dropped reference field's helper leaves the documents too.
            for f in del_fields.iter().filter(|f| !f.reference.is_empty()) {
                let re_added = alter_fields.iter().any(|a| a.name == f.name && a.reference == f.reference);
                if !re_added {
                    altered_helpers.insert(format!("{}{REFERENCE_HELPER_FIELD_SUFFIX}", f.name));
                    dropped_helpers.insert(format!("{}{REFERENCE_HELPER_FIELD_SUFFIX}", f.name));
                }
            }
            st.rebuild();
        }
        let state = self.state();
        let indexable = resolved(&state, alter_fields);
        // The dropped fields' indexes go first: a field can be dropped and then added back (second pass).
        self.update_index(|ix| {
            for f in del_fields {
                ix.drop_field(f);
            }
            ix.add_fields(&indexable);
        });
        let has_embedding = indexable.iter().any(|f| f.embed.get("from").is_some());
        if !indexable.is_empty() || !altered_helpers.is_empty() {
            let settings = state.index_settings();
            let mut batch: Vec<Record> = Vec::new();
            let mut iter = self.store.scan_prefix(keys::seq_id_prefix(self.id)).peekable();
            while let Some(kv) = iter.next() {
                let Ok((k, raw)) = kv else { break };
                self.alter_status.lock().expect("alter status").altered_docs += 1;
                let seq_id = keys::deserialize_u32(&k[k.len() - 4..]);
                let Some(mut doc) = Self::parse_stored(&raw) else {
                    return Err(bad(format!("Bad JSON in document: {}", String::from_utf8_lossy(&raw))));
                };
                self.add_unstored(&state, seq_id, &mut doc);
                if state.schema.enable_nested_fields {
                    flatten::flatten_doc(&mut doc, &state.nested_fields, &[], true)?;
                }
                for helper in &altered_helpers {
                    doc.remove(helper);
                }
                doc.remove(REFERENCE_HELPER_FIELDS);
                references::populate_reference_helper_fields(&mut doc, &state, peers, true)?;
                if !dropped_helpers.is_empty() {
                    for helper in &dropped_helpers {
                        doc.remove(helper);
                    }
                    let left = match doc.get_mut(REFERENCE_HELPER_FIELDS) {
                        Some(Value::Array(a)) => {
                            a.retain(|h| !h.as_str().is_some_and(|h| dropped_helpers.contains(h)));
                            a.len()
                        }
                        _ => 1,
                    };
                    if left == 0 {
                        doc.remove(REFERENCE_HELPER_FIELDS);
                    }
                }
                batch.push(Record {
                    position: batch.len(),
                    seq_id,
                    doc,
                    old_doc: Map::new(),
                    new_doc: Map::new(),
                    del_doc: Map::new(),
                    points: 0,
                    is_update: false,
                    operation: IndexOperation::Create,
                    dirty_values: DirtyValues::CoerceOrDrop,
                    result: Ok(()),
                    embedding_error: None,
                    new_fields: Vec::new(),
                    replaced: Vec::new(),
                    repair: false,
                });
                let last = iter.peek().is_none();
                if batch.len() == ALTER_BATCH_SIZE || last {
                    self.alter_index_batch(
                        &state,
                        &mut batch,
                        &indexable,
                        has_embedding || !altered_helpers.is_empty(),
                        &settings,
                        peers,
                    )?;
                    batch.clear();
                }
            }
        }
        self.finish_alter(alter_fields, del_fields, released)
    }

    /// The schema the alter leaves (`put_altered`, then the drops not added back, as `finish_alter` leaves it),
    /// checked as its meta write checks it. v31 checks it only there, after the schema and the indexes changed, so a
    /// refused alter stayed applied, unsaved, and every later alter was refused with it (typesense#3140).
    fn check_altered_schema(state: &SchemaState, plan: &AlterPlan) -> ApiResult<()> {
        let added: Vec<Field> = plan.additions.iter().chain(&plan.reindex).cloned().collect();
        let mut fields = state.schema.fields.clone();
        put_altered(&mut fields, &added, &plan.deletions);
        let mut default_sorting_field = state.schema.default_sorting_field.as_str();
        for d in plan.deletions.iter().filter(|d| !added.iter().any(|a| a.name == d.name)) {
            remove_named(&mut fields, &d.name);
            if d.name == default_sorting_field {
                default_sorting_field = "";
            }
        }
        parse::fields_to_json_fields(&fields, default_sorting_field).map(|_| ())
    }

    /// The schema after an alter built on the side (`alters_on_the_side`).
    fn altered_state(&self, alter_fields: &[Field], del_fields: &[Field]) -> SchemaState {
        let mut future = (*self.state()).clone();
        put_altered(&mut future.schema.fields, alter_fields, del_fields);
        future.rebuild();
        future
    }

    /// The end of an alter built on the side: the schema and the indexes change at once (the dropped fields' indexes
    /// out, `built` in), then `finish_alter`.
    fn apply_on_the_side(
        &self,
        alter_fields: &[Field],
        del_fields: &[Field],
        built: Option<ts_index::Index>,
        released: &mut Vec<String>,
    ) -> ApiResult<()> {
        {
            let mut st = self.state_mut();
            put_altered(&mut st.schema.fields, alter_fields, del_fields);
            st.rebuild();
        }
        self.update_index(|ix| {
            for f in del_fields {
                ix.drop_field(f);
            }
            if let Some(b) = built {
                ix.absorb(b);
            }
        });
        self.finish_alter(alter_fields, del_fields, released)
    }

    /// Whether an alter of these fields is built on the side (`batch_alter_data`): no reference, embedding or vector
    /// field among them, no dynamic field (`string*`, `auto`, a pattern: the fields they find come from the documents
    /// as they are reindexed), no object field (nor `.*`), and none dropped that an embedding field is made from
    /// unless it is added back in the same alter as an indexed string. Deviation from v31: v31 drops such a field in a
    /// first pass, which takes it out of the embedding's `embed.from` for every later document, and searches on it
    /// find nothing until the second pass; here the embedding keeps it and the new indexes swap in at once.
    fn alters_on_the_side(&self, alter_fields: &[Field], del_fields: &[Field]) -> bool {
        let state = self.state();
        let embedded_from = |d: &Field| {
            state.schema.fields.iter().any(|ef| {
                ef.embed
                    .get("from")
                    .and_then(Value::as_array)
                    .is_some_and(|from| from.iter().any(|v| v.as_str() == Some(d.name.as_str())))
            })
        };
        let plain = |f: &Field| {
            !(!f.reference.is_empty()
                || f.embed.get("from").is_some()
                || f.is_dynamic()
                || f.is_auto()
                || f.is_object()
                || f.type_ == types::FLOAT_ARRAY && f.num_dim > 0)
                && f.name != ".*"
        };
        let added_back_as_text = |d: &Field| {
            alter_fields.iter().any(|a| {
                a.name == d.name
                    && a.index
                    && (a.type_ == types::STRING || a.type_ == types::STRING_ARRAY)
                    && a.type_ == d.type_
            })
        };
        alter_fields.iter().chain(del_fields).all(plain)
            && !del_fields.iter().any(|d| embedded_from(d) && !added_back_as_text(d))
    }

    /// `check_documents` and `build_fields_index` in one pass over the store, for an alter built on the side: each
    /// document read and parsed once, checked against the new schema as `check_parsed` checks it, and the altered
    /// fields indexed from it as `build_fields_index` indexes them (`Stop::Detected` at a document that brings a field
    /// of its own, before any document after it); the
    /// store read on a thread of its own while the chunk before is checked and indexed on every core (as
    /// `load_index`). Two passes read and parsed 8.9M documents twice: an alter of three text fields took 32 minutes.
    /// The first document that does not fit, in document order, stops it before any indexing error, as when every
    /// document was checked first.
    fn check_and_build(
        &self,
        plan: &AlterPlan,
        checks: &AlterChecks,
        state: &SchemaState,
        future: &SchemaState,
        indexable: &[Field],
        peers: &dyn Peers,
    ) -> Result<Option<ts_index::Index>, Stop> {
        use rayon::prelude::*;
        const CHUNK: usize = 1024;
        let check_state = Self::check_schema(state, plan, &checks.updated, &checks.new_dynamic);
        let embedding_refs: Vec<&Field> =
            checks.updated.iter().filter(|f| checks.updated_embedding.contains(&f.name)).collect();
        let check = DocCheck {
            state,
            check_state: &check_state,
            detect: checks.detect,
            updated: &checks.updated,
            embedding: &embedding_refs,
            plan,
            default_sorting_field: &state.schema.default_sorting_field,
            peers,
        };
        let settings = future.index_settings();
        let future_embedding: Vec<&Field> =
            future.search_fields.iter().filter(|f| future.embedding_fields.contains(&f.name)).collect();
        let vs = ValidationSchema {
            fields: &future.search_fields_trie_order,
            default_sorting_field: &future.schema.default_sorting_field,
            embedding_fields: &future_embedding,
            fallback_field_type: &future.schema.fallback_field_type,
        };
        enum Doc {
            Fits,
            Index(ts_index::LoadDoc),
            Unfit(ApiError),
            Detected,
            Data(ApiError),
        }
        let mut load = (!indexable.is_empty()).then(|| ts_index::BulkLoad::new(indexable, None));
        // The indexing's first error: the alter's unless a document after it does not fit.
        let mut data_error: Option<ApiError> = None;
        std::thread::scope(|scope| -> Result<(), Stop> {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<(u32, Box<[u8]>)>>(2);
            let store = &self.store;
            let prefix = keys::seq_id_prefix(self.id);
            std::thread::Builder::new()
                .name("alter-scan".into())
                .spawn_scoped(scope, move || {
                    let mut chunk = Vec::with_capacity(CHUNK);
                    for kv in store.scan_prefix(prefix) {
                        // A read error ends the scan, as before.
                        let Ok((k, raw)) = kv else { break };
                        chunk.push((keys::deserialize_u32(&k[k.len() - 4..]), raw));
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
                .expect("alter-scan thread");
            for chunk in rx {
                let building = load.is_some() && data_error.is_none();
                let docs: Vec<Doc> = chunk
                    .par_iter()
                    .map(|(seq_id, raw)| {
                        let Some(mut doc) = Self::parse_stored(raw) else { return Doc::Unfit(bad_json(raw)) };
                        self.add_unstored(state, *seq_id, &mut doc);
                        let checked = if building { doc.clone() } else { std::mem::take(&mut doc) };
                        match self.check_parsed(&check, checked) {
                            Checked::Fits => {}
                            Checked::Error(e) => return Doc::Unfit(e),
                            Checked::NewFields(..) => return Doc::Detected,
                        }
                        if !building {
                            return Doc::Fits;
                        }
                        if future.schema.enable_nested_fields
                            && let Err(e) = flatten::flatten_doc(&mut doc, &future.nested_fields, &[], true)
                        {
                            return Doc::Data(e);
                        }
                        // A document that fails is left out of the new indexes, as `build_fields_index` leaves it.
                        if validator::validate_index_in_memory(
                            &mut doc,
                            &vs,
                            IndexOperation::Create,
                            false,
                            DirtyValues::CoerceOrDrop,
                            true,
                        )
                        .is_err()
                        {
                            return Doc::Fits;
                        }
                        let a = ts_index::Index::analyze_insert(&doc, indexable, &settings.as_ref());
                        Doc::Index((*seq_id, doc, 0, a))
                    })
                    .collect();
                drop(chunk);
                let n = docs.len();
                let mut kept = Vec::with_capacity(n);
                for (i, d) in docs.into_iter().enumerate() {
                    match d {
                        Doc::Unfit(e) => {
                            self.alter_status.lock().expect("alter status").validated_docs += (i + 1) as u64;
                            return Err(Stop::Unfit(e));
                        }
                        Doc::Detected => return Err(Stop::Detected),
                        Doc::Data(e) => {
                            data_error.get_or_insert(e);
                        }
                        Doc::Index(d) if data_error.is_none() => kept.push(d),
                        Doc::Index(_) | Doc::Fits => {}
                    }
                }
                {
                    let mut st = self.alter_status.lock().expect("alter status");
                    st.validated_docs += n as u64;
                    if building {
                        st.altered_docs += n as u64;
                    }
                }
                if data_error.is_some() {
                    load = None;
                } else if let Some(l) = load.as_mut() {
                    l.add(kept);
                }
            }
            Ok(())
        })?;
        match data_error {
            Some(e) => Err(Stop::Data(e)),
            None => Ok(load.map(ts_index::BulkLoad::finish)),
        }
    }

    /// The indexes of `fields` alone, built from the stored documents as the alter's batches index them (each
    /// document flattened and validated against the new schema `state`, one that fails left out), with the load's
    /// `BulkLoad` on every core.
    fn build_fields_index(&self, state: &SchemaState, fields: &[Field]) -> ApiResult<ts_index::Index> {
        use rayon::prelude::*;
        const CHUNK: usize = 1024;
        let settings = state.index_settings();
        let embedding_refs: Vec<&Field> =
            state.search_fields.iter().filter(|f| state.embedding_fields.contains(&f.name)).collect();
        let vs = ValidationSchema {
            fields: &state.search_fields_trie_order,
            default_sorting_field: &state.schema.default_sorting_field,
            embedding_fields: &embedding_refs,
            fallback_field_type: &state.schema.fallback_field_type,
        };
        let mut load = ts_index::BulkLoad::new(fields, None);
        // The stored documents' kept `store: false` values (written under the current schema) count too.
        let current = self.state();
        let index_chunk = |chunk: &[(u32, Box<[u8]>)], load: &mut ts_index::BulkLoad| -> ApiResult<()> {
            let docs: Vec<Option<ts_index::LoadDoc>> = chunk
                .par_iter()
                .map(|(seq_id, raw)| -> ApiResult<Option<ts_index::LoadDoc>> {
                    let Some(mut doc) = Self::parse_stored(raw) else {
                        return Err(bad(format!("Bad JSON in document: {}", String::from_utf8_lossy(raw))));
                    };
                    self.add_unstored(&current, *seq_id, &mut doc);
                    if state.schema.enable_nested_fields {
                        flatten::flatten_doc(&mut doc, &state.nested_fields, &[], true)?;
                    }
                    if validator::validate_index_in_memory(
                        &mut doc,
                        &vs,
                        IndexOperation::Create,
                        false,
                        DirtyValues::CoerceOrDrop,
                        true,
                    )
                    .is_err()
                    {
                        return Ok(None);
                    }
                    let a = ts_index::Index::analyze_insert(&doc, fields, &settings.as_ref());
                    Ok(Some((*seq_id, doc, 0, a)))
                })
                .collect::<ApiResult<_>>()?;
            load.add(docs.into_iter().flatten().collect());
            self.alter_status.lock().expect("alter status").altered_docs += chunk.len() as u64;
            Ok(())
        };
        let mut chunk: Vec<(u32, Box<[u8]>)> = Vec::with_capacity(CHUNK);
        for kv in self.store.scan_prefix(keys::seq_id_prefix(self.id)) {
            let Ok((k, raw)) = kv else { break };
            chunk.push((keys::deserialize_u32(&k[k.len() - 4..]), raw));
            if chunk.len() == CHUNK {
                index_chunk(&chunk, &mut load)?;
                chunk.clear();
            }
        }
        index_chunk(&chunk, &mut load)?;
        Ok(load.finish())
    }

    /// The end of `batch_alter_data`: the dropped fields leave the schema (a re-added one keeps its new definition),
    /// embedding fields made from them only go too, the meta is written and unused models released.
    fn finish_alter(&self, alter_fields: &[Field], del_fields: &[Field], released: &mut Vec<String>) -> ApiResult<()> {
        {
            let mut st = self.state_mut();
            let mut garbage: Vec<Field> = Vec::new();
            for f in del_fields {
                // The second pass adds a re-added field back under the same name: keep the new definition.
                if alter_fields.iter().any(|a| a.name == f.name) {
                    continue;
                }
                remove_named(&mut st.schema.fields, &f.name);
                if f.name == ".*" {
                    st.schema.fallback_field_type.clear();
                }
                if f.name == st.schema.default_sorting_field {
                    st.schema.default_sorting_field.clear();
                    self.update_index(|ix| ix.points.clear());
                }
                // v31 `process_remove_field_for_embedding_fields` (collection.cpp:9282): the field leaves the
                // `embed.from` of the embedding fields; one left with none goes too.
                for ef in &mut st.schema.fields {
                    let Some(from) = ef.embed.get_mut("from").and_then(Value::as_array_mut) else { continue };
                    let n = from.len();
                    from.retain(|v| v.as_str() != Some(f.name.as_str()));
                    if from.len() != n && from.is_empty() && !garbage.iter().any(|g| g.name == ef.name) {
                        garbage.push(ef.clone());
                    }
                }
            }
            for g in &garbage {
                remove_named(&mut st.schema.fields, &g.name);
                self.update_index(|ix| ix.drop_field(g));
            }
            st.rebuild();
            released.extend(
                del_fields
                    .iter()
                    .chain(garbage.iter())
                    .filter(|f| f.embed["model_config"].get("personalization_type").is_none())
                    .filter_map(|f| f.embed["model_config"]["model_name"].as_str().map(str::to_string)),
            );
            let fields_json = parse::fields_to_json_fields(&st.schema.fields, &st.schema.default_sorting_field)?;
            let meta = st.schema.meta_json(fields_json);
            self.store
                .insert(keys::meta_key(&st.schema.name), ts_json::to_string(&meta))
                .map_err(|_| ApiError::new(500, "Could not persist collection meta to store."))?;
        }
        Ok(())
    }

    /// One batch of `batch_alter_data`: validated against the new schema (bad values dropped), embedded, the
    /// altered fields indexed, the documents written back when they gained an embedding or a reference helper.
    fn alter_index_batch(
        &self,
        state: &SchemaState,
        batch: &mut [Record],
        indexable: &[Field],
        write_back: bool,
        settings: &OwnedSettings,
        peers: &dyn Peers,
    ) -> ApiResult<()> {
        let embedding_refs: Vec<&Field> =
            state.search_fields.iter().filter(|f| state.embedding_fields.contains(&f.name)).collect();
        let vs = ValidationSchema {
            fields: &state.search_fields_trie_order,
            default_sorting_field: &state.schema.default_sorting_field,
            embedding_fields: &embedding_refs,
            fallback_field_type: &state.schema.fallback_field_type,
        };
        for rec in batch.iter_mut() {
            if let Err(e) = validator::validate_index_in_memory(
                &mut rec.doc,
                &vs,
                IndexOperation::Create,
                false,
                DirtyValues::CoerceOrDrop,
                true,
            ) {
                rec.result = Err(e);
            }
        }
        if indexable.iter().any(|f| f.embed.get("from").is_some()) {
            self.embed_fields(state, batch, crate::remote_embed::RemoteOpts::default(), peers);
        }
        let links = self.update_index(|ix| {
            for rec in batch.iter().filter(|r| r.result.is_ok()) {
                let a = ts_index::Index::analyze_insert(&rec.doc, indexable, &settings.as_ref());
                let points = ix.points.get(rec.seq_id).unwrap_or(i64::MIN);
                ix.insert_analyzed(rec.seq_id, &rec.doc, indexable, points, true, a);
                ix.update_missing(rec.seq_id, &rec.doc, indexable);
            }
            ix.grow_vectors(self.vector_slots_free())
        });
        self.index().link_vectors(&links);
        if write_back {
            for rec in batch.iter_mut().filter(|r| r.result.is_ok()) {
                flatten::remove_flat_fields(&mut rec.doc);
                for f in state.schema.fields.iter().filter(|f| !f.store) {
                    rec.doc.remove(&f.name);
                }
                let mut b = Batch::default();
                let pre = self
                    .pre_image_into(&mut b, rec.seq_id)
                    .map_err(|_| ApiError::new(500, "Could not write to on-disk storage."))?;
                b.put(keys::seq_id_key(self.id, rec.seq_id), ts_json::to_string(&Value::Object(rec.doc.clone())));
                self.store.write(b).map_err(|_| ApiError::new(500, "Could not write to on-disk storage."))?;
                self.note_written(rec.seq_id, pre);
            }
        }
        Ok(())
    }
}

/// The indexable fields among `fields` as the schema `state` holds them: with what the schema resolves (a field's
/// `stemmer`, from its `stem` and the stemming dictionaries). The payload's own definitions have no stemmer, so an
/// alter to `stem: true` indexed the field unstemmed (and searches, stemmed, found only the words left whole).
fn resolved(state: &SchemaState, fields: &[Field]) -> Vec<Field> {
    fields
        .iter()
        .filter(|f| !f.is_dynamic() && f.name != ".*")
        // A dynamic definition (`string*`, `auto`) and the concrete field it found share a name (see `put`).
        .map(|f| {
            state
                .schema
                .fields
                .iter()
                .find(|s| s.name == f.name && !s.is_dynamic())
                .cloned()
                .unwrap_or_else(|| f.clone())
        })
        .collect()
}

/// The error of a stored document that does not parse.
fn bad_json(raw: &[u8]) -> ApiError {
    bad(format!("Bad JSON in document: {}", String::from_utf8_lossy(raw)))
}

/// v31's alter wording of a stored document's validation error (collection.cpp:8238).
fn alter_validation_error(e: ApiError) -> ApiError {
    let msg = &e.message;
    if msg.contains("but is not found in the document.") {
        let mut m = msg.clone();
        m.pop();
        m.push_str(
            "s already present in the collection. If you still want to add this field, set it as `optional: true`.",
        );
        return ApiError::new(e.code, m);
    }
    const TYPE_ERR: &str =
        "Schema change is incompatible with the type of documents already stored in this collection.";
    if msg.contains("must be") {
        let parts: Vec<&str> = msg.split("must be").map(str::trim).filter(|p| !p.is_empty()).collect();
        let mut out = TYPE_ERR.to_string();
        if parts.len() == 2 {
            let mut first = parts[0].to_string();
            if let Some(c) = first.get(..1) {
                first = c.to_lowercase() + &first[1..];
            }
            let _ = write!(out, " Existing data for {} cannot be coerced into {}", first, parts[1]);
        }
        return ApiError::new(e.code, out);
    }
    ApiError::new(e.code, format!("{TYPE_ERR} error: {msg}"))
}

/// nlohmann's `empty()` on a field's `embed` value.
fn nl_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Object(o) => o.is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

use ts_schema::parse;
