//! v31's backfill of async references (collection_manager.cpp:30–120, collection.cpp:361–800): when a collection
//! becomes the target of an `async_reference` field — created under a name the field (or an alias it names)
//! points at, or named by an alias created or moved to it — the referencing documents' helpers are pointed at
//! its documents. Every update is staged first (the document's helper, and the reference value the new helper
//! was computed from), then applied, skipping a helper whose reference value changed in between; when one
//! referencing collection fails, the ones already applied are put back.
//!
//! Deviation from v31: a referencing document's helper element that no document of the new target
//! matches becomes the sentinel (v31 leaves the sequence id it had, which after an alias swap is the sequence
//! id of the old target's document, some other document in the new target).

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX;
use ts_schema::{ApiError, ApiResult, Field, types};

use crate::collection::Collection;
use crate::references::{Peers, SENTINEL, single_value_filter};
use crate::{ImportOptions, IndexOperation};

/// One referencing document's staged change (v31 `async_reference_backfill_update_t`).
#[derive(Debug, Clone, Default)]
struct Update {
    /// The document's helpers before and after.
    old_helpers: Map<String, Value>,
    new_helpers: Map<String, Value>,
    /// Helper → the reference field and the value the new helper was computed from.
    expected: BTreeMap<String, (String, Value)>,
}

/// The staged updates of one referencing collection (v31 `staged_async_reference_backfill_t`).
pub struct Staged {
    referencing: Arc<Collection>,
    updates: BTreeMap<u32, Update>,
}

/// The hook's argument: the referencing collections about to be updated.
pub type Hook = Arc<dyn Fn(&[String]) -> ApiResult<()> + Send + Sync>;

/// v31's `collection_manager_before_async_reference_backfill_apply` (a `TEST_BUILD` hook): runs between staging
/// and applying, given the referencing collections (tests run in parallel here; each acts on its own). Only the
/// C++ test harness sets it.
pub static BEFORE_APPLY: Mutex<Option<Hook>> = Mutex::new(None);

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) if n.is_i64() || n.is_u64() => Some(n.to_string()),
        _ => None,
    }
}

/// v31 `get_field_value`: an integer or a string as it is, anything else as JSON.
fn display(v: &Value) -> String {
    scalar(v).unwrap_or_else(|| ts_json::to_string(v))
}

/// v31 `field::get_single_field_type`.
fn single_type(f: &Field) -> String {
    f.type_.strip_suffix("[]").unwrap_or(&f.type_).to_string()
}

