//! Union search (`POST /multi_search` with `"union": true`): v31 `CollectionManager::do_union`
//! (collection_manager.cpp:3538), `Collection::do_union` (collection.cpp:4259), `validate_facet_params`
//! (collection_manager.cpp:3436), `merge_facet_results` and `filter_dynamic_facets_by_occurrence`
//! (collection.cpp:10524).
//!
//! Each search runs on its own collection with the union's pagination (`page`, `per_page`, `offset`, `limit`,
//! `limit_hits` are global), its first `offset + per_page` hits are ranked together by their sort scores
//! (the search index, then the document, breaking ties), curated hits keep their positions, and with
//! `remove_duplicates` (the default, not under `group_by`) a document two searches of one collection found
//! counts once. The searches must sort on the same kinds of fields in the same orders.

use crate::cxx_unordered::CxxUnorderedMap;
use crate::manager::CollectionManager;
use crate::search::{UnionCapture, UnionHit, search_with};
use roaring::RoaringBitmap;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;
use ts_query::params::{InitContext, merge_multi_search_params, parse_search_params, remove_global_params};
use ts_schema::{ApiError, ApiResult};

/// v31 `Index::DEFAULT_TOPSTER_SIZE`.
const DEFAULT_TOPSTER_SIZE: usize = 250;

/// v31 `union_global_params_t`.
struct GlobalParams {
    page: usize,
    per_page: usize,
    offset: usize,
    limit_hits: usize,
    fetch_size: usize,
}

impl GlobalParams {
    /// v31 `union_global_params_t::union_global_params_t` (collection.cpp:10143): the params in `std::map` order
    /// (`limit` and `per_page` both set `per_page`), each checked by `add_unsigned_int_param`.
    fn parse(req: &BTreeMap<String, String>) -> Result<Self, ApiError> {
        let mut g = GlobalParams { page: 0, per_page: 10, offset: 0, limit_hits: 1_000_000, fetch_size: 0 };
        for name in ["limit", "limit_hits", "offset", "page", "per_page"] {
            let Some(v) = req.get(name) else { continue };
            let n = ts_query::params::unsigned_int_param(name, v)?;
            match name {
                "limit" | "per_page" => g.per_page = n,
                "limit_hits" => g.limit_hits = n,
                "offset" => g.offset = n,
                _ => g.page = n,
            }
        }
        if g.page != 0 || g.offset == 0 {
            let actual_page = if g.page == 0 { 1 } else { g.page };
            g.offset = g.per_page * (actual_page - 1);
        }
        g.fetch_size = (g.offset + g.per_page).min(g.limit_hits);
        Ok(g)
    }
}

/// A member hit with its place in the union (v31 `Union_KV`).
#[derive(Clone)]
struct UnionKv {
    hit: UnionHit,
    search_index: usize,
    key: u64,
}

/// v31 `Union_KV::is_greater`: the scores, then the lower search index, then the higher document.
fn union_cmp(a: &UnionKv, b: &UnionKv) -> std::cmp::Ordering {
    let (sa, sb) = (&a.hit.scored.scores, &b.hit.scored.scores);
    (sa[0], sa[1], sa[2], b.search_index, a.hit.scored.seq_id).cmp(&(
        sb[0],
        sb[1],
        sb[2],
        a.search_index,
        b.hit.scored.seq_id,
    ))
}

/// v31's union `Topster`: the best `size` entries, one per key (the better kept).
fn topster(kvs: Vec<UnionKv>, size: usize) -> Vec<UnionKv> {
    let mut best: HashMap<u64, UnionKv> = HashMap::new();
    for kv in kvs {
        match best.get(&kv.key) {
            Some(e) if union_cmp(&kv, e) != std::cmp::Ordering::Greater => {}
            _ => {
                best.insert(kv.key, kv);
            }
        }
    }
    let mut v: Vec<UnionKv> = best.into_values().collect();
    v.sort_by(|a, b| union_cmp(b, a));
    v.truncate(size);
    v
}

fn error_response(e: &ApiError) -> Value {
    json!({"error": e.message, "code": e.code})
}

