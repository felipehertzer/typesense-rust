//! Reference `include_fields` (`$Collection(fields)`): v31 `Join::include_references` and
//! `Join::prune_ref_doc` (src/join.cpp:616, 444), `Collection::include_related_docs`
//! (src/collection.cpp:10675) and `Index::process_ref_include_fields_sort` (src/index.cpp:9362).
//!
//! Three ways referenced documents get into a hit, in v31's order:
//! - the filter joined on their collection: the hit's related documents from the join (its references,
//!   `FilterResult::refs`), with their own references for a nested include;
//! - the hit's own reference field: inside the object that holds it (per element for an array of objects),
//!   or at the top for a top-level reference field;
//! - a collection the filter joined references them: the documents the hit's joined documents reference.

use crate::collection::{Collection, SchemaState};
use crate::references::{self, Peers};
use crate::{flatten, prune};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use ts_query::params::{IncludeStrategy, RefIncludeExcludeFields};
use ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX;
use ts_schema::{ApiError, ApiResult, Field};
use ts_search::refs::{RefResult, Refs};

pub struct IncludeContext<'a> {
    pub peers: &'a dyn Peers,
    pub coll: &'a Collection,
    pub state: &'a SchemaState,
    /// Each result's join references (`Collection::filter`).
    pub refs: &'a HashMap<u32, Refs>,
}

/// The referenced collection and its include/exclude sets for one `$Coll(...)` entry.
struct Target<'a> {
    coll: Arc<Collection>,
    state: Arc<SchemaState>,
    name: String,
    include: BTreeSet<String>,
    exclude: BTreeSet<String>,
    spec: &'a RefIncludeExcludeFields,
}

impl IncludeContext<'_> {
    /// v31 `Join::include_references` for one hit. `original` is the hit before `include_fields` pruning.
    pub fn include(
        &self,
        doc: &mut Map<String, Value>,
        seq_id: u32,
        original: &Map<String, Value>,
        specs: &[RefIncludeExcludeFields],
    ) -> ApiResult<()> {
        let empty = Refs::new();
        let refs = self.refs.get(&seq_id).unwrap_or(&empty);
        include_references(self.peers, doc, seq_id, Some(self.coll), refs, specs, original)
    }
}

/// v31 `Collection::prune_doc` with `$Coll(...)` includes for a document outside a search (`GET` a document, an
/// export): what its own reference fields reach. `original` is the stored document (helper fields included).
pub fn include_for_document(
    peers: &dyn Peers,
    coll: &Collection,
    doc: &mut Map<String, Value>,
    seq_id: u32,
    original: &Map<String, Value>,
    specs: &[RefIncludeExcludeFields],
) -> ApiResult<()> {
    if specs.is_empty() {
        return Ok(());
    }
    match include_references(peers, doc, seq_id, Some(coll), &Refs::new(), specs, original) {
        // Outside a search a broken reference is left out.
        Err(e) if e.code == BROKEN_REFERENCE => Ok(()),
        r => r,
    }
}

/// v31's code 1 from `Join::include_references`: a reference helper points at no stored document.
pub const BROKEN_REFERENCE: u16 = 1;