/// v31 `Collection::stage_async_reference_helper_backfill`: for each document of `target` with
/// `referenced_field`, the documents of `referencing` whose `field` has its value get its sequence id in their
/// helper; then every helper element no target document matched becomes the sentinel.
pub fn stage(
    target: &Collection,
    referenced_field: &str,
    referencing: &Arc<Collection>,
    field: &Field,
    peers: &dyn Peers,
    staged: &mut Vec<Staged>,
) -> ApiResult<()> {
    let referencing_name = referencing.name();
    let fail = |m: &str| {
        ApiError::bad_request(format!(
            "Error while updating async reference field `{}` of collection `{referencing_name}`: {m}",
            field.name
        ))
    };
    let references_id = referenced_field == "id";
    let ref_type = if references_id {
        types::STRING.to_string()
    } else {
        let st = target.state();
        let Some(f) = st.search_field(referenced_field) else {
            return Err(ApiError::bad_request(format!("Could not find field `{referenced_field}` in the schema.")));
        };
        single_type(f)
    };
    let helper = format!("{}{REFERENCE_HELPER_FIELD_SUFFIX}", field.name);
    let mut updates: BTreeMap<u32, Update> = BTreeMap::new();
    // Per referencing document, the helper elements a target document matched.
    let mut matched: BTreeMap<u32, Vec<bool>> = BTreeMap::new();
    let rstate = referencing.state();
    let object_array = crate::references::object_array_member(field, &rstate);
    // What a staged helper was computed from: the field, or for an object array its objects.
    let expected_field = object_array.map_or(field.name.as_str(), |(parent, _)| parent);
    let target_name = target.name();
    for (seq_id, doc) in target.scan_documents_with_seq() {
        let Some(v) = doc.get(referenced_field) else { continue };
        let items: Vec<&Value> = match v {
            Value::Array(a) if !references_id => a.iter().filter(|x| scalar(x).is_some()).collect(),
            x if references_id || scalar(x).is_some() => vec![x],
            _ => continue,
        };
        let mut values: Vec<String> = Vec::new();
        let mut filter_values: Vec<String> = Vec::new();
        for x in items {
            filter_values
                .push(single_value_filter(x, referenced_field, &ref_type, true).map_err(|e| fail(&e.message))?);
            values.push(display(x));
        }
        if values.is_empty() {
            continue;
        }
        let (filter_value, display_value) = if v.is_array() && !references_id {
            (format!("[{}]", filter_values.join(",")), format!("[{}]", values.join(",")))
        } else {
            (filter_values[0].clone(), values[0].clone())
        };
        if !references_id {
            let op = if ref_type == types::STRING { ":= " } else { ": " };
            let ids = target
                .filter_ids(&format!("{referenced_field}{op}{filter_value}"), peers, false)
                .map_err(|e| fail(&e.message))?;
            if ids.len() > 1 {
                return Err(fail(&format!(
                    "The value `{display_value}` of the field `{referenced_field}` is not unique in `{target_name}` collection."
                )));
            }
        }
        let children = referencing
            .filter_ids(&format!("{}:= {filter_value}", field.name), peers, false)
            .map_err(|e| fail(&e.message))?;
        for child in &children {
            let Ok(mut existing) = referencing.document_from_store(&rstate, child, true) else { continue };
            if let Some(u) = updates.get(&child) {
                for (k, v) in &u.new_helpers {
                    existing.insert(k.clone(), v.clone());
                }
            }
            let id = display(existing.get("id").unwrap_or(&Value::Null));
            let field_value = existing.get(&field.name).cloned().unwrap_or(Value::Null);
            let new_helper = if let Some((parent, member)) = object_array {
                // Not in v31, which fails here: the pairs whose object holds the value point at the document.
                let Some(Value::Array(helpers)) = existing.get(&helper) else {
                    return Err(fail(&format!("Expected document `id: {id}` to have `{helper}` array field.")));
                };
                let mut h = helpers.clone();
                let mask = matched.entry(child).or_insert_with(|| vec![false; helpers.len()]);
                let mut changed = false;
                for (j, i, value) in crate::references::object_pair_values(&existing, helpers, parent, member) {
                    if values.contains(&value) {
                        h[j] = json!([i, seq_id]);
                        if let Some(m) = mask.get_mut(j) {
                            *m = true;
                        }
                        changed = true;
                    }
                }
                if !changed {
                    continue;
                }
                Value::Array(h)
            } else if !field.is_array() {
                matched.insert(child, vec![true]);
                json!(seq_id)
            } else {
                let Some(Value::Array(vals)) = existing.get(&field.name) else {
                    return Err(fail(&format!(
                        "Expected document `id: {id}` to have `{}` array field that is `{}` instead.",
                        field.name,
                        display(&field_value)
                    )));
                };
                let Some(Value::Array(helpers)) = existing.get(&helper) else {
                    return Err(fail(&format!(
                        "Expected document `id: {id}` to have `{helper}` array field that is `{}` instead.",
                        display(&field_value)
                    )));
                };
                if vals.len() != helpers.len() {
                    return Err(fail(&format!(
                        "Expected document `id: {id}` to have equal count of elements in `{}: {}` field and `{helper}: {}` field.",
                        field.name,
                        display(&field_value),
                        display(existing.get(&helper).unwrap_or(&Value::Null))
                    )));
                }
                let mut h = helpers.clone();
                let mask = matched.entry(child).or_insert_with(|| vec![false; vals.len()]);
                let mut changed = false;
                for (j, x) in vals.iter().enumerate() {
                    if scalar(x).is_some_and(|s| values.contains(&s)) {
                        h[j] = json!(seq_id);
                        if let Some(m) = mask.get_mut(j) {
                            *m = true;
                        }
                        changed = true;
                    }
                }
                if !changed {
                    continue;
                }
                Value::Array(h)
            };
            let u = updates.entry(child).or_default();
            u.old_helpers
                .entry(helper.clone())
                .or_insert_with(|| existing.get(&helper).cloned().unwrap_or(Value::Null));
            let expected = if object_array.is_some() {
                existing.get(expected_field).cloned().unwrap_or(Value::Null)
            } else {
                field_value
            };
            u.expected.insert(helper.clone(), (expected_field.to_string(), expected));
            u.new_helpers.insert(helper.clone(), new_helper);
        }
    }
    // What no document of the target matched does not point at one.
    for (child, doc) in referencing.scan_documents_with_seq() {
        let Some(current) = doc.get(&helper) else { continue };
        let base =
            updates.get(&child).and_then(|u| u.new_helpers.get(&helper)).cloned().unwrap_or_else(|| current.clone());
        let mask = matched.get(&child);
        let reset = match &base {
            Value::Array(a) => Value::Array(
                a.iter()
                    .enumerate()
                    .map(|(j, x)| match x.as_array() {
                        _ if mask.is_some_and(|m| m.get(j) == Some(&true)) => x.clone(),
                        Some(pair) if object_array.is_some() && pair.len() == 2 => json!([pair[0], SENTINEL]),
                        _ => json!(SENTINEL),
                    })
                    .collect(),
            ),
            Value::Null => continue,
            x if mask.is_some() => x.clone(),
            _ => json!(SENTINEL),
        };
        if &reset == current && !updates.contains_key(&child) {
            continue;
        }
        let u = updates.entry(child).or_default();
        u.old_helpers.entry(helper.clone()).or_insert_with(|| current.clone());
        u.expected.insert(
            helper.clone(),
            (expected_field.to_string(), doc.get(expected_field).cloned().unwrap_or(Value::Null)),
        );
        u.new_helpers.insert(helper.clone(), reset);
    }
    if !updates.is_empty() {
        staged.push(Staged { referencing: referencing.clone(), updates });
    }
    Ok(())
}

