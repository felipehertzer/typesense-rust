//! Nested-field flattening, a port of v31 `field::flatten_doc` / `flatten_field` / `flatten_obj`
//! (src/field.cpp:520–804).
//!
//! v31 writes the flattened values (`author.id: [..]`) into the document root while it walks the same
//! document. Here the additions are collected in `out` and merged at the end; the one root check v31 makes
//! (`doc.count(flat_name) != 0`) is answered from the root keys taken before flattening plus `out`.
//! Like v31, flattening removes null members from nested objects when not updating.

use serde_json::{Map, Value};
use std::collections::HashSet;
use ts_schema::{ApiError, ApiResult, Field, types};

struct Ctx<'a> {
    root_keys: HashSet<String>,
    out: Map<String, Value>,
    /// v31's `std::unordered_map`, walked in libstdc++'s order (the new fields join the schema in it).
    flattened: crate::cxx_unordered::CxxUnorderedMap<Field>,
    is_update: bool,
    dyn_fields: &'a [(Field, regex::Regex)],
}

impl Ctx<'_> {
    fn doc_has(&self, k: &str) -> bool {
        self.root_keys.contains(k) || self.out.contains_key(k)
    }

    fn put(&mut self, k: &str, v: Value, has_array: bool) {
        if has_array {
            match self.out.get_mut(k) {
                Some(Value::Array(a)) => a.push(v),
                _ => {
                    self.out.insert(k.to_string(), Value::Array(vec![v]));
                }
            }
        } else {
            self.out.insert(k.to_string(), v);
        }
    }

    /// The dynamic field an object's value `name` takes its properties from: one declared with that very name, of
    /// any type (typesense#2653: `nested.price` declared `auto` with a facet keeps its facet; v31 skipped it as
    /// `auto`), else the first pattern with a type of its own.
    fn match_dyn_value(&self, name: &str) -> Option<&Field> {
        match self.dyn_fields.iter().find(|(f, _)| f.name == name) {
            Some((f, _)) => Some(f),
            None => self.match_dyn(name),
        }
    }

    /// The first dynamic pattern matching `name` that has a type of its own (not `auto` or `string*`).
    fn match_dyn(&self, name: &str) -> Option<&Field> {
        self.dyn_fields
            .iter()
            .filter(|(f, _)| !f.is_auto() && !f.is_string_star())
            .find(|(_, re)| re.is_match(name))
            .map(|(f, _)| f)
    }
}

fn is_alnum_end(s: &str) -> bool {
    s.chars().last().is_some_and(|c| c.is_ascii_alphanumeric())
}

fn nil_field(name: &str) -> Field {
    let mut f = Field::new(name, types::NIL, false);
    f.name = name.to_string();
    f
}

/// v31 `field::flatten_obj`.
fn flatten_obj(
    c: &mut Ctx<'_>,
    value: &mut Value,
    has_array: bool,
    mut has_obj_array: bool,
    the_field: &Field,
    flat_name: &str,
) -> bool {
    if !the_field.index {
        return true;
    }
    match value {
        Value::Object(m) => {
            has_obj_array = has_array;
            let keys: Vec<String> = m.keys().cloned().collect();
            for k in keys {
                let child = format!("{flat_name}.{k}");
                if m.get(&k).is_some_and(Value::is_null) {
                    if c.is_update {
                        if !has_array {
                            c.out.insert(child.clone(), Value::Null);
                        } else {
                            c.put(&child, Value::Null, true);
                        }
                    }
                    c.flattened.insert(child.clone(), nil_field(&child));
                    if !c.is_update {
                        m.shift_remove(&k);
                    }
                } else if let Some(v) = m.get_mut(&k) {
                    flatten_obj(c, v, has_array, has_obj_array, the_field, &child);
                }
            }
        }
        Value::Array(a) => {
            for v in a.iter_mut() {
                flatten_obj(c, v, true, has_obj_array, the_field, flat_name);
            }
        }
        prim => {
            if c.doc_has(flat_name) && !c.flattened.contains_key(flat_name) {
                return true;
            }
            let dyn_match = c.match_dyn_value(flat_name).cloned();
            let detected_type = match &dyn_match {
                Some(d) if d.is_string_star() => {
                    if has_array {
                        types::STRING_ARRAY.to_string()
                    } else {
                        types::STRING.to_string()
                    }
                }
                Some(d) if !d.is_auto() => d.type_.clone(),
                _ => {
                    let Some(mut t) = Field::type_of_value(prim) else { return false };
                    if is_alnum_end(&t) && has_array {
                        t.push_str("[]");
                    }
                    t
                }
            };
            c.put(flat_name, prim.clone(), has_array);
            let from_dynamic = dyn_match.as_ref().map(|d| d.name.clone());
            let mut ff = dyn_match.unwrap_or_else(|| the_field.clone());
            ff.name = flat_name.to_string();
            ff.from_dynamic = from_dynamic.unwrap_or_default();
            ff.type_ = detected_type;
            ff.optional = true;
            ff.nested = true;
            ff.nested_array = i32::from(has_obj_array);
            let sort_op = if ff.sort { 1 } else { -1 };
            let infix_op = if ff.infix { 1 } else { -1 };
            ff.set_computed_defaults(sort_op, infix_op);
            c.flattened.insert(flat_name.to_string(), ff);
        }
    }
    true
}