/// v31 `Join::include_references`: `coll` is the collection of `seq_id` (None when there is none).
fn include_references(
    peers: &dyn Peers,
    doc: &mut Map<String, Value>,
    seq_id: u32,
    coll: Option<&Collection>,
    refs: &Refs,
    specs: &[RefIncludeExcludeFields],
    original: &Map<String, Value>,
) -> ApiResult<()> {
    for spec in specs {
        let Some(ref_coll) = peers.collection(&spec.collection_name) else {
            return Err(ApiError::bad_request(format!(
                "Referenced collection `{}` in `include_fields` not found.",
                spec.collection_name
            )));
        };
        let ref_name = ref_coll.name();
        // `$people.editor_id(...)` includes through that reference field (typesense#3034), not the filter's join.
        let via = references::join_field(&spec.collection_name, peers);
        let named = references::with_join_field(&ref_name, via);
        let joined = if via.is_some() { None } else { refs.get(&ref_name) };
        let has_filter_reference = joined.is_some_and(|r| !r.docs.is_empty());
        // Without a join on it: does the hit itself reference the collection?
        let own_field = match (joined, coll) {
            (None, Some(c)) => references::reference_field_to(&c.state(), &named, peers),
            _ => None,
        };
        // Else: does a joined collection reference it?
        let mut via: Option<(String, Field)> = None;
        if joined.is_none() && own_field.is_none() {
            for name in refs.keys() {
                if let Some(jc) = peers.collection(name)
                    && let Some(f) = references::reference_field_to(&jc.state(), &named, peers)
                {
                    via = Some((name.clone(), f));
                    break;
                }
            }
        }
        if !has_filter_reference && own_field.is_none() && via.is_none() {
            continue;
        }
        // v31 `prune_ref_doc` names the included collection as the include wrote it (an alias stays the alias).
        let t = target(ref_coll, spec.collection_name.clone(), spec);
        if has_filter_reference {
            let r = joined.expect("checked");
            prune_ref_doc(peers, doc, r, r.is_reference_array_field, &t)?;
        } else if let Some(f) = own_field {
            match include_related_docs(peers, coll.expect("own reference"), doc, seq_id, original, &f, &t) {
                // A referenced document missing from the store: the reference is broken (join.cpp:713, code 1); a
                // search repairs it (`Collection::fix_broken_reference`).
                Err(e)
                    if e.code == 404
                        && e.message.starts_with(&format!("Referenced collection `{}`: Could not locate", t.name)) =>
                {
                    return Err(ApiError::new(BROKEN_REFERENCE, ""));
                }
                r => r?,
            }
        } else if let Some((jname, f)) = via {
            let jr = &refs[&jname];
            let Some(jc) = peers.collection(&jname) else { continue };
            let ids = related_parent_ids(&jc, &f, &jr.docs);
            if ids.is_empty() {
                continue;
            }
            prune_ref_doc(peers, doc, &RefResult::new(ids, true), f.is_array(), &t)?;
        }
    }
    Ok(())
}

fn target(coll: Arc<Collection>, name: String, spec: &RefIncludeExcludeFields) -> Target<'_> {
    let state = coll.state();
    let split = |s: &str| -> Vec<String> {
        s.split(',').map(|x| x.trim_matches(' ').to_string()).filter(|x| !x.is_empty()).collect()
    };
    let nested = state.schema.enable_nested_fields;
    let include = prune::expand(&split(&spec.include_fields), &state.search_fields, nested, false);
    let exclude = prune::expand(&split(&spec.exclude_fields), &state.search_fields, nested, true);
    Target { coll, state, name, include, exclude, spec }
}

