//! Update handling: `$operations` increments and the merge of an update into the stored document,
//! a port of v31 `Index::handle_doc_ops` and `Index::get_doc_changes` (src/index.cpp:7970–8209).

use crate::validator::IndexOperation;
use serde_json::{Map, Value, json};
use ts_schema::Field;

/// v31 `Index::handle_doc_ops`: applies `{"$operations": {"increment": {...}}}` against the old document.
pub fn handle_doc_ops(fields: &[Field], update_doc: &mut Map<String, Value>, old_doc: &Map<String, Value>) {
    let Some(ops) = update_doc.remove("$operations") else { return };
    let Some(Value::Object(inc)) = ops.get("increment") else { return };
    for (k, v) in inc {
        let Some(f) = fields.iter().find(|f| &f.name == k) else { continue };
        if !(f.is_integer() && (v.is_i64() || v.is_u64())) {
            continue;
        }
        if f.is_int32() {
            let existing = old_doc.get(k).and_then(Value::as_i64).unwrap_or(0) as i32;
            let add = v.as_i64().unwrap_or(0) as i32;
            update_doc.insert(k.clone(), json!(existing.wrapping_add(add)));
        } else {
            let existing = old_doc.get(k).and_then(Value::as_i64).unwrap_or(0);
            let add = v.as_i64().unwrap_or(0);
            update_doc.insert(k.clone(), json!(existing.wrapping_add(add)));
        }
    }
}

/// v31 `process_value`: drops nulls inside objects and arrays, recursively.
fn process_value(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            Value::Object(m.iter().filter(|(_, x)| !x.is_null()).map(|(k, x)| (k.clone(), process_value(x))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().filter(|x| !x.is_null()).map(process_value).collect()),
        other => other.clone(),
    }
}

/// Values compared like nlohmann `operator==`: numbers compare by value across int/float kinds.
pub fn json_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            if let (Some(p), Some(q)) = (x.as_i64(), y.as_i64()) {
                p == q
            } else if let (Some(p), Some(q)) = (x.as_u64(), y.as_u64()) {
                p == q
            } else {
                x.as_f64() == y.as_f64()
            }
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| json_eq(p, q)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| json_eq(v, w)))
        }
        _ => a == b,
    }
}

/// Result of merging an update into the stored document.
pub struct DocChanges {
    /// The document to store and index (v31 `new_doc`).
    pub new_doc: Map<String, Value>,
    /// Values to remove from the index (v31 `del_doc`).
    pub del_doc: Map<String, Value>,
    /// Changed values only, to add to the index (v31's rewritten `update_doc`).
    pub update_doc: Map<String, Value>,
}

struct Merger<'a> {
    old_doc: &'a Map<String, Value>,
    update_doc: &'a Map<String, Value>,
    schema_names: &'a dyn Fn(&str) -> bool,
    flat_fields: Option<Vec<String>>,
    has_flat_fields: bool,
}