/// v31 `field::flatten_field`.
#[allow(clippy::too_many_arguments)]
fn flatten_field(
    c: &mut Ctx<'_>,
    obj: &mut Value,
    the_field: &Field,
    parts: &[String],
    idx: usize,
    has_array: bool,
    mut has_obj_array: bool,
) -> ApiResult<()> {
    if idx == parts.len() {
        let dyn_match = c.match_dyn(&the_field.name).cloned();
        let detected_type = match &dyn_match {
            Some(d) => {
                if obj.is_object() {
                    types::OBJECT.to_string()
                } else {
                    d.type_.clone()
                }
            }
            None => {
                let mut t = match Field::type_of_value(obj) {
                    Some(t) => t,
                    None => {
                        if obj.is_null() && the_field.optional {
                            if c.is_update {
                                the_field.type_.clone()
                            } else {
                                return Ok(());
                            }
                        } else {
                            return Err(ApiError::bad_request(format!(
                                "Field `{}` has an incorrect type.",
                                the_field.name
                            )));
                        }
                    }
                };
                if is_alnum_end(&t) && has_array {
                    t.push_str("[]");
                }
                t
            }
        };
        has_obj_array = has_obj_array || (detected_type == types::OBJECT && has_array);
        let ft = the_field.type_.as_str();
        let d = detected_type.as_str();
        let numerically_valid = d != ft
            && ((d == types::INT64 && (ft == types::INT32 || ft == types::FLOAT))
                || (d == types::INT64_ARRAY && (ft == types::INT32_ARRAY || ft == types::FLOAT_ARRAY))
                || (d == types::FLOAT_ARRAY && ft == types::GEOPOINT_ARRAY)
                || (d == types::FLOAT_ARRAY && ft == types::GEOPOINT && !has_obj_array)
                || (d == types::INT64_ARRAY && ft == types::GEOPOINT && !has_obj_array)
                || (d == types::INT64_ARRAY && ft == types::GEOPOINT_ARRAY)
                || (d == types::FLOAT_ARRAY && ft == types::GEOPOLYGON)
                || (d == types::INT64_ARRAY && ft == types::GEOPOLYGON));
        if d == ft || numerically_valid {
            if the_field.is_object() {
                flatten_obj(c, obj, has_array, has_obj_array, the_field, &the_field.name);
            } else {
                if c.doc_has(&the_field.name) && !c.flattened.contains_key(&the_field.name) {
                    return Ok(());
                }
                c.put(&the_field.name, obj.clone(), has_array);
                let mut ff = the_field.clone();
                ff.type_.clone_from(&detected_type);
                ff.nested = idx > 1;
                ff.nested_array = i32::from(has_obj_array);
                c.flattened.insert(the_field.name.clone(), ff);
            }
            return Ok(());
        }
        if has_obj_array && !the_field.is_array() {
            return Err(ApiError::bad_request(format!(
                "Field `{}` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
                the_field.name
            )));
        }
        return Err(ApiError::bad_request(format!("Field `{}` has an incorrect type.", the_field.name)));
    }
    let fragment = &parts[idx];
    let child = obj.as_object_mut().and_then(|m| m.get_mut(fragment.as_str()));
    match child {
        Some(Value::Array(a)) => {
            for ele in a.iter_mut() {
                let obj_arr = has_obj_array || ele.is_object();
                has_obj_array = obj_arr;
                flatten_field(c, ele, the_field, parts, idx + 1, true, has_obj_array)?;
            }
            Ok(())
        }
        Some(v) => flatten_field(c, v, the_field, parts, idx + 1, has_array, has_obj_array),
        None => {
            if !the_field.optional {
                return Err(ApiError::not_found(format!("Field `{}` not found.", the_field.name)));
            }
            if obj.is_null() && c.is_update {
                c.out.insert(the_field.name.clone(), Value::Null);
                c.flattened.insert(the_field.name.clone(), nil_field(&the_field.name));
            }
            Ok(())
        }
    }
}

/// v31 `field::flatten_doc`: adds the flattened values and the `.flat` list to `doc`, and returns the
/// flattened fields with their detected types (NIL entries left out).
pub fn flatten_doc(
    doc: &mut Map<String, Value>,
    nested_fields: &[Field],
    dyn_fields: &[(Field, regex::Regex)],
    is_update: bool,
) -> ApiResult<Vec<Field>> {
    let mut c = Ctx {
        root_keys: doc.keys().cloned().collect(),
        out: Map::new(),
        flattened: crate::cxx_unordered::CxxUnorderedMap::new(),
        is_update,
        dyn_fields,
    };
    let mut root = Value::Object(std::mem::take(doc));
    let mut result = Ok(());
    for nf in nested_fields {
        if !nf.index && nf.optional {
            continue;
        }
        let parts = ts_schema::split_trimmed(&nf.name, '.');
        if parts.len() > 1 && c.root_keys.contains(&nf.name) {
            continue;
        }
        match flatten_field(&mut c, &mut root, nf, &parts, 0, false, false) {
            Ok(()) => {}
            Err(e) if e.code == 404 && (is_update || nf.optional) => {}
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }
    let Value::Object(m) = root else { unreachable!("root is an object") };
    *doc = m;
    result?;
    let mut flat_names = Vec::with_capacity(c.flattened.len());
    let mut fields = Vec::new();
    for (name, f) in c.flattened.into_ordered() {
        flat_names.push(Value::String(name));
        if f.type_ != types::NIL {
            fields.push(f);
        }
    }
    for (k, v) in c.out {
        doc.insert(k, v);
    }
    doc.insert(".flat".into(), Value::Array(flat_names));
    Ok(fields)
}

pub use ts_schema::{remove_flat_fields, remove_reference_helper_fields};