/// v31 `Index::get_related_parent_ids`: the documents `docs` reference through `f`, sorted, once each.
fn related_parent_ids(coll: &Collection, f: &Field, docs: &[u32]) -> Vec<u32> {
    let ix = coll.index();
    let mut out: Vec<u32> = docs.iter().flat_map(|d| references::doc_refs(&ix, f, *d).unwrap_or_default()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// v31 `Collection::include_related_docs`: the hit's own reference.
fn include_related_docs(
    peers: &dyn Peers,
    coll: &Collection,
    doc: &mut Map<String, Value>,
    seq_id: u32,
    original: &Map<String, Value>,
    f: &Field,
    t: &Target<'_>,
) -> ApiResult<()> {
    let is_object_reference = f.nested && f.name.contains('.');
    if !is_object_reference {
        let ids = related_parent_ids(coll, f, &[seq_id]);
        return prune_ref_doc(peers, doc, &RefResult::new(ids, true), f.is_array(), t);
    }
    let key = f.name.split('.').next().unwrap_or_default().to_string();
    if !doc.contains_key(&key) {
        let Some(orig) = original.get(&key) else {
            if f.optional {
                return Ok(());
            }
            return Err(ApiError::bad_request(format!(
                "Could not find `{key}` key in the document to include the referenced document."
            )));
        };
        // The key was pruned by `include_fields`/`exclude_fields`: empty objects receive the references.
        let empty = match orig {
            Value::Array(a) => Value::Array(vec![Value::Object(Map::new()); a.len()]),
            _ => Value::Object(Map::new()),
        };
        doc.insert(key.clone(), empty);
    }
    match doc.get_mut(&key) {
        Some(Value::Array(items)) => {
            let helper = format!("{}{REFERENCE_HELPER_FIELD_SUFFIX}", f.name);
            let ids: Vec<Option<u32>> = {
                let ix = coll.index();
                let Some(m) = ix.object_array_reference.get(&helper) else { return Ok(()) };
                (0..items.len())
                    .map(|i| {
                        m.get(&(seq_id, i as u32))
                            .filter(|x| **x >= 0 && (**x as u64) < references::SENTINEL)
                            .map(|x| *x as u32)
                    })
                    .collect()
            };
            for (item, id) in items.iter_mut().zip(ids) {
                if let (Some(id), Value::Object(obj)) = (id, item) {
                    prune_ref_doc(peers, obj, &RefResult::new(vec![id], true), false, t)?;
                }
            }
            Ok(())
        }
        Some(Value::Object(obj)) => {
            let ids = related_parent_ids(coll, f, &[seq_id]);
            prune_ref_doc(peers, obj, &RefResult::new(ids, true), f.is_array(), t)
        }
        _ => Ok(()),
    }
}

/// A referenced document as returned: flattened fields and reference helpers removed, then pruned. None for
/// the async-reference sentinel (not indexed yet).
fn ref_doc(t: &Target<'_>, id: u32) -> ApiResult<Option<Map<String, Value>>> {
    let Some(mut d) = t.coll.search_document(&t.state, id) else {
        if u64::from(id) == references::SENTINEL {
            return Ok(None);
        }
        return Err(ApiError::not_found(format!(
            "Referenced collection `{}`: Could not locate the JSON document for sequence ID: {id}",
            t.name
        )));
    };
    flatten::remove_flat_fields(&mut d);
    flatten::remove_reference_helper_fields(&mut d);
    prune::prune_doc(&mut d, &t.include, &t.exclude, "");
    if !t.spec.policy_exclude_field_patterns.is_empty() {
        crate::join_policy::prune_policy_excluded_fields(&mut d, &t.spec.policy_exclude_field_patterns, "");
    }
    Ok(Some(d))
}

fn push_array(target: &mut Map<String, Value>, key: &str, v: Value, err: impl FnOnce() -> ApiError) -> ApiResult<()> {
    match target.get_mut(key) {
        Some(Value::Array(a)) => a.push(v),
        Some(Value::Null) | None => {
            target.insert(key.to_string(), Value::Array(vec![v]));
        }
        Some(_) => return Err(err()),
    }
    Ok(())
}

/// v31 `Index::process_ref_include_fields_sort`: the best `limit` of `ids` by the include's `sort_by`.
fn sort_ref_docs(peers: &dyn Peers, t: &Target<'_>, limit: usize, ids: &[u32]) -> ApiResult<Vec<u32>> {
    let prefix = |m: String| ApiError::bad_request(format!("Referenced collection `{}`: {m}", t.name));
    let Some(sort_fields) = ts_query::params::parse_sort_by(&t.spec.sort_by_str) else {
        return Err(prefix("`sort_by` param for `include_fields` is malformed.".into()));
    };
    let sorts = crate::search::standardize_include_sort(&t.coll, &sort_fields, peers).map_err(|e| {
        ApiError::new(
            e.code,
            format!(
                "Referenced collection `{}`: Error validating sort_fields in referenced collection `{}`: {}",
                t.name, t.name, e.message
            ),
        )
    })?;
    let ix = t.coll.index();
    let sorter = ts_search::rank::Sorter::new(&sorts, &ix);
    let ranked = ts_search::rank::top_k(ids.iter().copied(), limit, |id| sorter.score(id, 0));
    Ok(ranked.into_iter().map(|r| r.seq_id).collect())
}

/// v31 `Join::prune_ref_doc`: puts the referenced documents of `refs` into `target`, and their own references
/// for a nested include.
fn prune_ref_doc(
    peers: &dyn Peers,
    target: &mut Map<String, Value>,
    refs: &RefResult,
    is_reference_array: bool,
    t: &Target<'_>,
) -> ApiResult<()> {
    let spec = t.spec;
    let original = if spec.nested_join_includes.is_empty() { Map::new() } else { target.clone() };
    let alias = &spec.alias;
    let key_of = || if alias.is_empty() { t.name.clone() } else { alias.clone() };
    let empty = Refs::new();
    // One-to-one relation.
    if spec.strategy != IncludeStrategy::NestArray && !is_reference_array && refs.docs.len() == 1 {
        let id = refs.docs[0];
        let Some(rd) = ref_doc(t, id)? else { return Ok(()) };
        let nest = spec.strategy == IncludeStrategy::Nest;
        let key = key_of();
        if !rd.is_empty() {
            if nest {
                target.insert(key.clone(), Value::Object(rd));
            } else {
                for (k, v) in rd {
                    target.insert(format!("{alias}{k}"), v);
                }
            }
        }
        if !spec.nested_join_includes.is_empty() {
            let nested_refs = refs.nested_of(0).unwrap_or(&empty);
            let into: &mut Map<String, Value> = if nest {
                // v31 `doc[key]`: created when the document was empty.
                let slot = target.entry(key).or_insert_with(|| Value::Object(Map::new()));
                match slot {
                    Value::Object(o) => o,
                    _ => return Ok(()),
                }
            } else {
                target
            };
            include_references(peers, into, id, Some(&t.coll), nested_refs, &spec.nested_join_includes, &original)?;
        }
        return Ok(());
    }
    // One-to-many relation.
    if !spec.related_docs_field.is_empty() {
        target.insert(spec.related_docs_field.clone(), Value::from(refs.docs.len()));
    }
    // (document, its index in `refs`) in the order they go in.
    let mut order: Vec<(u32, usize)> = refs.docs.iter().copied().enumerate().map(|(i, d)| (d, i)).collect();
    if !spec.sort_by_str.is_empty() && refs.docs.len() > 1 {
        let limit = if spec.limit > 0 && spec.limit < refs.docs.len() { spec.limit } else { refs.docs.len() };
        let sorted = sort_ref_docs(peers, t, limit, &refs.docs)?;
        let pos: HashMap<u32, usize> = refs.docs.iter().enumerate().map(|(i, d)| (*d, i)).collect();
        order = sorted.into_iter().map(|d| (d, pos[&d])).collect();
    }
    let nest = matches!(spec.strategy, IncludeStrategy::Nest | IncludeStrategy::NestArray);
    let hint = if alias.is_empty() { "adding an" } else { "renaming the" };
    for (id, ref_index) in order {
        let Some(rd) = ref_doc(t, id)? else { continue };
        let key = key_of();
        let mut placed = false;
        if !rd.is_empty() {
            if nest {
                let err = || {
                    ApiError::bad_request(format!(
                        "Could not include the reference document of `{}` collection. Expected `{key}` to be an array. Try {hint} alias.",
                        t.name
                    ))
                };
                push_array(target, &key, Value::Object(rd), err)?;
                placed = true;
            } else {
                for (k, v) in rd {
                    let key = format!("{alias}{k}");
                    let err = || {
                        ApiError::bad_request(format!(
                            "Could not include the value of `{k}` key of the reference document of `{}` collection. Expected `{key}` to be an array. Try {hint} alias.",
                            t.name
                        ))
                    };
                    push_array(target, &key, v, err)?;
                }
            }
        }
        if !spec.nested_join_includes.is_empty() {
            let nested_refs = refs.nested_of(ref_index).unwrap_or(&empty);
            if nest {
                // v31 `doc[key].at(i)`: the document just added.
                if !placed {
                    continue;
                }
                if let Some(Value::Array(a)) = target.get_mut(&key)
                    && let Some(Value::Object(o)) = a.last_mut()
                {
                    include_references(
                        peers,
                        o,
                        id,
                        Some(&t.coll),
                        nested_refs,
                        &spec.nested_join_includes,
                        &original,
                    )?;
                }
            } else {
                include_references(
                    peers,
                    target,
                    id,
                    Some(&t.coll),
                    nested_refs,
                    &spec.nested_join_includes,
                    &original,
                )?;
            }
        }
    }
    Ok(())
}