/// v31 `CollectionManager::do_union`. Errors of the searches come back inside the response (`error`, `code`);
/// only a timeout fails the request. The flag says whether the searches ran (v31 then times the request in
/// its stats, `update_app_metrics`). `req_params` is left as v31 leaves it: without the global parameters, then
/// the last search's parameters merged in.
pub fn do_union(
    mgr: &CollectionManager,
    req_params: &mut BTreeMap<String, String>,
    embedded: &[Map<String, Value>],
    searches: &[Value],
    remove_duplicates: bool,
) -> ApiResult<(Value, bool)> {
    do_union_at(mgr, req_params, embedded, searches, remove_duplicates, std::time::Instant::now())
}

/// `do_union` with the time the request began (v31's `start_ts`): every search's `search_cutoff_ms` budget runs
/// from it.
pub fn do_union_at(
    mgr: &CollectionManager,
    req_params: &mut BTreeMap<String, String>,
    embedded: &[Map<String, Value>],
    searches: &[Value],
    remove_duplicates: bool,
    begin: std::time::Instant,
) -> ApiResult<(Value, bool)> {
    let start_ts = now_us();
    let union_params = match GlobalParams::parse(req_params) {
        Ok(g) => g,
        Err(e) => {
            return Ok((
                json!({
                    "error": format!("Error while initializing global parameters of union: {}", e.message),
                    "code": e.code,
                }),
                false,
            ));
        }
    };
    remove_global_params(req_params);
    let orig = req_params.clone();

    let empty = Map::new();
    let mut members: Vec<(Arc<crate::Collection>, ts_query::params::SearchArgs)> = Vec::new();
    let mut group_by_count = 0usize;
    for (i, search) in searches.iter().enumerate() {
        let mut search = search.clone();
        if let Some(o) = search.as_object_mut() {
            for key in ["page", "per_page", "offset", "limit", "limit_hits"] {
                o.remove(key);
            }
        }
        *req_params = orig.clone();
        let mut prepared = || -> ApiResult<(Arc<crate::Collection>, ts_query::params::SearchArgs)> {
            *req_params = merge_multi_search_params(&orig, &search, false)?;
            let p = &mut *req_params;
            let member_embedded = embedded.get(i).unwrap_or(&empty);
            let mut policy = mgr.prepare_search_params(p, member_embedded)?;
            let stopwords_set = p.get("stopwords").cloned().unwrap_or_default();
            if p.contains_key("stopwords") && mgr.stopword_set(&stopwords_set).is_err() {
                return Err(ApiError::not_found(format!("Could not find the stopword set named `{stopwords_set}`.")));
            }
            let name = p.get("collection").cloned().unwrap_or_default();
            let Some(coll) = mgr.get(&name) else {
                return Err(ApiError::not_found(format!("`{name}` collection not found.")));
            };
            // v31 (collection_manager.cpp:3622, 3637): the preset's parameters, then the parsed search, under
            // the key's join policy.
            crate::join_policy::enforce_for_params(
                member_embedded,
                &coll,
                &policy.preset_params,
                &mut policy.ctx,
                mgr,
            )?;
            let ctx = InitContext { stopwords_set, start_ts, enable_lazy_filter: false };
            let mut args = parse_search_params(p, coll.num_documents() as u32, &ctx)?;
            crate::join_policy::prepare_execution(member_embedded, &coll, p, &mut args, &mut policy.ctx, mgr)?;
            // v31 `curation_union_global_params`.
            args.page = union_params.page;
            args.per_page = union_params.per_page;
            args.offset = union_params.offset;
            args.limit_hits = args.limit_hits.min(union_params.limit_hits);
            args.union_search_index = Some(i as u32);
            args.search_begin = Some(begin);
            Ok((coll, args))
        };
        match prepared() {
            Ok((coll, args)) => {
                if args.group_limit != 0 {
                    group_by_count += 1;
                }
                members.push((coll, args));
            }
            Err(e) => return Ok((error_response(&e), false)),
        }
    }
    if group_by_count > 0 && group_by_count != searches.len() {
        return Ok((
            error_response(&ApiError::bad_request(
                "Invalid group_by searches count. All searches with union search should be uniform.",
            )),
            false,
        ));
    }
    if let Err(e) = validate_facet_params(&members, mgr) {
        return Ok((error_response(&e), false));
    }
    match run_union(mgr, &members, &union_params, remove_duplicates && group_by_count == 0) {
        Ok(v) => Ok((v, true)),
        Err(e) if e.code == 408 => Err(e),
        Err(e) => Ok((error_response(&e), true)),
    }
}

fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

/// v31 `CollectionManager::validate_facet_params`: the faceting options and each facet's definition must be the
/// same across the searches that facet.
fn validate_facet_params(
    members: &[(Arc<crate::Collection>, ts_query::params::SearchArgs)],
    peers: &CollectionManager,
) -> ApiResult<()> {
    const GENERIC: &str = " should be uniform across searches for faceting with union search.";
    let Some((_, first)) = members.first() else { return Ok(()) };
    let mut seen: HashMap<String, (String, bool)> = HashMap::new();
    for (coll, args) in members {
        if args.facet_fields.is_empty() {
            continue;
        }
        if args.facet_strategy != first.facet_strategy {
            return Err(ApiError::bad_request(format!("`facet_strategy`{GENERIC}")));
        }
        if args.simple_facet_query != first.simple_facet_query {
            return Err(ApiError::bad_request(format!("`facet_query`{GENERIC}")));
        }
        if args.facet_min_occurrence_ratio != first.facet_min_occurrence_ratio {
            return Err(ApiError::bad_request(format!("`facet_min_occurrence_ratio`{GENERIC}")));
        }
        let state = coll.state();
        let plan = crate::facets::plan(coll, &state, args, &HashMap::new(), peers)?;
        let return_parent = &plan.return_parent;
        for f in &plan.facets {
            let identity = format!("{}|ref:{}", f.field_name, f.reference_collection_name);
            let mut signature = format!(
                "{}|ref:{}|range:{}|alpha:{}|order:{}|sort:{}|topk:{}",
                f.field_name,
                f.reference_collection_name,
                u8::from(f.is_range_query),
                u8::from(f.is_sort_by_alpha),
                f.sort_order,
                f.sort_field,
                u8::from(f.is_top_k)
            );
            if f.is_range_query {
                for (upper, r) in &f.facet_range_map {
                    let _ = write!(signature, "|bucket:{upper}:{}:{}", r.lower, r.label);
                }
            }
            let should_return_parent =
                (return_parent.len() == 1 && return_parent[0] == "*") || return_parent.contains(&f.field_name);
            match seen.get(&identity) {
                Some((sig, parent)) if *sig != signature => {
                    return Err(ApiError::bad_request(format!("facet fields{GENERIC}")));
                }
                Some((_, parent)) if *parent != should_return_parent => {
                    return Err(ApiError::bad_request(format!("`facet_return_parent`{GENERIC}")));
                }
                Some(_) => {}
                None => {
                    seen.insert(identity, (signature, should_return_parent));
                }
            }
        }
    }
    Ok(())
}