impl Merger<'_> {
    fn add_nested_child_deletions(
        &mut self,
        key: &str,
        parent_path: &str,
        old: &Map<String, Value>,
        del_doc: &mut Map<String, Value>,
        new_doc: &mut Map<String, Value>,
    ) {
        if !self.has_flat_fields {
            return;
        }
        let old_value = &old[key];
        let has_objects = old_value.is_object() || old_value.as_array().is_some_and(|a| a.iter().any(Value::is_object));
        if !has_objects {
            return;
        }
        let prefix = if parent_path.is_empty() { format!("{key}.") } else { format!("{parent_path}.{key}.") };
        if self.flat_fields.is_none() {
            let mut v: Vec<String> = self.old_doc[".flat"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|n| (self.schema_names)(n))
                .map(str::to_string)
                .collect();
            v.sort();
            v.dedup();
            self.flat_fields = Some(v);
        }
        let flat = self.flat_fields.as_ref().expect("loaded");
        let start = flat.partition_point(|f| f.as_str() < prefix.as_str());
        for f in &flat[start..] {
            if !f.starts_with(&prefix) {
                break;
            }
            if let Some(ov) = self.old_doc.get(f)
                && !self.update_doc.contains_key(f)
            {
                del_doc.insert(f.clone(), ov.clone());
                new_doc.remove(f);
            }
        }
    }

    /// The recursive merge patch over objects. `new_root` is the top-level new document, needed for the
    /// nested-child deletions that edit it from any depth.
    #[allow(clippy::too_many_arguments)]
    fn apply(
        &mut self,
        target: &mut Map<String, Value>,
        patch: &Map<String, Value>,
        old: &Map<String, Value>,
        del: &mut Map<String, Value>,
        upd: &mut Map<String, Value>,
        parent_path: &str,
        top_del: &mut Map<String, Value>,
        new_root_removals: &mut Vec<String>,
    ) {
        for (key, value) in patch {
            if value.is_null() {
                if old.contains_key(key) {
                    del.insert(key.clone(), old[key].clone());
                    let mut scratch = Map::new();
                    self.add_nested_child_deletions(key, parent_path, old, top_del, &mut scratch);
                    self.collect_removals(key, parent_path, old, new_root_removals);
                }
                target.remove(key);
            } else if value.is_object()
                && target.get(key).is_some_and(Value::is_object)
                && old.get(key).is_some_and(Value::is_object)
            {
                let mut sub_del = Map::new();
                let mut sub_upd = Map::new();
                let child_path = if parent_path.is_empty() { key.clone() } else { format!("{parent_path}.{key}") };
                let sub_target = target.get_mut(key).and_then(Value::as_object_mut).expect("object");
                let sub_old = old[key].as_object().expect("object").clone();
                let sub_patch = value.as_object().expect("object").clone();
                self.apply(
                    sub_target,
                    &sub_patch,
                    &sub_old,
                    &mut sub_del,
                    &mut sub_upd,
                    &child_path,
                    top_del,
                    new_root_removals,
                );
                if !sub_del.is_empty() {
                    del.insert(key.clone(), Value::Object(sub_del));
                }
                if !sub_upd.is_empty() {
                    upd.insert(key.clone(), Value::Object(sub_upd));
                }
            } else {
                let processed = process_value(value);
                if !old.contains_key(key) || !json_eq(&processed, &old[key]) {
                    if old.contains_key(key) {
                        del.insert(key.clone(), old[key].clone());
                        let mut scratch = Map::new();
                        self.add_nested_child_deletions(key, parent_path, old, top_del, &mut scratch);
                        self.collect_removals(key, parent_path, old, new_root_removals);
                    }
                    upd.insert(key.clone(), processed.clone());
                    target.insert(key.clone(), processed);
                }
            }
        }
    }

    /// The `new_doc.erase(*it)` half of `add_nested_child_deletions`, applied to the root afterwards.
    fn collect_removals(&self, key: &str, parent_path: &str, old: &Map<String, Value>, out: &mut Vec<String>) {
        if !self.has_flat_fields {
            return;
        }
        let old_value = &old[key];
        if !(old_value.is_object() || old_value.as_array().is_some_and(|a| a.iter().any(Value::is_object))) {
            return;
        }
        let prefix = if parent_path.is_empty() { format!("{key}.") } else { format!("{parent_path}.{key}.") };
        if let Some(flat) = &self.flat_fields {
            let start = flat.partition_point(|f| f.as_str() < prefix.as_str());
            for f in &flat[start..] {
                if !f.starts_with(&prefix) {
                    break;
                }
                if self.old_doc.contains_key(f) && !self.update_doc.contains_key(f) {
                    out.push(f.clone());
                }
            }
        }
    }
}

/// v31 `Index::get_doc_changes`. `in_schema` tells whether a flattened name is a schema field;
/// `embedding_fields` are the names of auto-embedding fields.
pub fn get_doc_changes(
    op: IndexOperation,
    in_schema: &dyn Fn(&str) -> bool,
    embedding_fields: &[String],
    update_doc: &Map<String, Value>,
    old_doc: &Map<String, Value>,
) -> DocChanges {
    let mut new_doc = if op == IndexOperation::Upsert { update_doc.clone() } else { old_doc.clone() };
    let mut del_doc = Map::new();
    let mut final_update = Map::new();
    let has_flat_fields = old_doc.get(".flat").is_some_and(|f| f.as_array().is_some_and(|a| !a.is_empty()));
    let mut m = Merger { old_doc, update_doc, schema_names: in_schema, flat_fields: None, has_flat_fields };
    let mut top_del = Map::new();
    let mut removals = Vec::new();
    {
        let mut target = std::mem::take(&mut new_doc);
        m.apply(&mut target, update_doc, old_doc, &mut del_doc, &mut final_update, "", &mut top_del, &mut removals);
        new_doc = target;
    }
    for (k, v) in top_del {
        del_doc.insert(k, v);
    }
    for k in removals {
        new_doc.remove(&k);
    }
    if op != IndexOperation::Upsert {
        if let Some(old_flat) = old_doc.get(".flat") {
            let mut flat = old_flat.as_array().cloned().unwrap_or_default();
            if let Some(Value::Array(extra)) = update_doc.get(".flat") {
                flat.extend(extra.iter().cloned());
            }
            new_doc.insert(".flat".into(), Value::Array(flat));
        }
    } else {
        for (k, v) in old_doc {
            if v.is_object() || v.as_array().is_some_and(|a| a.is_empty() || a[0].is_object()) {
                continue;
            }
            if !update_doc.contains_key(k) {
                if embedding_fields.iter().any(|e| e == k) {
                    new_doc.insert(k.clone(), v.clone());
                } else {
                    del_doc.insert(k.clone(), v.clone());
                }
            }
        }
    }
    DocChanges { new_doc, del_doc, update_doc: final_update }
}