impl Staged {
    /// How many referencing documents it updates.
    pub fn len(&self) -> usize {
        self.updates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.updates.is_empty()
    }

    /// v31 `Collection::apply_staged_async_reference_updates`: this collection's updates alone.
    pub fn apply(&self, peers: &dyn Peers) -> ApiResult<()> {
        apply_one(self, false, peers)
    }
}

/// v31 `apply_staged_async_reference_helper_backfills`: each referencing collection's updates in turn; when one
/// fails, the ones applied before it are put back.
pub fn apply(staged: &[Staged], peers: &dyn Peers) -> ApiResult<()> {
    let hook = BEFORE_APPLY.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(hook) = hook {
        hook(&staged.iter().map(|s| s.referencing.name()).collect::<Vec<_>>())?;
    }
    for (i, s) in staged.iter().enumerate() {
        if let Err(e) = apply_one(s, false, peers) {
            for done in staged[..i].iter().rev() {
                let _ = apply_one(done, true, peers);
            }
            return Err(e);
        }
    }
    Ok(())
}

/// v31 `Collection::apply_staged_async_reference_updates` (`reverse`: the old helpers back, as
/// `reverse_async_reference_helper_backfill` stages them).
///
/// Deviation: a referencing collection dropped since the staging is left alone (v31 writes the updates into the
/// dropped collection's store keys, documents no collection owns).
fn apply_one(s: &Staged, reverse: bool, peers: &dyn Peers) -> ApiResult<()> {
    let name = s.referencing.name();
    if !peers.collection(&name).is_some_and(|c| Arc::ptr_eq(&c, &s.referencing)) {
        return Ok(());
    }
    let state = s.referencing.state();
    let mut lines: Vec<String> = Vec::new();
    for (seq_id, u) in &s.updates {
        let existing = match s.referencing.document_from_store(&state, *seq_id, true) {
            Ok(d) => d,
            Err(e) if e.code == 404 => continue,
            Err(e) => return Err(e),
        };
        let Some(id) = existing.get("id").cloned() else {
            return Err(ApiError::bad_request(format!(
                "`{name}` collection: Sequence ID `{seq_id}` document is missing `id` field."
            )));
        };
        let helpers = if reverse { &u.old_helpers } else { &u.new_helpers };
        let mut update = Map::new();
        update.insert("id".into(), id);
        for (helper, value) in helpers {
            if let Some((field, expected)) = u.expected.get(helper)
                && existing.get(field).unwrap_or(&Value::Null) != expected
            {
                continue;
            }
            update.insert(helper.clone(), value.clone());
        }
        if update.len() > 1 {
            lines.push(ts_json::to_string(&Value::Object(update)));
        }
    }
    if lines.is_empty() {
        return Ok(());
    }
    let opts = ImportOptions {
        operation: IndexOperation::Update,
        dirty_values: "coerce_or_reject".into(),
        return_doc: false,
        return_id: false,
        remote: Default::default(),
    };
    s.referencing.add_many(&mut lines, "", &opts, peers);
    for line in &lines {
        let r: Value = serde_json::from_str(line).unwrap_or(Value::Null);
        if r.get("success") == Some(&Value::Bool(false)) {
            let code = r.get("code").and_then(Value::as_u64).and_then(|c| u16::try_from(c).ok()).unwrap_or(400);
            return Err(ApiError::new(code, r.get("error").and_then(Value::as_str).unwrap_or("").to_string()));
        }
    }
    Ok(())
}