/// v31 `Collection::do_union`.
fn run_union(
    mgr: &CollectionManager,
    members: &[(Arc<crate::Collection>, ts_query::params::SearchArgs)],
    g: &GlobalParams,
    remove_duplicates: bool,
) -> ApiResult<Value> {
    let grouped = members.first().is_some_and(|(_, a)| a.group_limit != 0);
    let mut total = 0usize;
    let mut found_docs = 0usize;
    let mut out_of = 0u64;
    let mut seen_collections: HashSet<u32> = HashSet::new();
    let mut ids_by_collection: HashMap<u32, RoaringBitmap> = HashMap::new();
    let mut captures: Vec<UnionCapture> = Vec::with_capacity(members.len());
    let mut request_params: Vec<Value> = Vec::new();
    let mut facet_counts: Vec<Value> = Vec::new();
    let mut first_dsf_used = false;
    let mut search_time_ms = 0u128;
    // v31 (collection.cpp:4295): each search resets `search_cutoff`; the union keeps any search's.
    let mut union_search_cutoff = false;
    // v31 cuts each search's `q` to `--max-query-len` in place (collection.cpp:2652): the request params show it.
    let max_query_len = crate::references::Peers::limits(mgr).max_query_len;
    let queries: Vec<String> =
        members.iter().map(|(_, a)| crate::limits::truncate_chars(&a.raw_query, max_query_len).to_string()).collect();
    for (i, (coll, args)) in members.iter().enumerate() {
        let mut cap = UnionCapture::default();
        let begin = std::time::Instant::now();
        let result = search_with(coll, args, mgr, Some(&mut cap))?;
        union_search_cutoff |= cap.search_cutoff;
        search_time_ms += begin.elapsed().as_millis();
        total += cap.found;
        // v31 adds `found` (the groups) here; the documents are added instead.
        found_docs += cap.found_docs;
        if seen_collections.insert(coll.id) {
            out_of += coll.num_documents();
        }
        if remove_duplicates {
            *ids_by_collection.entry(coll.id).or_default() |= &cap.ids;
        }
        request_params.push(json!({
            "collection_name": coll.name(),
            "per_page": g.per_page,
            "q": queries[i],
            "found": cap.found,
        }));
        if let Some(Value::Array(f)) = result.get("facet_counts") {
            facet_counts.extend(f.iter().cloned());
        }
        // The searches must sort alike (collection.cpp:4398).
        if i == 0 {
            first_dsf_used = cap.default_sorting_field_used;
        } else {
            check_sorts(
                &captures[0].sorts,
                &cap.sorts,
                i,
                cap.default_sorting_field_used,
                first_dsf_used,
                &coll.name(),
                &members[0].0.name(),
            )?;
        }
        captures.push(cap);
    }
    if remove_duplicates {
        total = ids_by_collection.values().map(|b| b.len() as usize).sum();
    }

    // The searches' hits into the raw and the curated topsters (collection.cpp:4487).
    let mut raw: Vec<UnionKv> = Vec::new();
    let mut curated: Vec<UnionKv> = Vec::new();
    for (i, cap) in captures.iter().enumerate() {
        let coll_id = members[i].0.id;
        for h in cap.hits.iter().take(g.fetch_size) {
            let key = if remove_duplicates {
                (u64::from(coll_id) << 32) | u64::from(h.scored.seq_id)
            } else {
                ((i as u64) << 32) | u64::from(h.scored.seq_id)
            };
            let kv = UnionKv { hit: h.clone(), search_index: i, key };
            if h.curated {
                curated.push(kv);
            } else {
                raw.push(kv);
            }
        }
    }
    let size = g.fetch_size.max(DEFAULT_TOPSTER_SIZE);
    let raw = topster(raw, size);
    let curated = topster(curated, size);
    let curated_keys: HashSet<u64> =
        if remove_duplicates { curated.iter().map(|k| k.key).collect() } else { HashSet::new() };

    // Curated hits at their positions (collection.cpp:4549).
    let mut merged: Vec<UnionKv> = Vec::with_capacity(raw.len() + curated.len());
    let mut ci = 0;
    for r in raw {
        while ci < curated.len() && (merged.len() as i64 + 1) == -curated[ci].hit.scored.scores[0] {
            merged.push(curated[ci].clone());
            ci += 1;
        }
        if curated_keys.contains(&r.key) {
            continue;
        }
        merged.push(r);
    }
    merged.extend(curated[ci..].iter().cloned());

    if union_search_cutoff && total == 0 {
        // v31 (collection.cpp:4467): cut off with nothing to return.
        return Err(ApiError::new(408, "Request Timeout"));
    }
    let mut result = Map::new();
    result.insert("found".into(), json!(total));
    result.insert("out_of".into(), json!(out_of));
    result.insert("search_time_ms".into(), json!(search_time_ms as u64));
    result.insert("page".into(), json!(g.page));
    if grouped {
        result.insert("found_docs".into(), json!(found_docs));
    }
    let end = g.fetch_size.min(merged.len());
    let mut hits: Vec<Value> = Vec::new();
    for kv in merged.iter().take(end).skip(g.offset) {
        let coll_name = members[kv.search_index].0.name();
        let decorate = |mut h: Value| {
            if let Some(o) = h.as_object_mut() {
                o.insert("search_index".into(), json!(kv.search_index));
                o.insert("collection".into(), json!(coll_name));
                if kv.hit.curated {
                    o.insert("curated".into(), json!(true));
                    o.remove("text_match");
                    o.remove("text_match_info");
                    o.remove("hybrid_search_info");
                }
            }
            h
        };
        if grouped {
            // A union group shows the group's best hit (v31 keeps one KV per group).
            let mut gh = kv.hit.hit.clone();
            let first = gh["hits"].as_array().and_then(|a| a.first().cloned()).unwrap_or(Value::Null);
            gh["hits"] = json!([decorate(first)]);
            hits.push(gh);
        } else {
            hits.push(decorate(kv.hit.hit.clone()));
        }
        // v31 sets `first_q` of a search once one of its hits is on the page (search analytics, which would
        // expand a prefix, is off): the query itself.
        request_params[kv.search_index]["first_q"] = json!(queries[kv.search_index]);
    }
    result.insert(if grouped { "grouped_hits" } else { "hits" }.into(), Value::Array(hits));
    let ratio = members.first().map_or(0.0, |(_, a)| a.facet_min_occurrence_ratio);
    result.insert(
        "facet_counts".into(),
        Value::Array(filter_dynamic_facets(merge_facet_results(facet_counts), total, ratio)),
    );
    result.insert("union_request_params".into(), Value::Array(request_params));
    result.insert("search_cutoff".into(), json!(union_search_cutoff));
    Ok(Value::Object(result))
}

/// The sort checks of `do_union` (collection.cpp:4398) for the search at `index` against the first one.
fn check_sorts(
    first: &[(String, &'static str, bool)],
    this: &[(String, &'static str, bool)],
    index: usize,
    dsf_used: bool,
    first_dsf_used: bool,
    coll_name: &str,
    first_coll_name: &str,
) -> ApiResult<()> {
    let list = |v: &[(String, &'static str, bool)]| -> String {
        if v.is_empty() {
            return "} ".into();
        }
        let joined: Vec<String> = v.iter().map(|(n, t, _)| format!("`{n}: {t}`")).collect();
        joined.join(", ") + "}"
    };
    if first.len() != this.len() {
        let mut m = format!(
            "Expected size of `sort_by` parameter of all searches to be equal. The first union search sorts on {{{}",
            list(first)
        );
        if !first.is_empty() {
            m.push(' ');
        }
        let _ = write!(m, "but the search at index `{index}` sorts on {{");
        if this.is_empty() {
            m.push_str("}.");
        } else {
            m.push_str(&list(this));
            m.push('.');
        }
        return Err(ApiError::bad_request(m));
    }
    let order = |asc: bool| if asc { "ASC" } else { "DESC" };
    for (f, t) in first.iter().zip(this.iter()) {
        if f.1 != t.1 {
            let hint = if dsf_used && first_dsf_used {
                format!(
                    " Both `{coll_name}` and `{first_coll_name}` collections have declared a default sorting field of different type. Since union expects the searches to sort_by on the same type of fields, default sorting fields of the collections should be removed."
                )
            } else if dsf_used {
                format!(
                    " `{coll_name}` collection has declared a default sorting field of different type. Since union expects the searches to sort_by on the same type of fields, default sorting field of the collection should be removed."
                )
            } else if first_dsf_used {
                format!(
                    " `{first_coll_name}` collection has declared a default sorting field of different type. Since union expects the searches to sort_by on the same type of fields, default sorting field of the collection should be removed."
                )
            } else {
                String::new()
            };
            return Err(ApiError::bad_request(format!(
                "Expected type of `{}` sort_by ({}) at search index `{index}` to be the same as the type of `{}` sort_by ({}) at search index `0`.{hint}",
                t.0, t.1, f.0, f.1
            )));
        }
        if f.2 != t.2 {
            return Err(ApiError::bad_request(format!(
                "Expected order of `{}` sort_by ({}) at search index `{index}` to be the same as the order of `{}` sort_by ({}) at search index `0`.",
                t.0,
                order(t.2),
                f.0,
                order(f.2)
            )));
        }
    }
    Ok(())
}

/// v31 `Collection::merge_facet_results`: the searches' facets by field (or `merge_key`), each value's counts
/// added up, sorted again; fields in libstdc++'s `unordered_map` order.
fn merge_facet_results(facets: Vec<Value>) -> Vec<Value> {
    let mut by_field: CxxUnorderedMap<Map<String, Value>> = CxxUnorderedMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut fields: HashMap<String, Map<String, Value>> = HashMap::new();
    for fc in &facets {
        let field_name = fc["field_name"].as_str().unwrap_or("").to_string();
        let merge_key = fc.get("merge_key").and_then(Value::as_str).map_or_else(|| field_name.clone(), str::to_string);
        let is_dynamic = fc.get("is_dynamic").and_then(Value::as_bool).unwrap_or(false);
        for count in fc["counts"].as_array().into_iter().flatten() {
            match fields.get_mut(&merge_key) {
                None => {
                    let mut m = Map::new();
                    m.insert("counts".into(), json!([]));
                    m.insert("field_name".into(), json!(field_name));
                    m.insert("sampled".into(), fc.get("sampled").cloned().unwrap_or(Value::Null));
                    m.insert("is_sortby_alpha".into(), fc.get("is_sortby_alpha").cloned().unwrap_or(Value::Null));
                    m.insert("sort_order".into(), fc.get("sort_order").cloned().unwrap_or(Value::Null));
                    m.insert("is_dynamic".into(), json!(is_dynamic));
                    fields.insert(merge_key.clone(), m);
                    order.push(merge_key.clone());
                }
                Some(m) => {
                    let d = m["is_dynamic"].as_bool().unwrap_or(false) && is_dynamic;
                    m.insert("is_dynamic".into(), json!(d));
                }
            }
            if let Some(Value::Array(c)) = fields.get_mut(&merge_key).and_then(|m| m.get_mut("counts")) {
                c.push(count.clone());
            }
        }
    }
    for key in order {
        let mut m = fields.remove(&key).expect("collected");
        // Same values added up (by the value's text).
        let mut seen: Vec<(String, Value)> = Vec::new();
        for item in m["counts"].as_array().cloned().unwrap_or_default() {
            let v = item["value"].as_str().map_or_else(|| item["value"].to_string(), str::to_string);
            match seen.iter_mut().find(|(k, _)| *k == v) {
                Some((_, e)) => {
                    let c = e["count"].as_u64().unwrap_or(0) + item["count"].as_u64().unwrap_or(0);
                    e["count"] = json!(c);
                }
                None => seen.push((v, item)),
            }
        }
        let mut counts: Vec<Value> = seen.into_iter().map(|(_, v)| v).collect();
        if m["is_sortby_alpha"].as_bool().unwrap_or(false) {
            let asc = m["sort_order"] == "asc";
            counts.sort_by(|a, b| {
                let (x, y) = (json_str(&a["value"]), json_str(&b["value"]));
                if asc { x.cmp(&y) } else { y.cmp(&x) }
            });
        } else {
            // Count, then the shorter value, then the value, all descending.
            counts.sort_by(|a, b| {
                let key = |v: &Value| {
                    (v["count"].as_u64().unwrap_or(0), u64::MAX - json_len(&v["value"]) as u64, json_str(&v["value"]))
                };
                key(b).cmp(&key(a))
            });
        }
        m.insert("stats".into(), json!({"total_values": counts.len()}));
        m.insert("counts".into(), Value::Array(counts));
        by_field.insert(key, m);
    }
    by_field.into_ordered().into_iter().map(|(_, m)| Value::Object(m)).collect()
}

/// A facet value as nlohmann compares it (strings by text).
fn json_str(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

/// nlohmann's `size()` of a facet value: 1 for a scalar.
fn json_len(v: &Value) -> usize {
    match v {
        Value::Array(a) => a.len(),
        Value::Object(o) => o.len(),
        Value::Null => 0,
        _ => 1,
    }
}

/// v31 `filter_dynamic_facets_by_occurrence`.
fn filter_dynamic_facets(facets: Vec<Value>, found: usize, ratio: f32) -> Vec<Value> {
    let mut out = Vec::new();
    for mut fc in facets {
        let dynamic = fc.get("is_dynamic").and_then(Value::as_bool).unwrap_or(false);
        if let Some(o) = fc.as_object_mut() {
            o.remove("is_dynamic");
        }
        if !dynamic || ratio <= 0.0 || found == 0 {
            out.push(fc);
            continue;
        }
        let counts: Vec<Value> = fc["counts"].as_array().map_or_default(|c| {
            c.iter().filter(|x| x["count"].as_u64().unwrap_or(0) as f32 / found as f32 >= ratio).cloned().collect()
        });
        if !counts.is_empty() {
            fc["stats"]["total_values"] = json!(counts.len());
            fc["counts"] = Value::Array(counts);
            out.push(fc);
        }
    }
    out
}
