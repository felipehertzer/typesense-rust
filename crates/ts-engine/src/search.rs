//! One search on one collection: v31 `CollectionManager::do_search` (src/collection_manager.cpp:3277),
//! `Collection::search` / `init_index_search_args` (src/collection.cpp:3552, 2637) and the result assembly
//! (collection.cpp:3839–4030). Wildcard queries, facets and group_by for now; text search is next.

use crate::collection::Collection;
use crate::curation::{self, Curated};
use crate::facets;
use crate::flatten;
use crate::hybrid;
use crate::include::IncludeContext;
use crate::prune;
use crate::references::Peers;
use roaring::RoaringBitmap;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;
use ts_query::params::{
    DropTokensParam, TokenOrdering, parse_drop_tokens_mode, parse_vector_query, parse_vector_query_with,
};
use ts_query::params::{EvalMode, InitContext, SearchArgs, parse_search_params, validate_search_args};
use ts_schema::{ApiError, ApiResult};
use ts_search::group::{self, GroupSpec};
use ts_search::highlight::{self, HighlightItem, Highlighter};
use ts_search::rank::{self, SortKind, SortSpec};
use ts_search::text::{self, FIELD_MAX_WEIGHT, ParsedQuery, SearchField, TextOptions, TextSearch, TokenOrder};

/// v31 `Index::DEFAULT_TOPSTER_SIZE`.
const DEFAULT_TOPSTER_SIZE: usize = 250;

/// Below this many documents, scoring them all is as quick as weighing their blocks first.
const BLOCK_RANKING_MIN: u64 = 4 * ts_index::columns::BOUND_BLOCK as u64;

fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

/// `time(nullptr)` as v31's random sort seeds it.
fn now_secs() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32)
}

/// v31's text-match and vector-distance bucketing (collection.cpp:3640) on results in rank order (groups
/// by their best document).
fn apply_buckets<T>(items: &mut Vec<T>, head: impl Fn(&T) -> rank::Scored, sorts: &[SortSpec]) {
    let reorder = |items: &mut Vec<T>, order: Vec<usize>| {
        let mut slots: Vec<Option<T>> = std::mem::take(items).into_iter().map(Some).collect();
        *items = order.into_iter().filter_map(|i| slots[i].take()).collect();
    };
    if let Some(s) =
        sorts.iter().find(|s| matches!(s.kind, SortKind::TextMatch) && (s.buckets > 0 || s.bucket_size > 0))
    {
        let heads: Vec<rank::Scored> = items.iter().map(&head).collect();
        if let Some(order) =
            rank::bucket_order(&heads, |h| usize::try_from(h.match_score_index).ok(), s.buckets, s.bucket_size)
        {
            reorder(items, order);
        }
    }
    let vector =
        sorts.iter().position(|s| matches!(s.kind, SortKind::VectorDistance) && (s.buckets > 0 || s.bucket_size > 0));
    if let Some(p) = vector {
        let heads: Vec<rank::Scored> = items.iter().map(&head).collect();
        if let Some(order) = rank::bucket_order(&heads, |_| Some(p), sorts[p].buckets, sorts[p].bucket_size) {
            reorder(items, order);
        }
    }
}

/// `apply_buckets` on ranked results with a curation rule's diversity (collection.cpp:3640-3698): the top
/// `diversity_limit` results picked by MMR first (v31 `populate_result_kvs`), then the text-match buckets, each
/// bucket that starts within the limit picked by MMR on its own (`diversify_text_score_buckets`).
fn apply_buckets_diversified(
    ranked: &mut Vec<rank::Scored>,
    sorts: &[SortSpec],
    ix: &ts_index::Index,
    d: &curation::Diversity,
) -> ApiResult<()> {
    let reorder = |slice: &mut [rank::Scored], order: Vec<usize>| {
        let copy: Vec<rank::Scored> = slice.to_vec();
        for (k, i) in order.into_iter().enumerate() {
            slice[k] = copy[i];
        }
    };
    let limit = ranked.len().min(d.limit);
    let picked = mmr_pick(ix, d, &ranked[..limit])?;
    reorder(&mut ranked[..limit], picked);
    if let Some(s) =
        sorts.iter().find(|s| matches!(s.kind, SortKind::TextMatch) && (s.buckets > 0 || s.bucket_size > 0))
    {
        let heads: Vec<rank::Scored> = ranked.clone();
        if let Some(order) =
            rank::bucket_order(&heads, |h| usize::try_from(h.match_score_index).ok(), s.buckets, s.bucket_size)
        {
            let n = heads.len().min(DEFAULT_TOPSTER_SIZE);
            let block_len = if s.buckets > 0 { n.div_ceil(s.buckets) } else { s.bucket_size };
            *ranked = order.iter().map(|&i| heads[i]).collect();
            let mut bounds: Vec<(usize, usize)> = Vec::new();
            let (mut prev, mut start) = (0usize, 0usize);
            for (i, &orig) in order.iter().take(n).enumerate() {
                let key = orig / block_len.max(1);
                if key != prev && i <= limit {
                    bounds.push((start, i));
                    prev = key;
                    start = i;
                }
            }
            bounds.push((start, n));
            for (s, e) in bounds {
                if e > s {
                    let picked = mmr_pick(ix, d, &ranked[s..e])?;
                    reorder(&mut ranked[s..e], picked);
                }
            }
        }
    }
    let rest: Vec<SortSpec> = sorts.iter().filter(|s| !matches!(s.kind, SortKind::TextMatch)).cloned().collect();
    apply_buckets(ranked, |r| *r, &rest);
    Ok(())
}

/// A sort's order and missing-values setting, for a spec whose kind is set next.
fn spec_like(asc: bool, missing: rank::Missing) -> SortSpec {
    SortSpec { asc, missing, ..SortSpec::new(SortKind::SeqId, asc) }
}

/// `StringUtils::split(s, out, delim)`: pieces trimmed of spaces, empty ones dropped.
fn split_trim<'a>(s: &'a str, delim: &str) -> Vec<&'a str> {
    s.split(delim).map(|p| p.trim_matches(' ')).filter(|p| !p.is_empty()).collect()
}

/// `name(buckets: N)` / `name(bucket_size: N)` of `_text_match` and `_vector_distance`.
fn bucket_config(config: &str, what: &str) -> ApiResult<(usize, usize)> {
    let parts = split_trim(config, ":");
    if parts.len() != 2 || (parts[0] != "buckets" && parts[0] != "bucket_size") {
        return Err(ApiError::bad_request(format!("Invalid sorting parameter passed for {what}.")));
    }
    if !crate::cnum::is_uint32(parts[1]) {
        return Err(ApiError::bad_request(format!(
            "Invalid value passed for {what} `buckets` or `bucket_size` configuration."
        )));
    }
    let n = crate::cnum::atoll(parts[1]).max(0) as usize;
    Ok(if parts[0] == "buckets" { (n, 0) } else { (0, n) })
}

/// The parameters of `field(missing_values: …, func: …, origin: …, scale: …, offset: …, decay: …)`.
struct FieldSortParams {
    missing: rank::Missing,
    func: Option<rank::DecayFunc>,
    origin: i64,
    scale: i64,
    offset: i64,
    decay: f32,
}

/// v31's parsing of a geo sort (collection.cpp:2264): `lat, lng` and at most one of `exclude_radius: N km|mi`
/// or `precision: N km|mi`.
fn geo_sort_params(inner: &str, field: &str) -> ApiResult<rank::GeoSort> {
    let error = || ApiError::bad_request(format!("Bad syntax for sorting field `{field}`"));
    let parts = split_trim(inner, ",");
    if parts.len() != 2 && parts.len() != 3 {
        return Err(error());
    }
    let is_float = |s: &str| s.parse::<f64>().is_ok_and(f64::is_finite) && !s.ends_with('.');
    if !is_float(parts[0]) || !is_float(parts[1]) {
        return Err(error());
    }
    let (mut exclude_radius, mut precision) = (0i64, 0i64);
    if parts.len() == 3 {
        let is_exclude = if parts[2].starts_with("exclude_radius") {
            true
        } else if parts[2].starts_with("precision") {
            false
        } else {
            return Err(error());
        };
        let param = split_trim(parts[2], ":");
        if param.len() != 2 || param[1].len() < 2 {
            return Err(error());
        }
        let unit = &param[1][param[1].len() - 2..];
        if unit != "km" && unit != "mi" {
            return Err(ApiError::bad_request("Sort field's parameter unit must be either `km` or `mi`."));
        }
        let dist = split_trim(param[1], unit);
        if dist.len() != 1 || !is_float(dist[0]) {
            return Err(error());
        }
        let v = dist[0].parse::<f32>().unwrap_or(0.0);
        // `std::stof(x) * 1000` in float, `* 1609.34` in double, into an int32.
        let meters = if unit == "km" { (v * 1000.0) as i32 } else { (f64::from(v) * 1609.34) as i32 };
        if meters <= 0 {
            return Err(ApiError::bad_request("Sort field's parameter must be a positive number."));
        }
        if is_exclude {
            exclude_radius = i64::from(meters);
        } else {
            precision = i64::from(meters);
        }
    }
    let packed = ts_index::geo::pack(parts[0].parse().unwrap_or(0.0), parts[1].parse().unwrap_or(0.0));
    Ok(rank::GeoSort { field: field.to_string(), point: ts_index::geo::unpack(packed), exclude_radius, precision })
}

/// v31's parsing of a non-geo field sort's parameters (collection.cpp:2193).
fn field_sort_params(params: &str, field: &str) -> ApiResult<FieldSortParams> {
    let error = || ApiError::bad_request(format!("Bad syntax for sorting field `{field}`"));
    let mut p = FieldSortParams {
        missing: rank::Missing::Normal,
        func: None,
        origin: i64::MAX,
        scale: i64::MAX,
        offset: 0,
        decay: 0.5,
    };
    for value_param in split_trim(params, ",") {
        let parts = split_trim(value_param, ":");
        if parts.len() != 2 {
            return Err(error());
        }
        let (k, v) = (parts[0], parts[1]);
        match k {
            "func" => {
                p.func = Some(match v {
                    "gauss" => rank::DecayFunc::Gauss,
                    "exp" => rank::DecayFunc::Exp,
                    "linear" => rank::DecayFunc::Linear,
                    "diff" => rank::DecayFunc::Diff,
                    _ => {
                        return Err(ApiError::bad_request(format!(
                            "Bad syntax. Not a valid decay function key `{v}`."
                        )));
                    }
                });
            }
            "scale" => {
                if !crate::cnum::is_integer(v) || v == "0" {
                    return Err(ApiError::bad_request("sort_by: scale param should be non-zero integer."));
                }
                p.scale = crate::cnum::atoll(v);
            }
            "origin" => {
                if !crate::cnum::is_integer(v) {
                    return Err(ApiError::bad_request("sort_by: origin param should be integer."));
                }
                p.origin = crate::cnum::atoll(v);
            }
            "offset" => {
                if !crate::cnum::is_integer(v) {
                    return Err(ApiError::bad_request("sort_by: offset param should be integer."));
                }
                p.offset = crate::cnum::atoll(v);
            }
            "decay" => {
                if !crate::cnum::is_float(v) {
                    return Err(ApiError::bad_request("sort_by: decay param should be float."));
                }
                let val = crate::cnum::stof(v);
                if !(0.0..=1.0).contains(&val) {
                    return Err(ApiError::bad_request("sort_by: decay param should be float in range [0.0, 1.0]."));
                }
                p.decay = val;
            }
            "missing_values" => {
                p.missing = match v {
                    "first" => rank::Missing::First,
                    "last" => rank::Missing::Last,
                    "normal" => rank::Missing::Normal,
                    _ => return Err(error()),
                };
            }
            _ => return Err(error()),
        }
    }
    use rank::DecayFunc::*;
    match p.func {
        Some(f @ (Linear | Exp | Gauss)) if p.origin == i64::MAX || p.scale == i64::MAX => {
            let name = match f {
                Linear => "linear",
                Exp => "exp",
                _ => "gauss",
            };
            Err(ApiError::bad_request(format!(
                "Bad syntax. origin and scale are mandatory params for decay function {name}"
            )))
        }
        Some(Diff) if p.origin == i64::MAX => {
            Err(ApiError::bad_request("Bad syntax. origin param is mandatory for diff function."))
        }
        None if p.origin != i64::MAX => Err(ApiError::bad_request("Bad syntax. Missing param `func`.")),
        _ => Ok(p),
    }
}

/// `_vector_query(field:([…], …))` (collection.cpp:1994): the query vector, prepared for the field.
fn sort_vector_query(
    coll: &Collection,
    state: &crate::collection::SchemaState,
    vector_query: &str,
    query: &str,
    a: &SearchArgs,
    peers: &dyn Peers,
) -> ApiResult<SortKind> {
    if vector_query.is_empty() {
        return Err(ApiError::bad_request("The vector query in sort_by is empty."));
    }
    let vq = parse_vector_query(vector_query, true).map_err(|e| ApiError::bad_request(e.message))?;
    // v31 `parse_vector_query_str` checks a `distance_threshold` against the field while parsing.
    if vq.distance_threshold_given {
        let Some(f) = state.search_field(&vq.field_name) else {
            return Err(ApiError::bad_request(format!(
                "Malformed vector query string: could not find a field named `{}`.",
                vq.field_name
            )));
        };
        if f.vec_dist == ts_schema::VecDist::Cosine && !(0.0..=2.0).contains(&vq.distance_threshold) {
            return Err(ApiError::bad_request(
                "Malformed vector query string: `distance_threshold` parameter must be a float between 0.0-2.0.",
            ));
        }
    }
    let Some(f) = state.search_field(&vq.field_name).filter(|f| f.num_dim > 0) else {
        return Err(ApiError::bad_request(format!(
            "Could not find a field named `{}` in vector index.",
            vq.field_name
        )));
    };
    let is_embedding = !f.embed.is_null();
    let mut values = vq.values.clone();
    if let Some(id) = &vq.id {
        values = document_vector(coll, state, id, &vq.field_name)?.1;
    }
    if !vq.queries.is_empty() {
        if !is_embedding {
            return Err(ApiError::bad_request("`queries` parameter is only supported for auto-embedding fields."));
        }
        let embeddings = vq
            .queries
            .iter()
            .map(|q| embed_query(state, &vq.field_name, q, a, false, peers))
            .collect::<ApiResult<Vec<_>>>()?;
        let mut combined = vec![0f32; f.num_dim];
        for (i, e) in embeddings.iter().enumerate() {
            let w = if vq.query_weights.is_empty() { 1.0 } else { vq.query_weights[i] };
            for (c, x) in combined.iter_mut().zip(e) {
                *c += x * w;
            }
        }
        if vq.query_weights.is_empty() {
            for c in &mut combined {
                *c /= embeddings.len() as f32;
            }
        }
        values = combined;
    }
    if values.is_empty() && is_embedding {
        values = embed_query(state, &vq.field_name, query, a, false, peers)?;
    }
    let ix = coll.index();
    let Some(vf) = ix.vectors.get(&vq.field_name) else {
        return Err(ApiError::bad_request(format!("Field `{}` does not have a vector index.", vq.field_name)));
    };
    if values.len() != f.num_dim {
        return Err(ApiError::bad_request(format!(
            "Query field `{}` must have {} dimensions.",
            vq.field_name, f.num_dim
        )));
    }
    Ok(SortKind::VectorQuery {
        field: vq.field_name.clone(),
        query: vf.prepare_query(&values),
        distance_threshold: vq.distance_threshold,
    })
}

/// v31 `validate_and_standardize_sort_fields` (collection.cpp:1834) for the search's `sort_by`.
fn standardize_sort(
    coll: &Collection,
    a: &SearchArgs,
    is_wildcard: bool,
    is_vector: bool,
    peers: &dyn Peers,
    joined: &std::collections::HashMap<String, RoaringBitmap>,
    within: Option<&RoaringBitmap>,
) -> ApiResult<Vec<SortSpec>> {
    standardize_sort_fields(coll, &a.sort_fields, a, is_wildcard, is_vector, peers, false, joined, within)
}

/// The `sort_by` of a reference include (`$Coll(..., sort_by: …)`), standardized against `coll` as v31's
/// `process_ref_include_fields_sort` does (collection.cpp:8949): no query, no defaults added.
pub(crate) fn standardize_include_sort(
    coll: &Collection,
    sort_fields: &[ts_query::params::SortBy],
    peers: &dyn Peers,
) -> ApiResult<Vec<SortSpec>> {
    let ctx = ts_query::params::InitContext { stopwords_set: String::new(), start_ts: 0, enable_lazy_filter: false };
    let a = SearchArgs::defaults(String::new(), &ctx);
    standardize_sort_fields(coll, sort_fields, &a, false, false, peers, false, &std::collections::HashMap::new(), None)
}

/// `validate_and_standardize_sort_fields` over `sort_fields`; `is_reference` for the inner sort of
/// `$Coll(...)`, validated against `Coll` and given no defaults. `within`: the documents the search's filter
/// matched, the only ones an `_eval` expression is read among when that gives the same scores.
#[allow(clippy::too_many_arguments)]
fn standardize_sort_fields(
    coll: &Collection,
    sort_fields: &[ts_query::params::SortBy],
    a: &SearchArgs,
    is_wildcard: bool,
    is_vector: bool,
    peers: &dyn Peers,
    is_reference: bool,
    joined: &std::collections::HashMap<String, RoaringBitmap>,
    within: Option<&RoaringBitmap>,
) -> ApiResult<Vec<SortSpec>> {
    let state = coll.state();
    let mut out: Vec<SortSpec> = Vec::new();
    let mut eval_count = 0;
    for s in sort_fields {
        let name = s.name.as_str();
        if name.starts_with('$') {
            let paren = name.find('(').unwrap_or(name.len());
            let ref_name = &name[1..paren];
            let Some(ref_coll) = peers.collection(ref_name) else {
                return Err(ApiError::bad_request(format!(
                    "Referenced collection `{ref_name}` in `sort_by` not found."
                )));
            };
            let canonical = ref_coll.name();
            let inner = name.get(paren + 1..name.len().saturating_sub(1)).unwrap_or("");
            let Some(ref_fields) = ts_query::params::parse_sort_by(inner) else {
                return Err(ApiError::bad_request("Reference `sort_by` is malformed."));
            };
            let no_joins = std::collections::HashMap::new();
            let inner_specs = standardize_sort_fields(
                &ref_coll,
                &ref_fields,
                a,
                is_wildcard,
                is_vector,
                peers,
                true,
                &no_joins,
                None,
            )
            .map_err(|e| ApiError::new(e.code, format!("Referenced collection `{canonical}`: {}", e.message)))?;
            for c in &s.nested_join_collection_names {
                if peers.collection(c).is_none() {
                    return Err(ApiError::bad_request(format!("Referenced collection `{c}` in `sort_by` not found.")));
                }
            }
            for spec in inner_specs {
                if !matches!(
                    spec.kind,
                    SortKind::Numeric(_)
                        | SortKind::Str(_)
                        | SortKind::Eval { .. }
                        | SortKind::Geo(_)
                        | SortKind::VectorQuery { .. }
                        | SortKind::Random(_)
                ) {
                    // TODO(Phase 5): decay sorts inside a reference sort.
                    return Err(ApiError::bad_request(format!("Sorting on `{name}` is not available yet.")));
                }
                let path = if s.is_nested_join_sort_by() { s.nested_join_collection_names.as_slice() } else { &[] };
                let r = crate::refsort::RefSort::new(
                    coll,
                    ref_coll.clone(),
                    spec.kind,
                    spec.asc,
                    spec.missing,
                    joined,
                    peers,
                    path,
                    crate::references::join_field(ref_name, peers),
                );
                out.push(SortSpec {
                    kind: SortKind::Reference(std::sync::Arc::new(r)),
                    ..spec_like(spec.asc, spec.missing)
                });
            }
            continue;
        }
        // `_eval` and a bare `_rand` keep their order as given, unchecked (v31 `continue`s before the check).
        if name == "_eval" {
            let mut exprs = Vec::with_capacity(s.eval_expressions.len());
            for (i, e) in s.eval_expressions.iter().enumerate() {
                if e.is_empty() {
                    return Err(ApiError::bad_request("The eval expression in sort_by is empty."));
                }
                // Only the search's matches are ranked, so an expression is read among them when that scores
                // them the same: over the whole index, a phrase of common words cost seconds for a few hundred hits.
                let among = match within {
                    Some(w) => coll.filter_among(e, peers, a.validate_field_names, w),
                    None => Ok(None),
                };
                let ids = among
                    .and_then(|ids| match ids {
                        Some(ids) => Ok(ids),
                        None => coll.filter_ids(e, peers, a.validate_field_names),
                    })
                    .map_err(|err| ApiError::new(err.code, "Error parsing eval expression in sort_by clause."))?;
                exprs.push((ids, s.eval_scores.get(i).copied().unwrap_or(1)));
            }
            eval_count += 1;
            out.push(SortSpec::new(
                SortKind::Eval { exprs, sum: s.eval_mode == EvalMode::SumMatches },
                s.order == "ASC",
            ));
            continue;
        }
        if name == "_rand" {
            out.push(SortSpec::new(
                SortKind::Random(std::sync::Arc::new(rank::RandomSort::new(now_secs()))),
                s.order == "ASC",
            ));
            continue;
        }
        let mut spec_name = name.to_string();
        let mut kind = None;
        let mut spec = SortSpec::new(SortKind::SeqId, false);
        let mut field_params = None;
        if name.ends_with(')') {
            let paren = name.find('(').unwrap_or(name.len());
            let actual = &name[..paren];
            let inner = name.get(paren + 1..name.len() - 1).unwrap_or("");
            match actual {
                "_text_match" => {
                    (spec.buckets, spec.bucket_size) = bucket_config(inner, "_text_match")?;
                    kind = Some(SortKind::TextMatch);
                }
                "_vector_query" => kind = Some(sort_vector_query(coll, &state, inner, &a.raw_query, a, peers)?),
                "_rand" => {
                    let mut seed = now_secs();
                    if !inner.is_empty() {
                        if inner.starts_with('-') || !crate::cnum::is_uint32(inner) {
                            return Err(ApiError::bad_request("Only positive integer seed value is allowed."));
                        }
                        seed = crate::cnum::atoll(inner) as u32;
                    }
                    kind = Some(SortKind::Random(std::sync::Arc::new(rank::RandomSort::new(seed))));
                }
                "_vector_distance" => {
                    (spec.buckets, spec.bucket_size) = bucket_config(inner, "_vector_distance")?;
                    kind = Some(SortKind::VectorDistance);
                }
                _ => {
                    let Some(f) = state.search_field(actual) else {
                        if !a.validate_field_names {
                            continue;
                        }
                        return Err(ApiError::not_found(format!(
                            "Could not find a field named `{actual}` in the schema for sorting."
                        )));
                    };
                    if f.is_geopoint() {
                        let geo = geo_sort_params(inner, actual)?;
                        if !(f.sort && f.index) {
                            if !a.validate_field_names {
                                continue;
                            }
                            return Err(ApiError::not_found(format!(
                                "Could not find a field named `{actual}` in the schema for sorting."
                            )));
                        }
                        kind = Some(SortKind::Geo(geo));
                    } else {
                        field_params = Some(field_sort_params(inner, actual)?);
                    }
                }
            }
            spec_name = actual.to_string();
        }
        let kind = match kind {
            Some(k) => k,
            None => match spec_name.as_str() {
                "_text_match" => SortKind::TextMatch,
                "_seq_id" => SortKind::SeqId,
                "_group_found" => SortKind::GroupFound,
                // v31 takes it as given, its index left at 0 (collection.cpp:1953).
                "_union_search_index" => SortKind::UnionSearchIndex(0),
                "_vector_distance" => SortKind::VectorDistance,
                field_name => {
                    let Some(f) = state.search_field(field_name).filter(|f| f.sort && f.index) else {
                        if !a.validate_field_names {
                            continue;
                        }
                        return Err(ApiError::not_found(format!(
                            "Could not find a field named `{field_name}` in the schema for sorting."
                        )));
                    };
                    if let Some(p) = &field_params {
                        spec.missing = p.missing;
                    }
                    match &field_params {
                        _ if f.is_string() => SortKind::Str(field_name.to_string()),
                        Some(FieldSortParams { func: Some(func), origin, scale, offset, decay, .. }) => {
                            SortKind::Decay(rank::Decay {
                                field: field_name.to_string(),
                                func: *func,
                                origin: *origin,
                                scale: *scale,
                                offset: *offset,
                                decay: *decay,
                                failed: Default::default(),
                            })
                        }
                        _ => SortKind::Numeric(field_name.to_string()),
                    }
                }
            },
        };
        if matches!(kind, SortKind::GroupFound) && a.group_by_fields.is_empty() {
            return Err(ApiError::not_found("group_by parameters should not be empty when using sort_by group_found"));
        }
        if matches!(kind, SortKind::VectorDistance) && !is_vector {
            return Err(ApiError::not_found(
                "sort_by vector_distance is only supported for vector queries, semantic search and hybrid search.",
            ));
        }
        let order = s.order.to_ascii_uppercase();
        if order != "ASC" && order != "DESC" {
            return Err(ApiError::bad_request(format!("Order for field` {spec_name}` should be either ASC or DESC.")));
        }
        spec.kind = kind;
        spec.asc = order == "ASC";
        out.push(spec);
    }
    if is_reference {
        if eval_count > 1 {
            return Err(ApiError::new(422, "Only one sorting eval expression is allowed."));
        }
        return Ok(out);
    }
    let has = |k: fn(&SortKind) -> bool, v: &[SortSpec]| v.iter().any(|s| k(&s.kind));
    // In a union, the search index ranks above the document's seq_id (collection.cpp:2421).
    let union_index = a.union_search_index;
    let push_union = |out: &mut Vec<SortSpec>, i: u32| {
        out.push(SortSpec::new(SortKind::UnionSearchIndex(i), true));
        out.push(SortSpec::new(SortKind::SeqId, false));
    };
    if out.is_empty() {
        if !is_wildcard {
            out.push(SortSpec::new(SortKind::TextMatch, false));
        }
        if is_vector {
            out.push(SortSpec::new(SortKind::VectorDistance, true));
        }
        let dsf = &state.schema.default_sorting_field;
        if !dsf.is_empty() {
            let Some(f) = state.search_field(dsf).filter(|f| f.index) else {
                return Err(ApiError::bad_request(
                    "Default sorting field not found in the schema or it has been marked as a non-indexed field.",
                ));
            };
            let kind = if f.is_string() { SortKind::Str(dsf.clone()) } else { SortKind::Numeric(dsf.clone()) };
            out.push(SortSpec::new(kind, false));
        } else if union_index.is_none() {
            out.push(SortSpec::new(SortKind::SeqId, false));
        }
        if let Some(i) = union_index
            && out.len() < 2
        {
            push_union(&mut out, i);
        }
    }
    // A boolean search ordered by `sort_by` alone (not in v31) is a filter with an order: the text match is not
    // appended as a tie-break, which would score every match. `_text_match` in `sort_by` still asks for it.
    let boolean_ordered = !a.boolean_query.trim().is_empty() && matches!(a.raw_query.trim(), "" | "*");
    if !has(|k| matches!(k, SortKind::TextMatch), &out) && !is_wildcard && !boolean_ordered && out.len() < 3 {
        out.push(SortSpec::new(SortKind::TextMatch, false));
    }
    // Only a semantic search (wildcard with a vector query) gets `_vector_distance` appended.
    if !has(|k| matches!(k, SortKind::VectorDistance), &out) && is_vector && is_wildcard && out.len() < 3 {
        out.push(SortSpec::new(SortKind::VectorDistance, true));
    }
    if let Some(i) = union_index
        && !has(|k| matches!(k, SortKind::UnionSearchIndex(_)), &out)
        && out.len() < 2
    {
        push_union(&mut out, i);
    }
    if out.len() > 3 {
        return Err(ApiError::new(422, "Only upto 3 sort_by fields can be specified."));
    }
    if eval_count > 1 {
        return Err(ApiError::new(422, "Only one sorting eval expression is allowed."));
    }
    Ok(out)
}

/// The parsed request plus what `do_search` adds around `Collection::search`.
pub fn do_search(
    coll: &Collection,
    params: &std::collections::BTreeMap<String, String>,
    peers: &dyn Peers,
) -> ApiResult<Value> {
    do_search_args(coll, params, peers).map(|(v, _)| v)
}

/// `do_search` and the arguments it parsed.
pub fn do_search_args(
    coll: &Collection,
    params: &std::collections::BTreeMap<String, String>,
    peers: &dyn Peers,
) -> ApiResult<(Value, SearchArgs)> {
    do_search_args_policy(coll, params, peers, None)
}

/// `do_search_args` under an API key's join policy (the embedded parameters and the state
/// `CollectionManager::prepare_search_params` left): the preset's parameters checked once the collection is
/// known, then the policy attached to the parsed arguments (collection_manager.cpp:3328, 3341).
pub fn do_search_args_policy(
    coll: &Collection,
    params: &std::collections::BTreeMap<String, String>,
    peers: &dyn Peers,
    policy: Option<(&Map<String, Value>, &mut crate::join_policy::SearchPolicy)>,
) -> ApiResult<(Value, SearchArgs)> {
    let begin = Instant::now();
    // v31 `get_stopword_set` (collection_manager.cpp:3258), before the parameters are read.
    let stopwords_set = params.get("stopwords").cloned().unwrap_or_default();
    if params.contains_key("stopwords") && peers.stopwords(&stopwords_set).is_none() {
        return Err(ApiError::not_found(format!("Could not find the stopword set named `{stopwords_set}`.")));
    }
    let mut policy = policy;
    if let Some((embedded, p)) = policy.as_mut() {
        crate::join_policy::enforce_for_params(embedded, coll, &p.preset_params, &mut p.ctx, peers)?;
    }
    let ctx = InitContext { stopwords_set, start_ts: now_us(), enable_lazy_filter: false };
    let mut args = parse_search_params(params, coll.num_documents() as u32, &ctx)?;
    if let Some((embedded, p)) = policy.as_mut() {
        crate::join_policy::prepare_execution(embedded, coll, params, &mut args, &mut p.ctx, peers)?;
    }
    let mut result = search(coll, &args, peers)?;
    if !args.exclude_fields.contains("search_time_ms") {
        result.insert("search_time_ms".into(), json!(begin.elapsed().as_millis() as u64));
    }
    if args.page == 0 && args.offset != 0 {
        result.insert("offset".into(), json!(args.offset));
    } else {
        result.insert("page".into(), json!(if args.page == 0 { 1 } else { args.page }));
    }
    Ok((Value::Object(result), args))
}

/// v31 `Collection::search(collection_search_args_t&)`.
pub fn search(coll: &Collection, a: &SearchArgs, peers: &dyn Peers) -> ApiResult<Map<String, Value>> {
    search_with(coll, a, peers, None)
}

/// One hit of a union member: its JSON (a group's, under group_by), its sort scores and whether it is curated.
#[derive(Debug, Clone)]
pub struct UnionHit {
    pub hit: Value,
    pub scored: rank::Scored,
    pub curated: bool,
}

/// What a union takes from each of its searches (v31 reads them off the search's `search_args`).
#[derive(Debug, Default)]
pub struct UnionCapture {
    /// The first `fetch_size` hits (raw and curated, in the search's order).
    pub hits: Vec<UnionHit>,
    /// Every match, curated ones included (v31 `union_result_seq_ids`).
    pub ids: RoaringBitmap,
    pub found: usize,
    pub found_docs: usize,
    /// Each sort's name, v31 `sort_by_type_t` name and whether it is ascending.
    pub sorts: Vec<(String, &'static str, bool)>,
    /// The collection's default sorting field ranks this search (no `sort_by` given).
    pub default_sorting_field_used: bool,
    /// v31 `search_cutoff` of this search.
    pub search_cutoff: bool,
}

/// A sort as v31 names and types it (`sort_by::name`, `sort_by::type`), for the union's checks.
fn sort_descriptor(state: &crate::collection::SchemaState, s: &SortSpec) -> (String, &'static str) {
    kind_descriptor(state, &s.kind)
}

/// [`sort_descriptor`] of a sort kind, against the collection it sorts.
pub(crate) fn kind_descriptor(state: &crate::collection::SchemaState, kind: &SortKind) -> (String, &'static str) {
    let field_type = |f: &str| -> &'static str {
        match state.search_field(f) {
            Some(fd) if fd.is_string() => "string_field",
            Some(fd) if fd.is_int32() => "int32_field",
            Some(fd) if fd.is_int64() => "int64_field",
            Some(fd) if fd.is_float() => "float_field",
            Some(fd) if fd.is_bool() => "bool_field",
            Some(fd) if fd.is_geopoint() => "geopoint_field",
            _ => "string_field",
        }
    };
    match kind {
        SortKind::TextMatch => ("_text_match".into(), "text_match"),
        SortKind::SeqId => ("_seq_id".into(), "insertion_order"),
        SortKind::UnionSearchIndex(_) => ("_union_search_index".into(), "union_query_order"),
        SortKind::GroupFound => ("_group_found".into(), "string_field"),
        SortKind::VectorDistance => ("_vector_distance".into(), "vector_search"),
        SortKind::VectorQuery { .. } => ("_vector_query".into(), "vector_search"),
        SortKind::Random(_) => ("_rand".into(), "random_order"),
        SortKind::Eval { .. } => ("_eval".into(), "eval_expression"),
        SortKind::Numeric(f) | SortKind::Str(f) => (f.clone(), field_type(f)),
        SortKind::Decay(d) => (d.field.clone(), field_type(&d.field)),
        SortKind::Geo(g) => (g.field.clone(), "geopoint_field"),
        SortKind::Reference(r) => r.name_and_type(),
    }
}

/// `search`, and for a union member (`capture`) what the union needs: the hits from the first one on.
pub fn search_with(
    coll: &Collection,
    a: &SearchArgs,
    peers: &dyn Peers,
    mut capture: Option<&mut UnionCapture>,
) -> ApiResult<Map<String, Value>> {
    let broken = std::cell::RefCell::new(Vec::new());
    let first = search_pass(coll, a, peers, capture.as_deref_mut(), Some(&broken))?;
    let broken = broken.into_inner();
    if broken.is_empty() {
        return Ok(first);
    }
    // v31 `Collection::fix_broken_reference` (collection.cpp:10773): a hit whose reference helper points at no
    // stored document is updated with its reference fields, which populates the helpers again; v31 does it while
    // writing the hit, here once the search has let go of the index, then the search runs again (a reference still
    // broken leaves its hit out, as v31 `continue`s).
    for doc in broken {
        let Some(id) = doc.get("id").and_then(Value::as_str).map(str::to_string) else { continue };
        let _ = coll.update_matching_filter(
            &format!("id:{id}"),
            &ts_json::to_string(&Value::Object(doc)),
            "REJECT",
            true,
            1000,
            peers,
        );
    }
    if let Some(c) = capture.as_deref_mut() {
        *c = UnionCapture::default();
    }
    search_pass(coll, a, peers, capture, None)
}

/// One pass of `search_with`. With `broken`, a hit whose reference is broken is left out and its document (the
/// fields v31's `broken_ref_doc` keeps) recorded for repair.
fn search_pass(
    coll: &Collection,
    a: &SearchArgs,
    peers: &dyn Peers,
    mut capture: Option<&mut UnionCapture>,
    broken: Option<&std::cell::RefCell<Vec<Map<String, Value>>>>,
) -> ApiResult<Map<String, Value>> {
    let limits = peers.limits();
    // v31 cuts `q` to `--max-query-len` code points first (collection.cpp:2652).
    let cut;
    let a = match crate::limits::truncate_chars(&a.raw_query, limits.max_query_len) {
        q if q.len() < a.raw_query.len() => {
            cut = SearchArgs { raw_query: q.to_string(), ..a.clone() };
            &cut
        }
        _ => a,
    };
    validate_search_args(a, limits.max_group_limit)?;
    // v31 `init_index_search_args` (collection.cpp:2832): a voice query is transcribed by the collection's model and
    // searched as the query (cut to `--max-query-len` code points); `request_params.q` stays the query as sent.
    let request_q = a.raw_query.clone();
    let mut transcribed_query = None;
    let voiced;
    let a = if a.voice_query.is_empty() {
        a
    } else {
        let model = coll.state().schema.voice_query_model.clone().and_then(|m| peers.voice_model(&m));
        let Some(model) = model else {
            return Err(ApiError::bad_request(
                "Voice query is not enabled. Please set `voice_query_model` for this collection.",
            ));
        };
        let text = model.transcribe(&a.voice_query).map_err(|e| ApiError::new(e.code, e.message))?;
        let q = crate::limits::truncate_chars(&text, limits.max_query_len).to_string();
        transcribed_query = Some(q.clone());
        voiced = SearchArgs { raw_query: q, ..a.clone() };
        &voiced
    };
    // v31 `search_cutoff_ms` (collection.cpp:2741): the budget runs from the request's start (the union's).
    let budget =
        ts_search::budget::Budget::new(a.search_begin.unwrap_or_else(std::time::Instant::now), a.search_cutoff_ms);
    let state = coll.state();
    let mut per_page = a.per_page;
    // v31 collection.cpp:2798: a recommendation searches the item field with the vector of the user's events,
    // without the documents of those events.
    let personalized;
    let mut recommendation = None;
    let a = if crate::personalization::requested(a) {
        if !a.vector_query.is_empty() {
            return Err(ApiError::bad_request("Vector query is not allowed when personalization is done."));
        }
        let (values, filter_query) = crate::personalization::recommendation_query(coll, &state, a, peers)?;
        recommendation = Some(values);
        personalized = SearchArgs { filter_query, ..a.clone() };
        &personalized
    } else {
        a
    };
    let mut vector_plan = match recommendation {
        Some(values) => Some(recommendation_plan(&state, &a.personalization_item_field, values)?),
        None => parse_vector(coll, &state, a, a.raw_query == "*" || a.raw_query.is_empty(), peers, &mut per_page)?,
    };
    // v31 `curate_results` (collection.cpp:3234), before the query is parsed: a rule may replace the query or
    // remove its tokens.
    let seq_of = |id: &str| coll.doc_id_to_seq_id(id).ok().flatten();
    let mut curated = curate(&state, a, peers, &seq_of);
    let diversity = diversity_of(&state, &curated, a)?;
    let curated_args;
    let qa: &SearchArgs = if curated.actual_query == a.raw_query {
        a
    } else {
        curated_args = SearchArgs { raw_query: curated.actual_query.clone(), ..a.clone() };
        &curated_args
    };
    let mut is_wildcard = qa.raw_query == "*" || qa.raw_query.is_empty();
    // v31 checks `query_by` before it looks at the query (collection.cpp:2848), so a wildcard search refuses
    // the same names.
    if is_wildcard && !a.search_fields.is_empty() {
        prepare_text(&state, qa, vector_plan.as_ref().map(|v| v.field_name.as_str()), peers)?;
    }
    let mut text_plan = if is_wildcard {
        None
    } else {
        Some(prepare_text(&state, qa, vector_plan.as_ref().map(|v| v.field_name.as_str()), peers)?)
    };
    if let Some(name) = text_plan.as_ref().and_then(|p| p.embed_field.clone()) {
        let prefix_search = text_plan.as_ref().is_some_and(|p| p.embed_prefix);
        let values = embed_query(&state, &name, &a.raw_query, a, prefix_search, peers)?;
        let dim = state.search_field(&name).map_or(0, |f| f.num_dim);
        match vector_plan.as_mut() {
            Some(vp) => vp.values = values,
            None => {
                vector_plan = Some(VectorPlan::new(name, dim, values, &ts_query::params::VectorQuery::default(), None));
            }
        }
    }
    // Only an embedding field to search: v31 turns it into a semantic search (`changed_to_wildcard`,
    // collection.cpp:3263), after its curations saw the query's tokens.
    let mut curation_plan: Option<TextPlan> = None;
    if vector_plan.is_some() && text_plan.as_ref().is_some_and(|p| p.fields.is_empty()) {
        curation_plan = text_plan.take();
        is_wildcard = true;
    }
    // v31 parses `drop_tokens_mode` and `pinned_hits` here (collection.cpp:3201, 3211), then applies the rules
    // with a filter or a sort to the parsed query (`process_filter_sort_curations`, collection.cpp:3292).
    let drop_tokens = parse_drop_tokens_mode(&a.drop_tokens_mode_str)?;
    let pinned = curation::parse_pinned_hits(&a.pinned_hits_str)?;
    curation::add_pinned(&mut curated, &pinned, &seq_of);
    let mut curation_filters: Vec<String> = Vec::new();
    if !curated.filter_sort.is_empty() {
        let settings = state.index_settings();
        let plan = text_plan.as_ref().or(curation_plan.as_ref());
        let mut tokens = plan.map_or_else(|| vec!["*".to_string()], |p| p.parsed.include.clone());
        let (locale, symbols, separators) = match plan {
            Some(p) => (p.locale.as_str(), p.symbols.as_slice(), p.separators.as_slice()),
            None => ("", settings.symbols.as_slice(), settings.separators.as_slice()),
        };
        let stopwords = if a.stopwords_set.is_empty() { None } else { peers.stopwords(&a.stopwords_set) };
        let parses = |f: &str| coll.parse_filter(f, peers, a.validate_field_names).is_ok();
        let field_match = |field: &str, tokens: &[String]| -> bool {
            let Some(f) = state.search_field(field) else { return false };
            text::any_exact_match(&coll.index(), &f.name, f.is_array(), tokens)
        };
        let field_stemmer =
            plan.and_then(|p| p.fields.first()).and_then(|f| state.search_field(&f.name)).and_then(|f| f.stemmer.get());
        let env = curation::FilterSortEnv {
            locale,
            stemmer: field_stemmer,
            stemming: state.stemming.as_ref(),
            symbols,
            separators,
            stopwords: stopwords.as_ref(),
            parses: &parses,
            field_match: &field_match,
            seq_of: &seq_of,
        };
        curation_filters = curation::process_filter_sort(&mut curated, &mut tokens, &a.filter_query, &env);
        // Every token gone leaves `*`, which the search takes as a wildcard (index.cpp:3655).
        if let Some(p) = text_plan.as_mut() {
            if p.parsed.include != tokens {
                // Tokens a rule consumed are taken out of the most weighted field's tokens only.
                p.ungroup();
            }
            p.parsed.include = tokens;
        }
    }
    if let Some(vp) = &vector_plan {
        let num_embed_fields = text_plan.as_ref().map_or_else(
            || usize::from(is_wildcard && !a.raw_query.is_empty() && a.raw_query != "*"),
            |p| p.num_embed_fields,
        );
        if vp.values.is_empty() && num_embed_fields == 0 {
            return Err(ApiError::bad_request("Vector query could not find any embedded fields."));
        }
        if vp.values.len() != vp.dim {
            return Err(ApiError::bad_request(format!(
                "Query field `{}` must have {} dimensions.",
                vp.field_name, vp.dim
            )));
        }
    }
    let group_fields = parse_group_by(&state, a)?;
    let nested = state.schema.enable_nested_fields;
    let inc: Vec<String> = a.include_fields.iter().cloned().collect();
    let exc: Vec<String> = a.exclude_fields.iter().cloned().collect();
    let include = prune::expand(&inc, &state.search_fields, nested, false);
    let exclude = prune::expand(&exc, &state.search_fields, nested, true);

    // v31 `validate_post_curation_filter_sort` (collection.cpp:3375): what the rules added, under the key's
    // join policy.
    if a.join_policy.is_some() && (!curation_filters.is_empty() || !curated.sort_by.is_empty()) {
        let curated_sorts = if curated.sort_by.is_empty() {
            Vec::new()
        } else {
            ts_query::params::parse_sort_by(&curated.sort_by)
                .ok_or_else(|| ApiError::bad_request("Parameter `sort_by` is malformed."))?
        };
        crate::join_policy::validate_post_curation_filter_sort(a, coll, &curation_filters, &curated_sorts, peers)?;
    }
    // Deviation (v31 issue #858: a range filter matching most documents made a 100 ms text search take 25 s): a
    // filter of number and bool comparisons next to a text query is evaluated only among the documents of the
    // query's own tokens (`lazy_universe`), when they are fewer than the filter's own estimated matches, the text
    // search noting whether it looked outside them (`Universe`); it is evaluated whole and the text searched again
    // only then (`run_text_search` below).
    // `boolean_query` (not in v31): a boolean search next to `q` (`q` free text, this one a boolean keyword query). Its
    // matches are ANDed with the filter's; with no `q` it also ranks, as `q` does (`text::word_text_match_scores`), and its terms
    // are highlighted.
    let bool_ix = coll.index();
    let bool_meta = |field: &str, value: &str| boolean_meta(coll, &state, peers, field, value);
    let bool_meta_ref: &ts_search::boolean::MetaLookup<'_> = &bool_meta;
    let bool_eval: Option<ts_search::boolean::BoolEval<'_>> = if a.boolean_query.trim().is_empty() {
        None
    } else {
        let (fields, defaults, node) = boolean_spec(&state, a, text_plan.as_ref())?;
        let mut eval = ts_search::boolean::BoolEval::new(&bool_ix, fields, defaults, Some(bool_meta_ref), node);
        eval.set_budget(&budget);
        Some(eval)
    };
    let universe: Option<text::Universe> = match &text_plan {
        Some(plan)
            if curation_filters.is_empty()
                && a.boolean_query.trim().is_empty()
                && vector_plan.is_none()
                && curated.included.is_empty()
                && curated.excluded.is_empty()
                && a.pinned_hits_str.is_empty()
                && a.hidden_hits_str.is_empty()
                && !a.filter_query.trim().is_empty() =>
        {
            coll.lazy_filter_estimate(&a.filter_query, peers, a.validate_field_names, a.max_filter_by_candidates)?
                .and_then(|matches| lazy_universe(&coll.index(), plan, matches))
        }
        _ => None,
    };
    let lazy_ids = match &universe {
        Some(u) => coll
            .filter_within(&a.filter_query, peers, a.validate_field_names, a.max_filter_by_candidates, &u.ids)?
            .filter(|f| !f.is_empty()),
        None => None,
    };
    let universe = universe.filter(|_| lazy_ids.is_some());
    let filter = if let Some(ids) = lazy_ids {
        Some(crate::collection::FilterResult { ids, refs: Default::default() })
    } else if curation_filters.is_empty() {
        coll.filter_searching(
            &a.filter_query,
            peers,
            a.validate_field_names,
            a.max_filter_by_candidates,
            Some(&budget),
        )?
    } else {
        // The rules' filters are ANDed with the search's (index.cpp:2836), whose errors come first.
        coll.parse_filter(&a.filter_query, peers, a.validate_field_names)?;
        let mut parts: Vec<String> = Vec::new();
        if !a.filter_query.trim().is_empty() {
            parts.push(format!("({})", a.filter_query));
        }
        parts.extend(curation_filters.iter().map(|f| format!("({f})")));
        coll.filter_searching(
            &parts.join(" && "),
            peers,
            a.validate_field_names,
            a.max_filter_by_candidates,
            Some(&budget),
        )?
    };
    // `boolean_query` (not in v31): its matches ANDed with the filter's.
    let filter = if a.boolean_query.trim().is_empty() {
        filter
    } else {
        let eval = bool_eval.as_ref().expect("set up above");
        let b = eval.docs().map_err(ApiError::bad_request)?;
        Some(match filter {
            Some(mut f) => {
                f.ids &= &b;
                f
            }
            None => crate::collection::FilterResult { ids: b, refs: Default::default() },
        })
    };
    let joined = filter.as_ref().map_or_default(super::collection::FilterResult::joined);
    let refs = filter.as_ref().map_or_default(|f| f.refs.clone());
    let filter = filter.map(|f| f.ids);
    let filter_provided = filter.is_some();
    // After the filter, as v31 (collection.cpp:3071).
    let facet_plan = facets::plan(coll, &state, a, &joined, peers)?;
    let includer = IncludeContext { peers, coll, state: &state, refs: &refs };
    if per_page > limits.max_per_page {
        return Err(ApiError::new(422, format!("Only upto {} hits can be fetched per page.", limits.max_per_page)));
    }
    let offset = if a.page == 0 && a.offset != 0 { a.offset } else { per_page * (a.page.max(1) - 1) };
    let fetch_size = (offset + per_page).min(a.limit_hits);
    // A rule's `sort_by` replaces the search's (collection.cpp:3365).
    // v31's `is_wildcard_query` for the sort is `query == "*"` (collection.cpp:3361): an empty `q` still matches
    // every document (the index sees "*"), but `_text_match` joins the sort and each hit reports a text match
    // of 100, the default score of a wildcard search (index.cpp:6990).
    let sort_wildcard = is_wildcard && (!qa.raw_query.is_empty() || curation_plan.is_some()) && bool_eval.is_none();
    let sorts = if curated.sort_by.is_empty() {
        standardize_sort(coll, a, sort_wildcard, vector_plan.is_some(), peers, &joined, filter.as_ref())?
    } else {
        let fields = ts_query::params::parse_sort_by(&curated.sort_by)
            .ok_or_else(|| ApiError::bad_request("Parameter `sort_by` is malformed."))?;
        standardize_sort_fields(
            coll,
            &fields,
            a,
            sort_wildcard,
            vector_plan.is_some(),
            peers,
            false,
            &joined,
            filter.as_ref(),
        )?
    };
    // v31 (collection.cpp:3393): every synonym set of the search must exist; then `synonym_reduction` of the
    // query's tokens in the first `query_by` field's locale (index.cpp:3912).
    let mut synonym_sets = Vec::new();
    for name in merged_synonym_sets(&state.schema.synonym_sets, &a.synonym_sets) {
        synonym_sets.push(peers.synonym_set(&name)?);
    }
    if let Some(plan) = text_plan.as_mut()
        && a.enable_synonyms
        && let Some(locale) = plan.fields.first().map(|f| f.locale.clone())
    {
        // The synonyms match the query as typed and are stemmed as the field stems (index.cpp:3894, 3930;
        // v31 stems them only for `stem: true`, not for a field with a `stem_dictionary`).
        let typed = if plan.parsed.unstemmed.is_empty() { &plan.parsed.include } else { &plan.parsed.unstemmed };
        for set in &synonym_sets {
            set.reduction(typed, &locale, a.synonym_prefix, a.synonym_num_typos as u32, &mut plan.synonyms);
        }
        if let Some(stemmer) =
            plan.fields.first().and_then(|f| state.search_field(&f.name)).and_then(|f| f.stemmer.get())
        {
            for variant in &mut plan.synonyms {
                for t in variant.iter_mut() {
                    *t = stemmer.stem(t);
                }
            }
        }
    }
    let topster_size = fetch_size.max(DEFAULT_TOPSTER_SIZE).max(a.group_max_candidates);
    let group_spec = group_fields.as_deref().map(|fields| GroupSpec {
        fields,
        limit: a.group_limit,
        missing_values: a.group_missing_values,
        group_found: sorts.iter().position(|s| matches!(s.kind, SortKind::GroupFound)).map(|i| (i, sorts[i].asc)),
    });
    // v31 `process_grouped_vector_results_hnsw`: the groups the vector matches have to cover, and how far k
    // may grow to cover them.
    let group_target = if a.group_max_candidates != DEFAULT_TOPSTER_SIZE {
        fetch_size.max(a.group_max_candidates)
    } else {
        fetch_size
    };

    let ix = coll.index();
    let filter_ids: Option<RoaringBitmap> = filter.map(|f| f & &ix.seq_ids);
    // v31 `process_curated_ids` (index.cpp:4861): the included hits by position, and the curated documents
    // (included or excluded) the search leaves out.
    let pinned_hits = place_curated(
        &curated,
        if group_fields.is_some() { a.group_limit } else { 0 },
        a.filter_curated_hits_option || curated.filter_curated_hits,
        filter_ids.as_ref(),
    );
    let hidden = &pinned_hits.curated_ids;
    let nearest = |vs: &hybrid::VectorSearch<'_>, excluded: &RoaringBitmap| match &group_spec {
        Some(spec) => {
            let max_k = filter_ids.as_ref().map_or(ix.seq_ids.len() as usize, |f| f.len() as usize);
            let groups_of =
                |hits: &[ts_index::vectors::VecHit]| group::count_groups(&ix, spec, hits.iter().map(|h| h.seq_id));
            vs.nearest_covering(filter_ids.as_ref(), excluded, group_target, max_k, &groups_of)
        }
        None => vs.nearest(filter_ids.as_ref(), excluded),
    };
    let all_skipped = matches!(&group_fields, Some(g) if g.is_empty());
    // Text search: the matches and each one's best scores (v31's topster keeps the highest per document).
    let mut best: Option<text::IdMap<rank::Scored>> = None;
    // `best` holds only the text search's topster (its other matches rank below every one of them).
    let mut text_top_only = false;
    let mut qtoken_set: BTreeMap<String, text::QTokenLeaf> = BTreeMap::new();
    // With search analytics: the searched queries and which one matched each hit (`expand_search_query`).
    let mut expand: Option<SearchedQueries> = None;
    let first_hit: Option<u32>;
    // Hybrid search: the kept results to rank and what each hit shows.
    let mut hybrid_info: Option<HashMap<u32, hybrid::HybridInfo>> = None;
    // Semantic search: each hit's distance.
    let mut vector_info: Option<HashMap<u32, hybrid::HybridInfo>> = None;
    // A boolean search's words ranked as `q`'s tokens (`text_match_info`'s token count).
    let mut bool_words = 0usize;
    // A search whose budget is spent before it starts finds nothing (curated hits still go in).
    let ids: RoaringBitmap = if all_skipped || budget.expired() {
        // Every group field was skipped (`validate_field_names: false`): v31 returns no results.
        RoaringBitmap::new()
    } else if let Some(plan) = &text_plan {
        let mut opts = text_options(a, &state, drop_tokens);
        opts.stopwords = if a.stopwords_set.is_empty() { None } else { peers.stopwords(&a.stopwords_set) };
        let excluded = exclusion_ids(&ix, plan) | hidden;
        // Ranked by a sort value first (`start_date:desc`, the text match breaking ties): the text match is computed
        // only for the documents that can reach the topster (`TextSearch::lazy_top`). Not under group_by (groups
        // rank by their best hit) nor in a hybrid search (the fusion ranks the text results).
        // Ranked by the text match first: only the topster's documents keep a best score (`TextSearch::top_only`).
        let plain = vector_plan.is_none() && group_spec.is_none();
        let text_first = sorts.first().is_some_and(|s| matches!(s.kind, SortKind::TextMatch));
        let lazy_top = (plain && !text_first).then_some(topster_size);
        let top_only = (plain && text_first).then_some(topster_size);
        let run = TextRun {
            ix: &ix,
            opts: &opts,
            filter: filter_ids.as_ref(),
            excluded: &excluded,
            sorts: &sorts,
            group: group_spec.as_ref(),
            curated: hidden,
            budget: &budget,
            lazy_top,
            top_only,
            universe: universe.as_ref(),
        };
        let mut found = run_text_search(&run, plan)?;
        if universe.as_ref().is_some_and(text::Universe::escaped) {
            let whole = coll
                .filter_searching(
                    &a.filter_query,
                    peers,
                    a.validate_field_names,
                    a.max_filter_by_candidates,
                    Some(&budget),
                )?
                .map(|f| f.ids & &ix.seq_ids);
            found = run_text_search(&TextRun { filter: whole.as_ref(), universe: None, ..run }, plan)?;
        }
        text_top_only = found.top_only;
        if limits.search_analytics {
            expand = Some((found.searched_query_tokens.clone(), found.query_index.clone()));
        }
        qtoken_set = found.qtoken_set;
        match &vector_plan {
            Some(vp) => {
                let empty = ts_index::vectors::VectorField::new(vp.dim, true, 16, 200, None);
                let field: &ts_index::vectors::VectorField = ix.vectors.get(&vp.field_name).map_or(&empty, |v| v);
                let vs = hybrid::VectorSearch {
                    field,
                    query: field.prepare_query(&vp.values),
                    k: vp.k,
                    default_k: fetch_size.max(100),
                    ef: vp.ef,
                    alpha: vp.alpha,
                    distance_threshold: vp.distance_threshold,
                    flat_search_cutoff: vp.flat_search_cutoff,
                    query_doc: vp.query_doc,
                };
                let hits = nearest(&vs, &excluded);
                let tokens = text::query_tokens(&plan.parsed.include);
                let group_tokens: Vec<_> =
                    plan.groups.iter().map(|(fs, p)| (fs, text::query_tokens(&p.include))).collect();
                let aux = |seqs: &[u32]| {
                    let mut best = text::aux_text_match_scores(&ix, &plan.fields, &tokens, seqs, &opts);
                    for (fs, t) in &group_tokens {
                        for (b, g) in best.iter_mut().zip(text::aux_text_match_scores(&ix, fs, t, seqs, &opts)) {
                            *b = (*b).max(g);
                        }
                    }
                    best
                };
                // The keyword matches kept for the fusion (v31's topster): the best ones, or under group_by
                // the best `group_limit` of each of the best groups.
                let mut kept_text: Vec<rank::Scored> = match &group_spec {
                    Some(spec) => group::group(&ix, &found.ids, spec, topster_size, |id| found.best.get(&id).copied())
                        .groups
                        .into_iter()
                        .flat_map(|g| g.hits)
                        .collect(),
                    None => rank::top_k(found.best.keys().copied(), topster_size, |id| found.best[&id]),
                };
                kept_text.sort_by(|x, y| y.cmp(x));
                let keep = if group_spec.is_some() { None } else { Some(topster_size) };
                let fused =
                    hybrid::fuse(&ix, &sorts, kept_text, &found.ids, &hits, &vs, keep, a.rerank_hybrid_matches, &aux);
                best = Some(fused.kept);
                hybrid_info = Some(fused.info);
                fused.ids
            }
            None => {
                best = Some(found.best);
                found.ids
            }
        }
    } else if let Some(vp) = &vector_plan {
        // Semantic search: the vector matches, scored by distance (v31 index.cpp:3754).
        let empty = ts_index::vectors::VectorField::new(vp.dim, true, 16, 200, None);
        let field: &ts_index::vectors::VectorField = ix.vectors.get(&vp.field_name).map_or(&empty, |v| v);
        let vs = hybrid::VectorSearch {
            field,
            query: field.prepare_query(&vp.values),
            k: vp.k,
            default_k: fetch_size,
            ef: vp.ef,
            alpha: vp.alpha,
            distance_threshold: vp.distance_threshold,
            flat_search_cutoff: vp.flat_search_cutoff,
            query_doc: vp.query_doc,
        };
        let hits = nearest(&vs, hidden);
        let mut b = text::IdMap::with_capacity_and_hasher(hits.len(), Default::default());
        let mut info = HashMap::with_capacity(hits.len());
        let sorter = rank::Sorter::new(&sorts, &ix);
        for h in &hits {
            b.insert(h.seq_id, sorter.score_v(h.seq_id, 0, h.distance));
            info.insert(h.seq_id, hybrid::HybridInfo { text_match: 0, vector_distance: h.distance });
        }
        best = Some(b);
        vector_info = Some(info);
        hits.iter().map(|h| h.seq_id).collect()
    } else if let Some(eval) = &bool_eval {
        // A boolean search without `q` (in `filter_ids`), ranked as `q` ranks: the text match of the query's words
        // outside NOT with no typos, over the `query_by` fields weighed as for `q` and the fields it names (v31 scores
        // the documents another route found the same way: `compute_aux_scores`).
        let ids = filter_ids.unwrap_or_else(|| ix.seq_ids.clone()) - hidden;
        let words = eval.rank_words().map_err(ApiError::bad_request)?;
        bool_words = words.len();
        // Scored only when the order reads the text match: sorted by fields alone, the scores of every match
        // decided nothing and cost minutes (`a*` scored nine million documents against each word it expands to).
        if sorts.iter().any(|s| matches!(s.kind, SortKind::TextMatch)) {
            let fields = boolean_rank_fields(&state, a, &eval.default_field_names(), &words);
            let opts = text_options(a, &state, drop_tokens);
            let seqs: Vec<u32> = ids.iter().collect();
            let scores = text::word_text_match_scores(&fields, &words, &seqs, &opts, Some(&budget));
            let sorter = rank::Sorter::new(&sorts, &ix);
            let mut b = text::IdMap::with_capacity_and_hasher(seqs.len(), Default::default());
            for (id, s) in seqs.iter().zip(scores) {
                b.insert(*id, sorter.score(*id, s));
            }
            best = Some(b);
        }
        ids
    } else {
        filter_ids.unwrap_or_else(|| ix.seq_ids.clone()) - hidden
    };
    let sorter = rank::Sorter::new(&sorts, &ix);
    let score_of = |_: &ts_index::Index, id: u32| -> rank::Scored {
        match &best {
            Some(b) => b.get(&id).copied().unwrap_or_else(|| sorter.score(id, 0)),
            None => sorter.score(id, 100),
        }
    };
    // v31 `field_query_tokens[0].q_include_tokens.size()`: "*" is one token.
    let total_tokens = match (&text_plan, &bool_eval) {
        (Some(p), _) => p.parsed.include.len(),
        (None, Some(_)) => bool_words.max(1),
        (None, None) => 1,
    };
    let settings = state.index_settings();
    // v31 (collection.cpp:3830): highlighted fields when the query has text, or came from a natural-language one.
    let bool_terms = match &bool_eval {
        Some(eval) => Some((eval.highlight_terms().map_err(ApiError::bad_request)?, eval.default_field_names())),
        None => None,
    };
    let highlight_items = if text_plan.is_some() || !a.original_nl_query.is_empty() || bool_terms.is_some() {
        highlight_items(&ix, &state, a, text_plan.as_ref(), &qtoken_set, &settings, bool_terms.as_ref())
    } else {
        Vec::new()
    };
    // v31 `do_highlighting` (collection.cpp:4101): a filter-only search highlights the natural-language text.
    let filter_only_query = a.raw_query.is_empty() || a.raw_query == "*";
    // A boolean search without `q` highlights its own words (`BoolEval::highlight_query`).
    let bool_highlight_query = match &bool_eval {
        Some(eval) if filter_only_query => eval.highlight_query(),
        _ => String::new(),
    };
    let highlight_query = if !bool_highlight_query.is_empty() {
        bool_highlight_query.as_str()
    } else if filter_only_query {
        a.original_nl_query.as_str()
    } else {
        a.raw_query.as_str()
    };
    let highlight_field_names = split_names(&a.highlight_fields);
    let highlight_full_field_names = split_names(&a.highlight_full_fields);
    let phrases: Vec<Vec<String>> = text_plan.as_ref().map_or_default(|p| p.parsed.phrases.clone());
    let highlighter = Highlighter {
        index: &ix,
        items: &highlight_items,
        raw_query: highlight_query,
        phrases: &phrases,
        enable_nested_fields: nested,
        symbols: &settings.symbols,
        separators: &settings.separators,
        snippet_threshold: a.snippet_threshold,
        affix_num_tokens: a.highlight_affix_num_tokens,
        start_tag: &a.highlight_start_tag,
        end_tag: &a.highlight_end_tag,
        enable_v1: a.enable_highlight_v1,
        highlight_field_names: &highlight_field_names,
        highlight_full_field_names: &highlight_full_field_names,
        raw_search_fields: &a.search_fields,
    };
    // Without reference includes, and with `include_fields`/`exclude_fields` of whole top-level keys, a hit's document
    // is written from the stored text (`rawdoc`, as an export writes it): parsing every hit and writing it again
    // was a third of a plain search with long texts.
    // Only for a response the caller just writes (`SearchArgs::written_only`), not one a union merges.
    let raw_keep = if a.written_only && a.union_search_index.is_none() && a.ref_include_exclude_fields_vec.is_empty() {
        crate::rawdoc::Keep::plan(&include, &exclude)
    } else {
        None
    };
    // What the hits read of their stored documents: the keys the highlight, the group keys and the reference includes
    // read, and (unless written from the stored text) those `include_fields`/`exclude_fields` keep; the rest is
    // skipped unparsed.
    let needed = || {
        highlight_items
            .iter()
            .map(|i| i.field.name.clone())
            .chain(group_fields.iter().flatten().cloned())
            .chain(state.reference_fields.iter().cloned())
    };
    let stored_keys = if raw_keep.is_some() {
        prune::StoredKeys::only(needed())
    } else {
        prune::StoredKeys::new(&include, &exclude, needed())
    };
    // A hit's document as parsed, pruned and with its reference includes; None for a broken reference.
    let hit_document = |mut doc: Map<String, Value>, seq_id: u32| -> ApiResult<Option<Map<String, Value>>> {
        flatten::remove_flat_fields(&mut doc);
        flatten::remove_reference_helper_fields(&mut doc);
        let original = if a.ref_include_exclude_fields_vec.is_empty() { Map::new() } else { doc.clone() };
        prune::prune_doc(&mut doc, &include, &exclude, "");
        if let Err(e) = includer.include(&mut doc, seq_id, &original, &a.ref_include_exclude_fields_vec) {
            if e.code != crate::include::BROKEN_REFERENCE {
                return Err(e);
            }
            if let Some(b) = broken {
                // v31 `broken_ref_doc` (collection.cpp:3881): the id, `.flat`, `.ref` and the reference fields, from
                // the whole document (it is written back; `.flat` of a partly parsed one would miss names).
                let keep = |k: &str| {
                    k == "id"
                        || k == ".flat"
                        || k == ts_schema::field::REFERENCE_HELPER_FIELDS
                        || state.reference_fields.iter().any(|r| r == k)
                };
                let whole = coll.search_document(&state, seq_id).unwrap_or_default();
                b.borrow_mut()
                    .push(whole.iter().filter(|(k, _)| keep(k)).map(|(k, v)| (k.clone(), v.clone())).collect());
            }
            return Ok(None);
        }
        Ok(Some(doc))
    };
    // A hit's JSON and, under `group_by`, its group key (the group fields' values).
    let hit_json = |r: &rank::Scored| -> ApiResult<Option<(Value, Vec<Value>)>> {
        let seq_id = r.seq_id;
        let (raw, stored) = match raw_keep {
            Some(_) => match coll.search_document_raw(&state, seq_id, &stored_keys) {
                Some((raw, stored)) => (Some(raw), stored),
                None => return Ok(None),
            },
            None => match coll.search_document_keys(&state, seq_id, &stored_keys) {
                Some(stored) => (None, stored),
                None => return Ok(None),
            },
        };
        // v31 highlights the stored document before pruning it (collection.cpp:3889); then it is pruned in place.
        let (highlight, highlights) = highlighter.highlight(seq_id, &stored);
        let group_key: Vec<Value> = group_fields.iter().flatten().filter_map(|f| stored.get(f).cloned()).collect();
        let document = match (raw, raw_keep) {
            (Some(raw), Some(keep)) => {
                let mut text = String::new();
                if !crate::rawdoc::write_document(&raw, keep, &mut text) {
                    text = "{}".to_string();
                }
                ts_json::raw(text)
            }
            _ => match hit_document(stored, seq_id) {
                Ok(Some(doc)) => Value::Object(doc),
                Ok(None) => return Ok(None),
                Err(e) => return Err(e),
            },
        };
        let mut hit = Map::new();
        hit.insert("document".into(), document);
        hit.insert("highlight".into(), highlight);
        if let Some(h) = highlights {
            hit.insert("highlights".into(), Value::Array(h));
        }
        if let Some(h) = hybrid_info.as_ref().and_then(|m| m.get(&seq_id)) {
            if let Some(fusion) = rank::text_match_score(r) {
                hit.insert("text_match".into(), json!(h.text_match));
                hit.insert("text_match_info".into(), rank::text_match_info(h.text_match, a.match_type, total_tokens));
                hit.insert(
                    "hybrid_search_info".into(),
                    json!({"rank_fusion_score": f64::from(ts_index::int64_to_float(fusion))}),
                );
            }
            if h.vector_distance >= 0.0 {
                hit.insert("vector_distance".into(), json!(f64::from(h.vector_distance)));
            }
        } else if r.match_score_index == CURATED {
            hit.insert("curated".into(), json!(true));
        } else if r.match_score_index == CURATED_IN_GROUP {
            // v31 builds the other curated hits of a group with a zero text match (index.cpp:2788).
            hit.insert("text_match".into(), json!(0));
            hit.insert("text_match_info".into(), rank::text_match_info(0, a.match_type, total_tokens));
        } else if let Some(tm) = rank::text_match_score(r) {
            hit.insert("text_match".into(), json!(tm));
            hit.insert("text_match_info".into(), rank::text_match_info(tm, a.match_type, total_tokens));
        }
        // v31 collection.cpp:3950: each geo sort's distance (with `precision`, the exact one).
        let mut geo_distances = Map::new();
        for s in sorts.iter().take(3) {
            if let SortKind::Geo(g) = &s.kind {
                let d = g.distance(&ix, seq_id);
                geo_distances.insert(g.field.clone(), json!(if g.precision != 0 { d } else { g.ranked(d) }));
            } else if let SortKind::Reference(r) = &s.kind
                && let Some((field, d)) = r.geo_distance(&ix, seq_id)
            {
                geo_distances.insert(field, json!(d));
            }
        }
        if !geo_distances.is_empty() {
            hit.insert("geo_distance_meters".into(), Value::Object(geo_distances));
        }
        // v31 collection.cpp:3974: a `_vector_query` sort reports its distance (as the sort score reads back:
        // a DESC sort gives it negated).
        for (i, s) in sorts.iter().enumerate().take(3) {
            if matches!(s.kind, SortKind::VectorQuery { .. }) && r.match_score_index < CURATED {
                hit.insert("vector_distance".into(), json!(f64::from(-ts_index::int64_to_float(r.scores[i]))));
            }
        }
        if let Some(h) = vector_info.as_ref().and_then(|m| m.get(&seq_id))
            && h.vector_distance >= 0.0
        {
            hit.insert("vector_distance".into(), json!(f64::from(h.vector_distance)));
        }
        Ok(Some((Value::Object(hit), group_key)))
    };

    let mut result = Map::new();
    let mut group_of: Option<Vec<u32>> = None;
    let found: usize;
    let top_k_ids: RoaringBitmap;
    if let (Some(_), Some(spec)) = (&group_fields, &group_spec) {
        // A vector search groups the results it kept; the other matches count in their group's size.
        let mut grouped = match (&best, hybrid_info.is_some() || vector_info.is_some()) {
            (Some(b), true) => group::group(&ix, &ids, spec, topster_size, |id| b.get(&id).copied()),
            _ => group::group(&ix, &ids, spec, topster_size, |id| Some(score_of(&ix, id))),
        };
        apply_buckets(&mut grouped.groups, |g| g.head, &sorts);
        let curated_groups = group_curated(&ix, spec, &pinned_hits.placed);
        let merged = merge_curated_groups(&ix, spec, &grouped.groups, &curated_groups);
        let mut grouped_hits = Vec::new();
        let end = fetch_size.min(merged.len());
        let render_from = if capture.is_some() { 0 } else { offset };
        for (hits_in, raw_found) in merged.iter().take(end).skip(render_from) {
            let mut hits = Vec::new();
            let mut group_key: Vec<Value> = Vec::new();
            for (i, r) in hits_in.iter().enumerate() {
                let Some((hit, key)) = hit_json(r)? else { continue };
                if i == 0 || group_key.is_empty() {
                    group_key = key;
                }
                hits.push(hit);
            }
            // A curated group reports a size only when the search matched its group too.
            let found_of = match raw_found {
                Some(n) => Some(*n),
                None => hits_in.first().and_then(|h| {
                    let n = ids.iter().filter(|id| group::same_group(&ix, spec, *id, h.seq_id)).count() as u32;
                    (n > 0).then_some(n)
                }),
            };
            let mut gh = Map::new();
            if let Some(n) = found_of {
                gh.insert("found".into(), json!(n));
            }
            gh.insert("group_key".into(), Value::Array(group_key));
            gh.insert("hits".into(), Value::Array(hits));
            if let (Some(c), Some(head)) = (capture.as_deref_mut(), hits_in.first()) {
                c.hits.push(UnionHit {
                    hit: Value::Object(gh.clone()),
                    scored: *head,
                    curated: head.match_score_index == CURATED,
                });
            }
            grouped_hits.push(Value::Object(gh));
        }
        // v31 index.cpp:2730: at least the groups it returns, curated ones included.
        let total = if curated_groups.is_empty() {
            grouped.total_groups
        } else {
            grouped.total_groups.max(grouped.groups.len() + curated_groups.len())
        };
        result.insert("found".into(), json!(total));
        result.insert("found_docs".into(), json!(ids.len()));
        result.insert("grouped_hits".into(), Value::Array(grouped_hits));
        found = total;
        top_k_ids = merged.iter().flat_map(|(hits, _)| hits.iter().map(|r| r.seq_id)).collect();
        first_hit = merged.first().and_then(|(hits, _)| hits.first()).map(|r| r.seq_id);
        group_of = Some(grouped.group_of);
    } else {
        // Ranked first by a numeric field, a large unscored set is read a block at a time from the best bound, and
        // stops once no block can rank above what it kept (a newest-first wildcard of 8.9M documents scored them all).
        let by_blocks = match (&hybrid_info, &best) {
            (None, None) if ids.len() > BLOCK_RANKING_MIN => sorter.first_column(),
            _ => None,
        };
        // A hybrid search ranks only the results it kept (v31's topster); `found` counts them all.
        let mut ranked = match (&hybrid_info, &best) {
            (Some(_), Some(b)) => rank::top_k(b.keys().copied(), topster_size, |id| score_of(&ix, id)),
            (None, Some(b)) if text_top_only => rank::top_k(b.keys().copied(), topster_size, |id| score_of(&ix, id)),
            // A wildcard ranked by `_seq_id` alone (its `_text_match` is 100 for every document): the best are
            // the highest ids (the lowest for `_seq_id: asc`), taken from the set without scoring every match.
            (None, None) if sorts.iter().all(|s| matches!(s.kind, SortKind::TextMatch | SortKind::SeqId)) => {
                let asc = sorts.iter().find(|s| matches!(s.kind, SortKind::SeqId)).is_some_and(|s| s.asc);
                let pick: Vec<u32> = if asc {
                    ids.iter().take(topster_size).collect()
                } else {
                    ids.iter().rev().take(topster_size).collect()
                };
                rank::top_k(pick, topster_size, |id| score_of(&ix, id))
            }
            _ => match by_blocks {
                Some((col, asc)) => rank::top_k_by_blocks(&ids, topster_size, col, asc, |id| score_of(&ix, id)),
                None => rank::top_k(ids.iter(), topster_size, |id| score_of(&ix, id)),
            },
        };
        match &diversity {
            Some(d) => apply_buckets_diversified(&mut ranked, &sorts, &ix, d)?,
            None => apply_buckets(&mut ranked, |r| *r, &sorts),
        }
        let merged = merge_curated(&ranked, &pinned_hits.placed);
        let end = fetch_size.min(merged.len());
        let mut hits: Vec<Value> = Vec::new();
        let render_from = if capture.is_some() { 0 } else { offset };
        for r in merged.iter().take(end).skip(render_from) {
            if let Some((hit, _)) = hit_json(r)? {
                if let Some(c) = capture.as_deref_mut() {
                    c.hits.push(UnionHit { hit: hit.clone(), scored: *r, curated: r.match_score_index == CURATED });
                }
                hits.push(hit);
            }
        }
        // v31 index.cpp:4675: the curated hits count in `found`.
        found = ids.len() as usize + pinned_hits.placed.len();
        result.insert("found".into(), json!(found));
        result.insert("hits".into(), Value::Array(hits));
        top_k_ids = merged.iter().map(|r| r.seq_id).collect();
        first_hit = merged.first().map(|r| r.seq_id);
    }
    if !a.exclude_fields.contains("out_of") {
        result.insert("out_of".into(), json!(coll.num_documents()));
    }
    // The included hits count in the facets (index.cpp:4645), under group_by by their groups.
    let facet_ids_owned;
    let facet_ids = if pinned_hits.kept.is_empty() {
        &ids
    } else {
        facet_ids_owned = &ids | &pinned_hits.kept;
        if let (Some(spec), Some(_)) = (&group_spec, &group_of) {
            group_of = Some(group::group_numbers(&ix, spec, &facet_ids_owned));
        }
        &facet_ids_owned
    };
    let prune_parent = |name: &str, doc: &mut Map<String, Value>| {
        crate::join_policy::prune_reference_facet_parent(a, name, doc, peers);
    };
    let inputs = facets::Inputs {
        ids: facet_ids,
        group_of: group_of.as_deref(),
        top_k_ids: &top_k_ids,
        wildcard_no_filter: is_wildcard && !filter_provided && vector_plan.is_none(),
        found,
        num_documents: coll.num_documents() as usize,
        union: a.union_search_index.is_some(),
        prune_reference_parent: if a.join_policy.is_some() { Some(&prune_parent) } else { None },
    };
    // v31 checks the budget before each facet (collection.cpp:10211); a spent one leaves them out.
    if capture.is_none() && budget.was_cut() && found == 0 {
        // v31 (collection.cpp:3633): cut off with nothing to return, the client should retry.
        return Err(ApiError::new(408, "Request Timeout"));
    }
    let facet_counts =
        if budget.expired() { Vec::new() } else { facets::facet_counts(coll, &ix, &state, &facet_plan, a, &inputs)? };
    if let Some(c) = capture {
        c.search_cutoff = budget.was_cut();
        c.ids = &ids | &pinned_hits.kept;
        c.found = found;
        c.found_docs = ids.len() as usize;
        c.sorts = sorts
            .iter()
            .map(|s| {
                let (name, t) = sort_descriptor(&state, s);
                (name, t, s.asc)
            })
            .collect();
        c.default_sorting_field_used = a.sort_fields.is_empty() && !state.schema.default_sorting_field.is_empty();
    }
    result.insert("facet_counts".into(), Value::Array(facet_counts));
    // v31 `compute_sort_scores` fails the search when a scored document has no value for a decay sort.
    if sorts
        .iter()
        .any(|s| matches!(&s.kind, SortKind::Decay(d) if d.failed.load(std::sync::atomic::Ordering::Relaxed)))
    {
        return Err(ApiError::bad_request("Error computing decay function score."));
    }
    result.insert("search_cutoff".into(), json!(budget.was_cut()));
    if !curated.metadata.is_null() && !curated.metadata.as_object().is_some_and(serde_json::Map::is_empty) {
        result.insert("metadata".into(), curated.metadata.clone());
    }
    let mut first_q = request_q.clone();
    if let (Some((searched, query_index)), Some(hit), Some(plan)) = (&expand, first_hit, &text_plan)
        && offset == 0
        && found != 0
    {
        expand_search_query(
            &state,
            plan,
            searched,
            query_index.get(&hit).copied().unwrap_or(0),
            &request_q,
            &mut first_q,
        );
    } else if limits.search_analytics
        && is_wildcard
        && vector_plan.is_none()
        && first_hit.is_some()
        && offset == 0
        && found != 0
        && a.search_fields.first().and_then(|n| state.search_field(n)).is_some_and(|f| !matches!(f.locale.as_str(), "th" | "ja") && !ts_text::is_cyrillic(&f.locale))
        // v31's `_seq_id:desc` fast path (index.cpp:3692) records no query: `first_q` stays as typed.
        && !(!filter_provided
            && facet_plan.facets.is_empty()
            && group_spec.is_none()
            && pinned_hits.curated_ids.is_empty()
            && pinned_hits.placed.is_empty()
            && sorts.len() == 1
            && matches!(sorts[0].kind, SortKind::SeqId)
            && !sorts[0].asc)
    {
        // v31's wildcard search records an empty query per thread batch and its hits point past them
        // (`KV(searched_query_tokens.size(), …)`, index.cpp:6929, 6999): `expand_search_query` clears `first_q` and stops
        // there (collection.cpp:4851). (The index is read while batches are still being queued, so v31 can also leave
        // `*`, as seen with a join filter and a join sort.)
        first_q.clear();
    }
    let mut request_params =
        json!({"collection_name": state.schema.name, "per_page": per_page, "q": request_q, "first_q": first_q});
    if let Some(t) = transcribed_query {
        request_params["voice_query"] = json!({"transcribed_query": t});
    }
    result.insert("request_params".into(), request_params);
    Ok(result)
}

/// The queries a text search ran (the typed one, then its synonym expansions) and, for each hit, the index of the
/// one it matched: what `expand_search_query` needs.
type SearchedQueries = (Vec<Vec<String>>, text::IdMap<u32>);

/// v31 `Collection::expand_search_query` (collection.cpp:4835), with search analytics on: `first_q` is the query
/// with each typed token replaced by the word of the top hit's query it begins (a prefix becomes the word it
/// matched); the query as typed when the token counts differ.
fn expand_search_query(
    state: &crate::collection::SchemaState,
    plan: &TextPlan,
    searched: &[Vec<String>],
    q_index: u32,
    raw_query: &str,
    first_q: &mut String,
) {
    let Some(field) = plan.fields.first().and_then(|f| state.search_field(&f.name)) else { return };
    if searched.is_empty() || matches!(field.locale.as_str(), "th" | "ja") || ts_text::is_cyrillic(&field.locale) {
        return;
    }
    first_q.clear();
    let Some(qtokens) = searched.get(q_index as usize) else { return };
    let settings = state.index_settings();
    let opts = ts_text::TokenizerOptions {
        normalize: true,
        locale: &field.locale,
        symbols_to_index: &settings.symbols,
        separators: &settings.separators,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    let mut last_index: Option<usize> = None;
    if let Ok(tok) = ts_text::Tokenizer::new(raw_query, opts) {
        for t in tok {
            last_index = Some(t.index);
            if let Some(word) = qtokens.get(t.index)
                && word.starts_with(&t.text)
            {
                first_q.push_str(word);
                first_q.push(' ');
            }
        }
    }
    if qtokens.len() != last_index.map_or(1, |i| i + 1) {
        *first_q = raw_query.to_string();
    }
    if first_q.ends_with(' ') {
        first_q.pop();
    }
}

/// v31 `Collection::CURATED_RECORD_IDENTIFIER`: a curated hit's `match_score_index`.
const CURATED: i8 = 100;
/// A curated hit after the first of its group (v31 builds it with match_score_index 0 and no text match).
const CURATED_IN_GROUP: i8 = 101;

/// v31 `Collection::curate_results` for a search: the rules of the collection's curation sets, `hidden_hits`.
fn curate(
    state: &crate::collection::SchemaState,
    a: &SearchArgs,
    peers: &dyn Peers,
    seq_of: &dyn Fn(&str) -> Option<u32>,
) -> Curated {
    let hidden: Vec<String> =
        a.hidden_hits_str.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
    let sets: Vec<_> = state.schema.curation_sets.iter().filter_map(|n| peers.curation_set(n).ok()).collect();
    if sets.is_empty() && hidden.is_empty() {
        return Curated { actual_query: a.raw_query.clone(), ..Default::default() };
    }
    let settings = state.index_settings();
    let set_names = merged_synonym_sets(&state.schema.synonym_sets, &a.synonym_sets);
    let synonyms = |tokens: &[String], locale: &str| -> Vec<Vec<String>> {
        let mut out = Vec::new();
        for name in &set_names {
            if let Ok(set) = peers.synonym_set(name) {
                set.reduction(tokens, locale, a.synonym_prefix, a.synonym_num_typos as u32, &mut out);
            }
        }
        out
    };
    let inp = curation::CurateInput {
        raw_query: &a.raw_query,
        filter_query: &a.filter_query,
        enable_curations: a.enable_curations,
        tags: a.curation_tags.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
        hidden: &hidden,
        symbols: &settings.symbols,
        separators: &settings.separators,
        synonym_prefix: a.synonym_prefix,
        synonym_num_typos: a.synonym_num_typos as u32,
        stemming: state.stemming.as_ref(),
    };
    curation::curate_results(&inp, &sets, seq_of, &synonyms)
}

/// The diversity a search applies (collection.cpp:1754, 3241): the last matched rule's similarity equation,
/// every matched one checked against the schema first; with the search's `diversity_lambda` and its
/// `diversity_limit` (at most the default topster size). None without one.
fn diversity_of(
    state: &crate::collection::SchemaState,
    curated: &Curated,
    a: &SearchArgs,
) -> ApiResult<Option<curation::Diversity>> {
    let mut last = None;
    for metrics in &curated.diversities {
        let mut checked = metrics.clone();
        for m in &mut checked {
            let Some(f) = state.search_field(&m.field) else {
                return Err(ApiError::bad_request(format!("`{}` field not found in the schema.", m.field)));
            };
            if f.num_dim > 0 && m.method == curation::SimilarityMethod::VectorDistance {
                continue;
            }
            if f.is_array() && !f.facet {
                return Err(ApiError::bad_request(format!(
                    "Enable faceting on `{}` array field to use in diversity.",
                    m.field
                )));
            } else if !f.sort && !f.facet {
                return Err(ApiError::bad_request(format!(
                    "Enable sorting/faceting on `{}` field to use in diversity.",
                    m.field
                )));
            }
            m.is_field_array = f.is_array();
        }
        last = Some(checked);
    }
    Ok(last.map(|metrics| curation::Diversity {
        lambda: a.diversity_lamda,
        limit: a.diversity_limit.min(DEFAULT_TOPSTER_SIZE),
        metrics,
    }))
}

/// v31 `similarity_t::calculate` (diversity.cpp:139): how alike two results are under the equation. A facet
/// field compares the documents' value sets (equal sets, or their Jaccard index), a sort field their values
/// (equality only), a vector field `2 - distance`; a document without the value adds nothing.
fn similarity(ix: &ts_index::Index, d: &curation::Diversity, i: u32, j: u32) -> ApiResult<f64> {
    use curation::SimilarityMethod as M;
    let mut sim = 0f64;
    for m in &d.metrics {
        match m.method {
            M::Equality | M::Jaccard => {
                if let Some(ff) = ix.facets.get(&m.field) {
                    let (a, b) = (ff.doc_values(i), ff.doc_values(j));
                    if a.is_empty() || b.is_empty() {
                        continue;
                    }
                    let take = |v: &[u32]| -> BTreeSet<u32> {
                        if m.is_field_array { v.iter().copied().collect() } else { v.iter().take(1).copied().collect() }
                    };
                    let (sa, sb) = (take(a), take(b));
                    if m.method == M::Jaccard {
                        let inter = sa.intersection(&sb).count();
                        let union = sa.union(&sb).count();
                        sim += (inter as f64 / union as f64) * f64::from(m.weight);
                    } else if sa.len() == sb.len() {
                        sim += f64::from(m.weight * f32::from(u8::from(sa.difference(&sb).next().is_none())));
                    }
                } else if let Some(col) = ix.sort.get(&m.field) {
                    let (Some(vi), Some(vj)) = (col.get(i), col.get(j)) else { continue };
                    if m.method == M::Equality && vi == vj {
                        sim += f64::from(m.weight);
                    }
                } else {
                    return Err(ApiError::bad_request(format!(
                        "`{}` field not found in either facet or sort index.",
                        m.field
                    )));
                }
            }
            M::VectorDistance => {
                let Some(vf) = ix.vectors.get(&m.field) else {
                    return Err(ApiError::bad_request(format!("`{}` field not found in vector index.", m.field)));
                };
                let Some(dist) = vf.pair_distance(i, j) else { continue };
                // 0 is identical: the most alike scores highest.
                sim += f64::from(m.weight * (2.0 - dist));
            }
        }
    }
    Ok(sim)
}

/// v31's maximal marginal relevance pick (index.cpp:9296 `populate_result_kvs`, 9459 `diversify_text_score_buckets`)
/// over `items[start..end]` in rank order: the first stays, then each next one maximizes
/// `lambda * score - (1 - lambda) * (its highest similarity to the ones picked)`, the text-match score scaled by
/// the first one's number of digits.
fn mmr_pick(ix: &ts_index::Index, d: &curation::Diversity, items: &[rank::Scored]) -> ApiResult<Vec<usize>> {
    let n = items.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    let score = |s: &rank::Scored| rank::text_match_score(s).unwrap_or(0);
    let mut max_score = score(&items[0]);
    let mut scaling = 0i32;
    loop {
        max_score /= 10;
        if max_score == 0 {
            break;
        }
        scaling += 1;
    }
    let mut picked = vec![0usize];
    let mut done = vec![false; n];
    done[0] = true;
    let mut max_sim = vec![f64::MIN; n];
    while picked.len() < n {
        let last = items[*picked.last().expect("one picked")].seq_id;
        let (mut best, mut best_mr) = (None, f64::MIN);
        for i in 1..n {
            if done[i] {
                continue;
            }
            let normalized = score(&items[i]) as f64 / 10f64.powi(scaling);
            let left = f64::from(d.lambda) * normalized;
            max_sim[i] = max_sim[i].max(similarity(ix, d, items[i].seq_id, last)?);
            let mr = left - (1.0 - f64::from(d.lambda)) * max_sim[i];
            if mr > best_mr {
                best = Some(i);
                best_mr = mr;
            }
        }
        let Some(b) = best else { break };
        done[b] = true;
        picked.push(b);
    }
    Ok(picked)
}

/// The curated hits of a search, placed (v31 `process_curated_ids` + its curated topster).
struct PlacedCurated {
    /// (outer position, inner position, seq_id), best first: by position, each document once.
    placed: Vec<(u32, u32, u32)>,
    /// The included documents kept (they count in the facets).
    kept: RoaringBitmap,
    /// The documents the search leaves out: the placed and the excluded ones.
    curated_ids: RoaringBitmap,
}

/// v31 `Index::process_curated_ids` (index.cpp:4861) and `collate_included_ids` (:2749): with
/// `filter_curated_hits`, an included hit must match the filter; at most `max(1, group_limit)` per position;
/// positions left empty pull the later ones up.
fn place_curated(
    c: &Curated,
    group_limit: usize,
    filter_curated_hits: bool,
    filter: Option<&RoaringBitmap>,
) -> PlacedCurated {
    let mut out = PlacedCurated {
        placed: Vec::new(),
        kept: RoaringBitmap::new(),
        curated_ids: c.excluded.iter().copied().collect(),
    };
    if c.included.is_empty() {
        return out;
    }
    for (seq, _) in &c.included {
        if !filter_curated_hits || filter.is_none_or(|f| f.contains(*seq)) {
            out.kept.insert(*seq);
        }
    }
    let mut by_pos: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut all_positions: Vec<u32> = Vec::new();
    for (seq, pos) in &c.included {
        all_positions.push(*pos);
        if out.kept.contains(*seq) {
            by_pos.entry(*pos).or_default().push(*seq);
        }
    }
    let per_pos = group_limit.max(1);
    let mut map: Vec<(u32, Vec<u32>)> =
        by_pos.into_iter().map(|(p, ids)| (p, ids.into_iter().take(per_pos).collect())).collect();
    for (_, ids) in &map {
        out.curated_ids.extend(ids.iter().copied());
    }
    if all_positions.len() > map.len() {
        all_positions.sort_unstable();
        all_positions.dedup();
        for (k, entry) in map.iter_mut().enumerate() {
            entry.0 = all_positions[k];
        }
    }
    // The curated topster keeps each document once, at its best (lowest) position.
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    for (pos, ids) in &map {
        for (inner, seq) in ids.iter().enumerate() {
            if seen.insert(*seq) {
                out.placed.push((*pos, inner as u32, *seq));
            }
        }
    }
    out
}

fn curated_scored(seq_id: u32, pos: u32, inner: u32, first: bool) -> rank::Scored {
    rank::Scored {
        scores: [-i64::from(pos), -(i64::from(inner) + 1), 1],
        seq_id,
        match_score_index: if first { CURATED } else { CURATED_IN_GROUP },
    }
}

/// v31 collection.cpp:3755: the curated hits at their positions among the ranked ones, the rest after them.
fn merge_curated(ranked: &[rank::Scored], placed: &[(u32, u32, u32)]) -> Vec<rank::Scored> {
    if placed.is_empty() {
        return ranked.to_vec();
    }
    let mut out = Vec::with_capacity(ranked.len() + placed.len());
    let mut ci = 0;
    let mut ri = 0;
    while ri < ranked.len() {
        if ci < placed.len() && out.len() as u32 + 1 == placed[ci].0 {
            out.push(curated_scored(placed[ci].2, placed[ci].0, placed[ci].1, true));
            ci += 1;
            continue;
        }
        out.push(ranked[ri]);
        ri += 1;
    }
    for p in &placed[ci..] {
        out.push(curated_scored(p.2, p.0, p.1, true));
    }
    out
}

/// The curated hits by group (v31's curated topster with `group_by`): a group at its best hit's position, at
/// most `limit` hits each.
fn group_curated(ix: &ts_index::Index, spec: &GroupSpec<'_>, placed: &[(u32, u32, u32)]) -> Vec<Vec<rank::Scored>> {
    let mut groups: Vec<Vec<rank::Scored>> = Vec::new();
    for (pos, inner, seq) in placed {
        match groups.iter_mut().find(|g| group::same_group(ix, spec, g[0].seq_id, *seq)) {
            Some(g) => {
                if g.len() < spec.limit.max(1) {
                    g.push(curated_scored(*seq, *pos, *inner, false));
                }
            }
            None => groups.push(vec![curated_scored(*seq, *pos, *inner, true)]),
        }
    }
    groups
}

/// v31 collection.cpp:3755 with `group_by`: curated groups at their positions; a later group of the search with
/// a placed curated group's key fills that group up to the limit instead. Each group with the search's size of
/// it (None for a curated group).
fn merge_curated_groups(
    ix: &ts_index::Index,
    spec: &GroupSpec<'_>,
    groups: &[group::Group],
    curated: &[Vec<rank::Scored>],
) -> Vec<(Vec<rank::Scored>, Option<u32>)> {
    let mut out: Vec<(Vec<rank::Scored>, Option<u32>)> = Vec::with_capacity(groups.len() + curated.len());
    let mut placed_at: Vec<usize> = Vec::new();
    let mut ci = 0;
    let mut ri = 0;
    while ri < groups.len() {
        if ci < curated.len() && out.len() as i64 + 1 == -curated[ci][0].scores[0] {
            out.push((curated[ci].clone(), None));
            placed_at.push(out.len() - 1);
            ci += 1;
            continue;
        }
        let g = &groups[ri];
        match placed_at.iter().find(|&&i| group::same_group(ix, spec, out[i].0[0].seq_id, g.hits[0].seq_id)) {
            Some(&i) => {
                out[i].1 = Some(g.found);
                for h in &g.hits {
                    if out[i].0.len() < spec.limit {
                        out[i].0.push(*h);
                    }
                }
            }
            None => out.push((g.hits.clone(), Some(g.found))),
        }
        ri += 1;
    }
    for g in &curated[ci..] {
        out.push((g.clone(), None));
    }
    out
}

/// v31's query embedding for an auto-embedding field (collection.cpp:2903 in `query_by`, :2023 and :9392 for
/// a vector query's `queries`): the search's time so far within `remote_embedding_timeout_ms`, a remote
/// model only without prefix search (`prefix_search`: the field's `prefix` in `query_by`) and with
/// `remote_embedding_num_tries` > 0, then the model's query prefix and the raw query.
/// v31 `parse_vector_query_str`'s `image` parameter (vector_query_ops.cpp:223): the image embedded with the
/// field's model.
pub fn image_query(
    state: &crate::collection::SchemaState,
    field: &str,
    image: &str,
    peers: &dyn Peers,
) -> ApiResult<Vec<f32>> {
    let Some(f) = state.search_field(field) else {
        return Err(ApiError::bad_request(format!(
            "Malformed vector query string: could not find a field named `{field}`."
        )));
    };
    if f.embed.as_object().is_none_or(serde_json::Map::is_empty) {
        return Err(ApiError::bad_request(
            "Malformed vector query string: `image` parameter is not supported for this field.",
        ));
    }
    let model_config = f.embed.get("model_config").cloned().unwrap_or(Value::Null);
    let no_embedder = || ApiError::bad_request("Malformed vector query string: could not get image embedder.");
    let embedder = peers.embedder(&model_config, f.num_dim).map_err(|_| no_embedder())?;
    let res = embedder.embed_images(&[image.to_string()]).ok_or_else(no_embedder)?;
    match res.into_iter().next() {
        Some(Ok(v)) => Ok(v),
        _ => Err(ApiError::bad_request("Malformed vector query string: could not embed image.")),
    }
}

fn embed_query(
    state: &crate::collection::SchemaState,
    field: &str,
    query: &str,
    a: &SearchArgs,
    prefix_search: bool,
    peers: &dyn Peers,
) -> ApiResult<Vec<f32>> {
    let f = state
        .search_field(field)
        .ok_or_else(|| ApiError::bad_request(format!("Could not find `{field}` field in the schema.")))?;
    let model_config = f.embed.get("model_config").cloned().unwrap_or(Value::Null);
    let embedder = peers.embedder(&model_config, f.num_dim).map_err(|e| ApiError::bad_request(e.message))?;
    if a.search_begin.is_some_and(|b| b.elapsed().as_millis() > a.remote_embedding_timeout_ms as u128) {
        return Err(ApiError::new(500, "Request timed out."));
    }
    if embedder.is_remote() {
        if prefix_search {
            return Err(ApiError::bad_request(
                "Prefix search is not supported for remote embedders. Please set `prefix=false` as an additional search parameter to disable prefix searching.",
            ));
        }
        if a.remote_embedding_num_tries == 0 {
            return Err(ApiError::bad_request("`remote_embedding_num_tries` must be greater than 0."));
        }
    }
    let prefix = crate::embedders::prefix(&model_config, &embedder, true);
    let values = embedder
        .embed_query(
            &format!("{prefix}{query}"),
            a.remote_embedding_timeout_ms as u64,
            a.remote_embedding_num_tries as u64,
        )
        .map_err(|e| {
            ApiError::bad_request(
                e.error
                    .get("error")
                    .and_then(Value::as_str)
                    .map_or_else(|| ts_json::to_string(&e.error), str::to_string),
            )
        })?;
    if values.len() != f.num_dim {
        return Err(ApiError::bad_request(format!(
            "The embedding model returned {} dimensions, but the field `{field}` expects {} dimensions. Was the remote embedding model changed?",
            values.len(),
            f.num_dim
        )));
    }
    Ok(values)
}

/// The vector search of a recommendation: the item field with `vector_query_t`'s defaults.
///
/// Deviation: an item field without a vector index, or of other dimensions than the model's, is refused as a
/// `vector_query` on it would be (v31 searches it as given).
fn recommendation_plan(
    state: &crate::collection::SchemaState,
    item_field: &str,
    values: Vec<f32>,
) -> ApiResult<VectorPlan> {
    let Some(f) = state.search_field(item_field).filter(|f| f.num_dim > 0) else {
        return Err(ApiError::bad_request(format!("Field `{item_field}` does not have a vector query index.")));
    };
    if values.len() != f.num_dim {
        return Err(ApiError::bad_request(format!("Query field `{item_field}` must have {} dimensions.", f.num_dim)));
    }
    Ok(VectorPlan::new(item_field.to_string(), f.num_dim, values, &ts_query::params::VectorQuery::default(), None))
}

/// A validated `vector_query` (v31 `parse_and_validate_vector_query`, collection.cpp:9340).
struct VectorPlan {
    field_name: String,
    dim: usize,
    values: Vec<f32>,
    k: usize,
    ef: usize,
    alpha: f32,
    distance_threshold: f32,
    flat_search_cutoff: usize,
    query_doc: Option<u32>,
}

impl VectorPlan {
    /// `values` searched in the vector field `field_name` (`dim` dimensions) with `vq`'s `k`, `ef`, `alpha`,
    /// distance threshold and flat search cutoff; `query_doc` is the document they came from (`id:`), left out.
    fn new(
        field_name: String,
        dim: usize,
        values: Vec<f32>,
        vq: &ts_query::params::VectorQuery,
        query_doc: Option<u32>,
    ) -> Self {
        VectorPlan {
            field_name,
            dim,
            values,
            k: vq.k,
            ef: vq.ef as usize,
            alpha: vq.alpha,
            distance_threshold: vq.distance_threshold,
            flat_search_cutoff: vq.flat_search_cutoff,
            query_doc,
        }
    }
}

/// The vector field `field` of document `id` (a vector query's `id:`), with the document's seq id: v31's errors for
/// a document that does not exist and for one without a vector there.
fn document_vector(
    coll: &Collection,
    state: &crate::collection::SchemaState,
    id: &str,
    field: &str,
) -> ApiResult<(u32, Vec<f32>)> {
    let not_found = || ApiError::bad_request("Document id referenced in vector query is not found.");
    let seq_id = coll.doc_id_to_seq_id(id).map_err(|_| not_found())?.ok_or_else(not_found)?;
    let doc = coll.search_document(state, seq_id).ok_or_else(not_found)?;
    let invalid =
        || ApiError::bad_request("Document referenced in vector query does not contain a valid vector field.");
    let arr = doc.get(field).and_then(Value::as_array).ok_or_else(invalid)?;
    let values = arr.iter().map(|x| x.as_f64().map(|v| v as f32).ok_or_else(invalid)).collect::<ApiResult<_>>()?;
    Ok((seq_id, values))
}

fn parse_vector(
    coll: &Collection,
    state: &crate::collection::SchemaState,
    a: &SearchArgs,
    is_wildcard: bool,
    peers: &dyn Peers,
    per_page: &mut usize,
) -> ApiResult<Option<VectorPlan>> {
    if a.vector_query.is_empty() {
        return Ok(None);
    }
    let vq = parse_vector_query_with(&a.vector_query, false, &mut |field, image| {
        image_query(state, field, image, peers).map(Some)
    })?;
    let field = state.search_field(&vq.field_name);
    if vq.distance_threshold_given {
        let Some(f) = field else {
            return Err(ApiError::bad_request(format!(
                "Malformed vector query string: could not find a field named `{}`.",
                vq.field_name
            )));
        };
        if f.vec_dist == ts_schema::VecDist::Cosine && !(0.0..=2.0).contains(&vq.distance_threshold) {
            return Err(ApiError::bad_request(
                "Malformed vector query string: `distance_threshold` parameter must be a float between 0.0-2.0.",
            ));
        }
    }
    let Some(f) = field.filter(|f| f.num_dim > 0) else {
        return Err(ApiError::bad_request(format!("Field `{}` does not have a vector query index.", vq.field_name)));
    };
    if !f.index {
        return Err(ApiError::bad_request(format!(
            "Field `{}` is marked as a non-indexed field in the schema.",
            vq.field_name
        )));
    }
    let mut values = vq.values.clone();
    if !vq.queries.is_empty() {
        // v31 (collection.cpp:9362): each query embedded with the field's model, then averaged, or summed
        // with `query_weights`.
        if !state.embedding_fields.contains(&vq.field_name) {
            return Err(ApiError::bad_request("`queries` parameter is only supported for auto-embedding fields."));
        }
        let embeddings: Vec<Vec<f32>> = vq
            .queries
            .iter()
            .map(|q| embed_query(state, &vq.field_name, q, a, false, peers))
            .collect::<ApiResult<_>>()?;
        let mut acc = vec![0f32; f.num_dim];
        if vq.query_weights.is_empty() {
            for e in &embeddings {
                for (a, x) in acc.iter_mut().zip(e) {
                    *a += x;
                }
            }
            for a in &mut acc {
                *a /= embeddings.len() as f32;
            }
        } else {
            for (e, w) in embeddings.iter().zip(&vq.query_weights) {
                for (a, x) in acc.iter_mut().zip(e) {
                    *a += x * w;
                }
            }
        }
        values = acc;
    }
    let mut query_doc = None;
    if let Some(id) = &vq.id {
        let (seq_id, v) = document_vector(coll, state, id, &vq.field_name)?;
        values = v;
        query_doc = Some(seq_id);
    }
    // v31 (collection.cpp:9437): a wildcard search without vector values is not a vector search; its `k`
    // caps `per_page`.
    if is_wildcard && values.is_empty() && query_doc.is_none() {
        if vq.k != 0 {
            *per_page = (*per_page).min(vq.k);
        }
        return Ok(None);
    }
    Ok(Some(VectorPlan::new(vq.field_name.clone(), f.num_dim, values, &vq, query_doc)))
}

/// The `query_by` fields after weighting and the parsed query (v31 `init_index_search_args`,
/// collection.cpp:2826–3360).
struct TextPlan {
    fields: Vec<SearchField>,
    parsed: ParsedQuery,
    /// The query's synonym variants (v31 `q_synonyms`).
    synonyms: Vec<Vec<String>>,
    demote_synonym_match: bool,
    /// The auto-embedding field in `query_by`, whose model embeds the query text.
    embed_field: Option<String>,
    /// v31's prefix check of a remote model: the embedding field's `prefix` (collection.cpp:2926).
    embed_prefix: bool,
    num_embed_fields: usize,
    /// The most weighted field's locale, symbols and separators (the query's).
    locale: String,
    symbols: Vec<u8>,
    separators: Vec<u8>,
    /// The `query_by` fields whose own settings (locale, `symbols_to_index`, `token_separators`, stemming) tokenize
    /// the query differently from the most weighted field's, with the query as they tokenize it; `fields` holds the
    /// others. Each group is searched on its own and the matches merged (`run_text_search`). Deviation (v31 issues
    /// #1815, #2828): v31 searches every field with the most weighted field's tokens, so a stemmed field behind an
    /// unstemmed one missed `animals` → `anim`, and `mid-century` split by one field's separators missed in another.
    groups: Vec<(Vec<SearchField>, ParsedQuery)>,
}

impl TextPlan {
    /// The query tokens a `query_by` field is searched with.
    fn parsed_for(&self, field: &str) -> &ParsedQuery {
        self.groups.iter().find(|(fs, _)| fs.iter().any(|f| f.name == field)).map_or(&self.parsed, |(_, p)| p)
    }

    /// The groups' fields back with the most weighted field's tokens (v31's way), in weight order.
    fn ungroup(&mut self) {
        if self.groups.is_empty() {
            return;
        }
        for (fs, _) in std::mem::take(&mut self.groups) {
            self.fields.extend(fs);
        }
        self.fields.sort_by_key(|f| std::cmp::Reverse(f.weight));
    }

    /// One group as a plan of its own (no further groups).
    fn group_plan(&self, i: usize) -> TextPlan {
        let (fields, parsed) = self.groups[i].clone();
        TextPlan {
            fields,
            parsed,
            synonyms: self.synonyms.clone(),
            demote_synonym_match: self.demote_synonym_match,
            embed_field: None,
            embed_prefix: false,
            num_embed_fields: 0,
            locale: self.locale.clone(),
            symbols: self.symbols.clone(),
            separators: self.separators.clone(),
            groups: Vec::new(),
        }
    }
}

/// v31 `Collection::extract_field_name` (collection.cpp:2527) for `query_by` (string fields only).
///
/// Deviation: v31's wildcard error message loses its tail to operator precedence ("No field found matching
/// the pattern `"); the whole message is returned here.
fn expand_query_by(state: &crate::collection::SchemaState, name: &str) -> ApiResult<Vec<String>> {
    extract_field_name(state, name, true, true)
}

/// v31 `Collection::extract_field_name` (collection.cpp:2527); `only_strings` = `extract_only_string_fields`.
/// A reference (`$…`) and `id` come back as given, for the caller to resolve.
fn extract_field_name(
    state: &crate::collection::SchemaState,
    name: &str,
    only_strings: bool,
    handle_wildcard: bool,
) -> ApiResult<Vec<String>> {
    if name.starts_with('$') || name == "id" {
        return Ok(vec![name.to_string()]);
    }
    let is_wildcard = name.contains('*');
    if is_wildcard && !handle_wildcard {
        return Err(ApiError::bad_request(format!("Pattern `{name}` is not allowed.")));
    }
    let prefix = if is_wildcard { &name[..name.len() - 1] } else { name };
    let nested = state.schema.enable_nested_fields;
    let mut out = Vec::new();
    for f in state.search_fields.iter().filter(|f| f.name.starts_with(prefix)) {
        let exact_key_match = f.name.len() == name.len();
        let exact_primitive_match = exact_key_match && !f.is_object();
        let text_embedding = f.type_ == ts_schema::types::FLOAT_ARRAY && f.num_dim > 0;
        if only_strings && !f.is_string() && !text_embedding {
            if exact_primitive_match && !is_wildcard {
                return Err(ApiError::bad_request(format!("Field `{name}` should be a string or a string array.")));
            }
            continue;
        }
        if !exact_key_match && !is_wildcard && !f.nested {
            continue;
        }
        let object_child = nested && f.name.len() > name.len() && f.name.as_bytes()[name.len()] == b'.';
        if exact_primitive_match || (is_wildcard && f.index) || text_embedding || object_child {
            out.push(f.name.clone());
        }
    }
    if out.is_empty() {
        return Err(ApiError::not_found(if is_wildcard && only_strings {
            format!("No string or string array field found matching the pattern `{name}` in the schema.")
        } else if is_wildcard {
            format!("No field found matching the pattern `{name}` in the schema.")
        } else {
            format!("Could not find a field named `{name}` in the schema.")
        }));
    }
    Ok(out)
}

/// `StringUtils::split(s, out, ",")`: trimmed, empty pieces dropped.
fn split_names(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// v31 `Collection::process_highlight_fields` (collection.cpp:5057): the fields to highlight and the searched
/// tokens each holds. Names that do not resolve are skipped, as v31 ignores the error there.
#[allow(clippy::type_complexity)]
fn highlight_items(
    ix: &ts_index::Index,
    state: &crate::collection::SchemaState,
    a: &SearchArgs,
    plan: Option<&TextPlan>,
    qtoken_set: &BTreeMap<String, text::QTokenLeaf>,
    settings: &crate::collection::OwnedSettings,
    boolean: Option<&(ts_search::boolean::BoolHighlight, Vec<String>)>,
) -> Vec<HighlightItem> {
    let expand = |names: &[String], only_strings: bool| -> Vec<String> {
        names.iter().flat_map(|n| extract_field_name(state, n, only_strings, true).unwrap_or_default()).collect()
    };
    let full: BTreeSet<String> = expand(&split_names(&a.highlight_full_fields), true).into_iter().collect();
    let explicit = split_names(&a.highlight_fields);
    let names: Vec<String> = if explicit.is_empty() {
        let nested = state.schema.enable_nested_fields;
        let inc: Vec<String> = a.include_fields.iter().cloned().collect();
        let exc: Vec<String> = a.exclude_fields.iter().cloned().collect();
        let include_full = prune::expand(&inc, &state.search_fields, nested, false);
        let exclude_full = prune::expand(&exc, &state.search_fields, nested, true);
        // A boolean search without `query_by` highlights the fields it searched.
        let searched: Vec<String> = match boolean {
            Some((_, defaults)) if a.search_fields.is_empty() => defaults.clone(),
            _ => expand(&a.search_fields, false),
        };
        searched
            .into_iter()
            .filter(|n| !exclude_full.contains(n) && (include_full.is_empty() || include_full.contains(n)))
            .collect()
    } else {
        expand(&explicit, false)
    };
    // v31 `q_tokens`: the include tokens, then the phrase tokens ("*" for a wildcard query); a field searched with
    // its own tokens (`TextPlan::groups`) is highlighted with them.
    let q_tokens_of = |field: &str| -> Vec<String> {
        match plan {
            None => vec!["*".to_string()],
            Some(p) => {
                let parsed = p.parsed_for(field);
                parsed.include.iter().cloned().chain(parsed.phrases.iter().flatten().cloned()).collect()
            }
        }
    };
    names
        .into_iter()
        .filter_map(|n| state.search_field(&n).cloned())
        .map(|field| {
            let q_tokens = q_tokens_of(&field.name);
            // A field `q` searched as written (`case_sensitive`) has its leaves in its as-written index, matched by
            // spelling.
            let written = plan.is_some_and(|p| {
                p.fields
                    .iter()
                    .chain(p.groups.iter().flat_map(|(fs, _)| fs.iter()))
                    .any(|f| f.name == field.name && f.str_name.ends_with(ts_index::analyze::CASE_SUFFIX))
            });
            let (mut qtoken_leaves, mut case_leaves) = if written {
                (
                    BTreeMap::new(),
                    highlight::qtoken_leaves(
                        ix,
                        &field,
                        &ts_index::analyze::case_field(&field.name),
                        qtoken_set,
                        &q_tokens,
                    ),
                )
            } else {
                (highlight::qtoken_leaves(ix, &field, &field.name, qtoken_set, &q_tokens), BTreeMap::new())
            };
            highlight::add_original_query_leaves(
                ix,
                &field,
                &a.original_nl_query,
                &settings.symbols,
                &settings.separators,
                &mut qtoken_leaves,
            );
            // The boolean query's terms in this field, as exact candidates; its `caseSensitive:` ones by spelling.
            let exact = |t: &String| text::QTokenLeaf { root_len: t.len(), num_typos: 0, is_prefix_searched: false };
            if let Some((b, _)) = boolean {
                for t in b.terms.get(&field.name).into_iter().flatten() {
                    qtoken_leaves.entry(t.clone()).or_insert_with(|| exact(t));
                }
                for t in b.spellings.get(&field.name).into_iter().flatten() {
                    case_leaves.entry(t.clone()).or_insert_with(|| exact(t));
                }
            }
            let infix = plan.is_some_and(|p| {
                p.fields.iter().any(|f| f.name == field.name && f.infix != ts_query::params::Enable::Off)
            });
            let lead_only = boolean.and_then(|(b, _)| b.lead_only.get(&field.name).cloned()).unwrap_or_default();
            HighlightItem { fully: full.contains(&field.name), field, qtoken_leaves, case_leaves, infix, lead_only }
        })
        .collect()
}

/// The fields a boolean search without `q` ranks over, as `q`'s: its default fields (`query_by` in order; every
/// string field without one) and then the other fields its words name, weighed as `q` weighs `query_by`
/// (`query_by_weights` when given, else by order: `weigh_fields`).
fn boolean_rank_fields(
    state: &crate::collection::SchemaState,
    a: &SearchArgs,
    defaults: &[String],
    words: &[ts_search::boolean::RankWord<'_>],
) -> Vec<SearchField> {
    let mut names: Vec<String> = defaults.to_vec();
    for t in words.iter().flat_map(|w| w.per_field.iter()) {
        if !names.contains(&t.field) {
            names.push(t.field.clone());
        }
    }
    let given: &[u32] = if a.search_fields.is_empty() { &[] } else { &a.query_by_weights };
    let fields: Vec<SearchField> = names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| state.search_field(n).map(|f| (i, f)))
        .map(|(i, f)| SearchField {
            name: f.name.clone(),
            str_name: f.faceted_name(),
            weight: given.get(i).map_or(0, |w| i64::from(*w)),
            num_typos: 0,
            prefix: false,
            is_array: f.is_array(),
            locale: f.locale.clone(),
            infix: ts_query::params::Enable::Off,
            infix_index: false,
        })
        .collect();
    weigh_fields(fields, given)
}

/// v31 `Collection::process_search_field_weights` (collection.cpp:4915).
pub fn weigh_fields(fields: Vec<SearchField>, given: &[u32]) -> Vec<SearchField> {
    if given.is_empty() {
        return fields
            .into_iter()
            .enumerate()
            .map(|(i, mut f)| {
                f.weight = (FIELD_MAX_WEIGHT - i as i64).max(0);
                f
            })
            .collect();
    }
    let in_desc_order = given.windows(2).all(|w| w[1] <= w[0]);
    let under_max = given.iter().all(|w| i64::from(*w) <= FIELD_MAX_WEIGHT);
    if in_desc_order && under_max {
        return fields;
    }
    // Sorted on weight (stable: equal weights keep their order), then normalized to 0..=15.
    let mut order: Vec<usize> = (0..fields.len()).collect();
    order.sort_by(|a, b| fields[*b].weight.cmp(&fields[*a].weight));
    let mut weights: Vec<i64> = Vec::with_capacity(order.len());
    let mut out = Vec::with_capacity(order.len());
    for (i, &idx) in order.iter().enumerate() {
        let w = if i == 0 {
            FIELD_MAX_WEIGHT
        } else if fields[idx].weight == fields[order[i - 1]].weight {
            weights[i - 1]
        } else {
            (weights[i - 1] - 1).max(0)
        };
        weights.push(w);
        let mut f = fields[idx].clone();
        f.weight = w;
        out.push(f);
    }
    out
}

fn prepare_text(
    state: &crate::collection::SchemaState,
    a: &SearchArgs,
    vector_field: Option<&str>,
    peers: &dyn Peers,
) -> ApiResult<TextPlan> {
    let mut fields: Vec<SearchField> = Vec::new();
    let mut ignored_missing_fields = false;
    let mut num_embed_fields = 0usize;
    let mut embed_field: Option<String> = None;
    let mut embed_prefix = false;
    let mut query_by_weights: Vec<u32> = Vec::new();
    for (i, name) in a.search_fields.iter().enumerate() {
        if name == "id" {
            return Err(ApiError::bad_request("Cannot use `id` as a query by field."));
        }
        if name.starts_with('$') && name.contains('(') && name.contains(')') {
            return Err(ApiError::bad_request("Query by reference is not yet supported."));
        }
        let expanded = match expand_query_by(state, name) {
            Ok(e) => e,
            // Deviation (v31 issue #1051): an object field of the schema whose children no document has written yet
            // holds nothing to search (v31: 404 "Could not find a field named `metadata` in the schema.").
            Err(e) if e.code == 404 && state.search_field(name).is_some_and(ts_schema::Field::is_object) => continue,
            Err(e) if e.code == 404 && !a.validate_field_names => {
                ignored_missing_fields = true;
                continue;
            }
            Err(e) => return Err(e),
        };
        for ename in expanded {
            let Some(f) = state.search_field(&ename) else {
                if !a.validate_field_names {
                    ignored_missing_fields = true;
                    continue;
                }
                return Err(ApiError::not_found(format!("Could not find `{ename}` field in the schema.")));
            };
            if f.num_dim > 0 {
                // An embedding field turns the query text into the vector query (collection.cpp:2866).
                num_embed_fields += 1;
                if num_embed_fields > 1 || vector_field.is_some_and(|v| v != f.name) {
                    return Err(ApiError::bad_request("Only one embedding field is allowed in the query."));
                }
                if !f.index {
                    return Err(ApiError::bad_request(format!(
                        "Field `{}` is marked as a non-indexed field in the schema.",
                        f.name
                    )));
                }
                if a.raw_query == "*" {
                    continue;
                }
                if !state.embedding_fields.contains(&f.name) {
                    return Err(ApiError::bad_request(format!(
                        "Vector field `{}` is not an auto-embedding field, do not use `query_by` with it, use `vector_query` instead.",
                        f.name
                    )));
                }
                embed_field = Some(f.name.clone());
                embed_prefix = (a.prefixes.len() == 1 && a.prefixes[0])
                    || (a.prefixes.len() > 1 && a.prefixes.get(i) == Some(&true));
                continue;
            }
            let pick = |v: &[u32]| v.get(i).or_else(|| v.first()).copied().unwrap_or(2);
            // v31 collects a weight per text field only (an embedding field `continue`s before).
            if !a.query_by_weights.is_empty() {
                query_by_weights.push(a.query_by_weights.get(i).copied().unwrap_or(0));
            }
            // `case_sensitive` (not in v31): the field's as-written index, words as typed, no typos (a typo there
            // could be the case itself).
            let as_written = a.case_sensitive.get(i).or_else(|| a.case_sensitive.first()).copied().unwrap_or(false);
            if as_written && !f.case_sensitive {
                return Err(ApiError::bad_request(format!(
                    "Field `{}` is not indexed as written: set `\"case_sensitive\": true` on it to search it case-sensitively.",
                    f.name
                )));
            }
            fields.push(SearchField {
                name: ename.clone(),
                str_name: if as_written { ts_index::analyze::case_field(&f.name) } else { f.faceted_name() },
                weight: a.query_by_weights.get(i).map_or(0, |w| i64::from(*w)),
                num_typos: if as_written { 0 } else { pick(&a.num_typos) },
                prefix: a.prefixes.get(i).or_else(|| a.prefixes.first()).copied().unwrap_or(true),
                is_array: f.is_array(),
                locale: f.locale.clone(),
                infix: a.infixes.get(i).or_else(|| a.infixes.first()).copied().unwrap_or(ts_query::params::Enable::Off),
                infix_index: f.infix,
            });
        }
    }
    let _ = ignored_missing_fields;
    if !query_by_weights.is_empty() && fields.len() != query_by_weights.len() {
        return Err(ApiError::bad_request("Error, query_by_weights.size != query_by.size."));
    }
    for sf in &fields {
        let f = state.search_field(&sf.name).expect("checked above");
        if !f.index {
            return Err(ApiError::bad_request(format!(
                "Field `{}` is marked as a non-indexed field in the schema.",
                sf.name
            )));
        }
        if !f.is_string() {
            return Err(ApiError::bad_request(format!("Field `{}` should be a string or a string array.", sf.name)));
        }
    }
    let fields = weigh_fields(fields, &query_by_weights);
    if fields.is_empty() && a.search_fields.is_empty() && embed_field.is_none() {
        return Err(ApiError::bad_request("Missing `query_by` parameter."));
    }
    let settings = state.index_settings();
    let (locale, symbols, separators) = match fields.first().and_then(|f| state.search_field(&f.name)) {
        Some(f) => {
            let sym: Vec<u8> = f.symbols_to_index.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect();
            let sep: Vec<u8> = f.token_separators.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect();
            (
                f.locale.clone(),
                if sym.is_empty() { settings.symbols.clone() } else { sym },
                if sep.is_empty() { settings.separators.clone() } else { sep },
            )
        }
        None => (String::new(), settings.symbols.clone(), settings.separators.clone()),
    };
    let stopwords = if a.stopwords_set.is_empty() { None } else { peers.stopwords(&a.stopwords_set) };
    // v31 cuts a pre-segmented query at spaces only when it has fields to search (collection.cpp:3321).
    let already_segmented = a.pre_segmented_query && !fields.is_empty();
    // v31 parses the query with the most weighted field's stemmer (collection.cpp:3324).
    let stemmer = fields.first().and_then(|f| state.search_field(&f.name)).and_then(|f| f.stemmer.get());
    let as_written = |sf: &SearchField| sf.str_name.ends_with(ts_index::analyze::CASE_SUFFIX);
    let first_written = fields.first().is_some_and(as_written);
    let o = text::QueryOptions {
        locale: &locale,
        symbols: &symbols,
        separators: &separators,
        stopwords: stopwords.as_ref(),
        already_segmented,
        stemmer,
        as_written: first_written,
    };
    let parsed = text::parse_search_query(&a.raw_query, &o);
    // Each field's own tokenization of the query, where its settings differ from the most weighted field's (see
    // `TextPlan::groups`); a field whose settings are the same, or whose tokens come out the same, stays with it.
    let own = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
    // A field searched as written tokenizes the query its own way: case kept, unstemmed.
    let key_of = |f: &ts_schema::Field, written: bool| {
        let sym = if f.symbols_to_index.is_empty() { settings.symbols.clone() } else { own(&f.symbols_to_index) };
        let sep = if f.token_separators.is_empty() { settings.separators.clone() } else { own(&f.token_separators) };
        (
            f.locale.clone(),
            sym,
            sep,
            f.stem && !written,
            if written { String::new() } else { f.stem_dictionary.clone() },
            written,
        )
    };
    let first_key = fields.first().and_then(|sf| state.search_field(&sf.name).map(|f| key_of(f, as_written(sf))));
    let mut kept: Vec<SearchField> = Vec::with_capacity(fields.len());
    let mut groups: Vec<(Vec<SearchField>, ParsedQuery)> = Vec::new();
    for (i, sf) in fields.into_iter().enumerate() {
        let Some(f) = state.search_field(&sf.name) else {
            kept.push(sf);
            continue;
        };
        let key = key_of(f, as_written(&sf));
        if i == 0 || Some(&key) == first_key.as_ref() {
            kept.push(sf);
            continue;
        }
        let fo = text::QueryOptions {
            locale: &key.0,
            symbols: &key.1,
            separators: &key.2,
            stopwords: stopwords.as_ref(),
            already_segmented,
            stemmer: f.stemmer.get(),
            as_written: key.5,
        };
        let fparsed = text::parse_search_query(&a.raw_query, &fo);
        let same =
            |p: &ParsedQuery| p.include == parsed.include && p.exclude == parsed.exclude && p.phrases == parsed.phrases;
        if same(&fparsed) {
            kept.push(sf);
        } else if let Some(g) = groups
            .iter_mut()
            .find(|(_, p)| p.include == fparsed.include && p.exclude == fparsed.exclude && p.phrases == fparsed.phrases)
        {
            g.0.push(sf);
        } else {
            groups.push((vec![sf], fparsed));
        }
    }
    let fields = kept;
    Ok(TextPlan {
        fields,
        parsed,
        synonyms: Vec::new(),
        demote_synonym_match: a.demote_synonym_match,
        embed_field,
        embed_prefix,
        num_embed_fields,
        locale,
        symbols,
        separators,
        groups,
    })
}

/// The synonym sets a search expands its query with: the search's own (`synonym_sets`), then the collection's,
/// each once. Deviation: v31 merges them through a `std::unordered_set`, so their order is the hash order.
pub fn merged_synonym_sets(collection_sets: &[String], search_sets: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in search_sets.iter().chain(collection_sets.iter()) {
        if !name.is_empty() && !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

/// v31's keyword-search settings from the request.
fn text_options(a: &SearchArgs, state: &crate::collection::SchemaState, drop_mode: DropTokensParam) -> TextOptions {
    let token_order = match a.token_order {
        TokenOrdering::Frequency => TokenOrder::Frequency,
        TokenOrdering::MaxScore => TokenOrder::MaxScore,
        TokenOrdering::NotSet if state.schema.default_sorting_field.is_empty() => TokenOrder::Frequency,
        TokenOrdering::NotSet => TokenOrder::MaxScore,
    };
    TextOptions {
        match_type: a.match_type,
        prioritize_exact_match: a.prioritize_exact_match,
        prioritize_token_position: a.prioritize_token_position,
        prioritize_num_matching_fields: a.prioritize_num_matching_fields,
        token_order,
        typo_tokens_threshold: a.typo_tokens_threshold,
        drop_tokens_threshold: a.drop_tokens_threshold,
        drop_tokens_mode: drop_mode,
        max_candidates: a.max_candidates,
        min_len_1typo: a.min_len_1typo,
        min_len_2typo: a.min_len_2typo,
        exhaustive_search: a.exhaustive_search,
        enable_typos_for_numerical_tokens: a.enable_typos_for_numerical_tokens,
        enable_typos_for_alpha_numerical_tokens: a.enable_typos_for_alpha_numerical_tokens,
        split_join_tokens: a.split_join_tokens,
        max_extra_prefix: a.max_extra_prefix,
        max_extra_suffix: a.max_extra_suffix,
        stopwords: None,
    }
}

/// What a keyword search runs over (`run_text_search`): the documents in `filter` (all when `None`) but
/// `excluded` (`-` exclusions and the curated documents, `curated`), ranked by `sorts`.
#[derive(Clone, Copy)]
struct TextRun<'a> {
    ix: &'a ts_index::Index,
    opts: &'a TextOptions,
    filter: Option<&'a RoaringBitmap>,
    excluded: &'a RoaringBitmap,
    sorts: &'a [SortSpec],
    group: Option<&'a GroupSpec<'a>>,
    curated: &'a RoaringBitmap,
    budget: &'a ts_search::budget::Budget,
    lazy_top: Option<usize>,
    top_only: Option<usize>,
    universe: Option<&'a text::Universe>,
}

/// Runs the keyword search of `plan` over the documents of `run`.
fn run_text_search(run: &TextRun<'_>, plan: &TextPlan) -> ApiResult<text::TextResults> {
    let mut out = run_text_search_one(run, plan)?;
    // The fields that tokenize the query their own way (`TextPlan::groups`): searched with their tokens, their
    // matches added, each document keeping its best result. A group's best `top_only` / `lazy_top` documents hold
    // the best of its matches, so the best of the union are among the two sets.
    for i in 0..plan.groups.len() {
        let g = run_text_search_one(run, &plan.group_plan(i))?;
        let offset = out.searched_query_tokens.len() as u32;
        out.ids |= &g.ids;
        out.searched_query_tokens.extend(g.searched_query_tokens);
        for (id, sc) in g.best {
            if out.best.get(&id).is_none_or(|b| sc > *b) {
                out.best.insert(id, sc);
                match g.query_index.get(&id) {
                    Some(q) => {
                        out.query_index.insert(id, q + offset);
                    }
                    None => {
                        out.query_index.remove(&id);
                    }
                }
            }
        }
        for (k, v) in g.qtoken_set {
            out.qtoken_set.entry(k).or_insert(v);
        }
        out.top_only |= g.top_only;
    }
    Ok(out)
}

/// `run_text_search` for one set of fields searched with the same tokens.
fn run_text_search_one(run: &TextRun<'_>, plan: &TextPlan) -> ApiResult<text::TextResults> {
    let TextRun { ix, opts, filter, excluded, sorts, group, curated, budget, lazy_top, top_only, universe } = *run;
    if plan.fields.is_empty() {
        return Ok(text::TextResults::default());
    }
    let phrase = phrase_search(ix, plan);
    let phrases = phrase.as_ref().map(|p| p.ids.clone());
    // v31 `do_phrase_search` narrows the filter to the phrase matches (index.cpp:6229).
    let narrowed: Option<RoaringBitmap> = match (filter, &phrases) {
        (Some(f), Some(p)) => Some(f & &(p - excluded)),
        (None, Some(p)) => Some(p - excluded),
        (Some(f), None) => Some(f.clone()),
        (None, None) => None,
    };
    if plan.parsed.include.len() == 1 && plan.parsed.include[0] == "*" {
        // Phrase- or exclusion-only query: every document left, scored with the best phrase bonus of its
        // fields (`phrase_search`), 100 without phrases.
        let ids = match narrowed {
            Some(n) => n - excluded,
            None => &ix.seq_ids - excluded,
        };
        let mut best = text::IdMap::with_capacity_and_hasher(ids.len() as usize, Default::default());
        let sorter = rank::Sorter::new(sorts, ix);
        for id in &ids {
            let m = phrase.as_ref().map_or(100, |p| {
                p.scores.iter().filter(|(_, s)| s.contains(id)).map(|(score, _)| *score).max().unwrap_or(0)
            });
            best.insert(id, sorter.score(id, m));
        }
        return Ok(text::TextResults { best, ids, ..Default::default() });
    }
    let tokens = text::query_tokens(&plan.parsed.include);
    let sorter = rank::Sorter::new(sorts, ix);
    let mut ts = TextSearch::new(ix, &plan.fields, narrowed.as_ref(), excluded, opts, |id, aggregated| {
        sorter.score(id, aggregated)
    });
    ts.universe = universe;
    ts.group = group;
    ts.synonyms.clone_from(&plan.synonyms);
    ts.demote_synonym_match = plan.demote_synonym_match;
    ts.has_curated = !curated.is_empty();
    ts.curated_ids = Some(curated);
    ts.budget = Some(budget);
    ts.text_score_needed = sorts.iter().take(3).any(|s| matches!(s.kind, SortKind::TextMatch));
    ts.lazy_top = lazy_top;
    ts.top_only = top_only;
    ts.run(&tokens);
    if !tokens.is_empty() && plan.fields.iter().any(|f| f.infix != ts_query::params::Enable::Off) {
        ts.run_infix(&tokens).map_err(ApiError::bad_request)?;
    }
    Ok(ts.results)
}

/// `boolean_query` (not in v31, `ts_query::boolean`): the fields it may read and the parsed query. Its words search
/// the `query_by` fields (every indexed string field when there are none); `field:` names any string field of the
/// collection; a field that references another collection (`author:`) is resolved by `boolean_meta`.
#[allow(clippy::type_complexity)]
fn boolean_spec<'s>(
    state: &'s crate::collection::SchemaState,
    a: &SearchArgs,
    plan: Option<&TextPlan>,
) -> ApiResult<(Vec<ts_search::boolean::BoolField<'s>>, Vec<usize>, ts_query::boolean::BoolNode)> {
    let settings = state.index_settings();
    let own = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
    let fields: Vec<ts_search::boolean::BoolField<'s>> = state
        .search_fields
        .iter()
        .filter(|f| f.index && f.is_string() && f.num_dim == 0)
        .map(|f| ts_search::boolean::BoolField {
            name: f.name.clone(),
            is_array: f.is_array(),
            locale: f.locale.clone(),
            symbols: if f.symbols_to_index.is_empty() { settings.symbols.clone() } else { own(&f.symbols_to_index) },
            separators: if f.token_separators.is_empty() {
                settings.separators.clone()
            } else {
                own(&f.token_separators)
            },
            stemmer: f.stemmer.get(),
            case_sensitive: f.case_sensitive,
            ingress: f.ingress,
        })
        .collect();
    let wanted: Vec<String> = match plan {
        Some(p) => {
            let mut v: Vec<(i64, String)> = p
                .fields
                .iter()
                .chain(p.groups.iter().flat_map(|(fs, _)| fs.iter()))
                .map(|f| (f.weight, f.name.clone()))
                .collect();
            v.sort_by_key(|(w, _)| std::cmp::Reverse(*w));
            v.into_iter().map(|(_, n)| n).collect()
        }
        None => a.search_fields.iter().filter_map(|n| expand_query_by(state, n).ok()).flatten().collect(),
    };
    let mut default_fields: Vec<usize> =
        wanted.iter().filter_map(|n| fields.iter().position(|f| &f.name == n)).collect();
    if default_fields.is_empty() {
        default_fields = (0..fields.len()).collect();
    }
    let known = |name: &str| {
        fields.iter().any(|f| f.name == name)
            || name == ts_search::boolean::INGRESS
            || boolean_reference(state, name).is_some()
    };
    let node = ts_query::boolean::parse(&a.boolean_query, &known)
        .map_err(|e| ApiError::bad_request(format!("Parameter `boolean_query` is malformed: {e}.")))?;
    Ok((fields, default_fields, node))
}

/// The collection `name` references: `author` for `author.id` (or `author`) with a `reference`.
fn boolean_reference(state: &crate::collection::SchemaState, name: &str) -> Option<String> {
    ts_query::filter::boolean_reference(&state.search_schema, name)
}

/// A referencing field's value in a boolean query (`author:"Ann Lee"`): the documents whose reference points
/// at a document of the other collection with that `name` (`$authors(name:=…)`).
fn boolean_meta(
    coll: &Collection,
    state: &crate::collection::SchemaState,
    peers: &dyn Peers,
    field: &str,
    value: &str,
) -> Result<RoaringBitmap, String> {
    let Some(other) = boolean_reference(state, field) else { return Err(format!("Unknown field `{field}`.")) };
    if value.contains('`') {
        return Err(format!("`{field}:` values cannot hold a backtick."));
    }
    let filter = format!("${other}(name:=`{value}`)");
    coll.filter_with(&filter, peers, true, ts_query::params::DEFAULT_FILTER_BY_CANDIDATES)
        .map(|r| r.map_or_default(|r| r.ids))
        .map_err(|e| format!("`{field}:{value}`: {}", e.message))
}

/// The documents a text query's own tokens reach (`text::Universe`): each field's postings of its tokens, the last
/// one's completions where it is searched as a prefix, and the phrases' tokens. None when the plan cannot use a
/// lazy filter (infix matches any term; a phrase- or exclusion-only query is the filter itself) or when they are
/// many: past an eighth of the collection, or past `filter_matches`, the filter's estimated documents (then the
/// filter evaluated whole reads fewer: an `IN` list of 80 numbers next to a two-word query took 276 ms among the
/// query's 156k documents, 3 ms whole).
fn lazy_universe(ix: &ts_index::Index, plan: &TextPlan, filter_matches: u64) -> Option<text::Universe> {
    let limit = (ix.seq_ids.len() as usize / 8).max(4096).min(usize::try_from(filter_matches).unwrap_or(usize::MAX));
    let mut ids = RoaringBitmap::new();
    let groups = std::iter::once((&plan.fields, &plan.parsed)).chain(plan.groups.iter().map(|(f, p)| (f, p)));
    for (fields, parsed) in groups {
        if parsed.include.is_empty()
            || parsed.include == ["*"]
            || fields.iter().any(|f| f.infix != ts_query::params::Enable::Off)
        {
            return None;
        }
        let tokens = text::query_tokens(&parsed.include);
        for f in fields {
            let Some(tf) = ix.text.get(&f.str_name) else { continue };
            let add = |p: ts_index::Postings<'_>, ids: &mut RoaringBitmap| -> bool {
                if p.len() > limit {
                    return false;
                }
                *ids |= RoaringBitmap::from_sorted_iter(p.ids()).unwrap_or_default();
                (ids.len() as usize) <= limit
            };
            for t in &tokens {
                if t.is_prefix_searched && f.prefix {
                    for (term, p) in tf.range_from(&t.value) {
                        if !term.starts_with(t.value.as_str()) {
                            break;
                        }
                        if !add(p, &mut ids) {
                            return None;
                        }
                    }
                } else if let Some(p) = tf.get(&t.value)
                    && !add(p, &mut ids)
                {
                    return None;
                }
            }
            for t in parsed.phrases.iter().flatten() {
                if let Some(p) = tf.get(t.as_str())
                    && !add(p, &mut ids)
                {
                    return None;
                }
            }
        }
    }
    Some(text::Universe::new(ids))
}

/// The documents of `field` holding every token of `phrase` in a row (v31 `posting_t::get_phrase_matches`).
fn phrase_docs(ix: &ts_index::Index, field: &SearchField, phrase: &[String]) -> RoaringBitmap {
    let mut out = RoaringBitmap::new();
    // The field's index (`str_name`: its own, or the one as written when searched with `case_sensitive`).
    let Some(tf) = ix.text.get(&field.str_name) else { return out };
    let postings: Option<Vec<_>> = phrase.iter().map(|t| tf.get(t.as_str())).collect();
    let Some(postings) = postings else { return out };
    ts_index::postings::for_each_common(&postings, |id, offs| {
        if ts_search::positions::phrase_match(offs) {
            out.insert(id);
        }
    });
    out
}

/// v31 `Index::handle_exclusion` (index.cpp:6516): documents holding an excluded token or phrase.
fn exclusion_ids(ix: &ts_index::Index, plan: &TextPlan) -> RoaringBitmap {
    let mut out = RoaringBitmap::new();
    for (fields, parsed) in std::iter::once((&plan.fields, &plan.parsed)).chain(plan.groups.iter().map(|(f, p)| (f, p)))
    {
        for f in fields {
            for phrase in &parsed.exclude {
                out |= phrase_docs(ix, f, phrase);
            }
        }
    }
    out
}

/// The phrases of a query: the documents where every phrase matches in some field, and per field the
/// documents that score its phrase bonus (`100000 + weight`).
struct PhraseMatches {
    ids: RoaringBitmap,
    scores: Vec<(i64, RoaringBitmap)>,
}

/// v31 `Index::do_phrase_search` (index.cpp:6059), its phrase loop:
/// - nothing matches when some phrase has no posting list in any field;
/// - a phrase's matches are the union over fields, the query's the intersection over phrases;
/// - a field's phrase bonus goes to the first 10000 matches (lowest seq_ids) of each phrase in that field; after
///   the first phrase, when the matches so far are fewer than that, only those of them are eligible; and each
///   field's list keeps only what is still in the intersection.
fn phrase_search(ix: &ts_index::Index, plan: &TextPlan) -> Option<PhraseMatches> {
    const PHRASE_SCORE_CAP: usize = 10_000;
    if plan.parsed.phrases.is_empty() {
        return None;
    }
    let mut scores: Vec<(i64, RoaringBitmap)> =
        plan.fields.iter().map(|f| (100_000 + f.weight, RoaringBitmap::new())).collect();
    let has_postings = |f: &SearchField, phrase: &[String]| {
        !phrase.is_empty()
            && ix.text.get(&f.str_name).is_some_and(|tf| phrase.iter().all(|t| tf.contains_term(t.as_str())))
    };
    if !plan.parsed.phrases.iter().all(|ph| plan.fields.iter().any(|f| has_postings(f, ph))) {
        return Some(PhraseMatches { ids: RoaringBitmap::new(), scores });
    }
    let mut result: Option<RoaringBitmap> = None;
    for (pi, phrase) in plan.parsed.phrases.iter().enumerate() {
        let mut union = RoaringBitmap::new();
        for (i, f) in plan.fields.iter().enumerate() {
            let field_ids = phrase_docs(ix, f, phrase);
            if field_ids.is_empty() {
                continue;
            }
            let mut eligible: RoaringBitmap = field_ids.iter().take(PHRASE_SCORE_CAP).collect();
            if let Some(so_far) = result.as_ref().filter(|r| pi != 0 && (r.len() as usize) < eligible.len() as usize) {
                eligible &= so_far;
            }
            scores[i].1 |= eligible;
            union |= field_ids;
        }
        if union.is_empty() {
            result = Some(RoaringBitmap::new());
            break;
        }
        let r = match result {
            None => union,
            Some(r) => r & union,
        };
        let empty = r.is_empty();
        if pi != 0 {
            for (_, ids) in &mut scores {
                *ids &= &r;
            }
        }
        result = Some(r);
        if empty {
            break;
        }
    }
    Some(PhraseMatches { ids: result.unwrap_or_default(), scores })
}

/// v31 group field validation (collection.cpp:2996): each name expanded (an object field to its children; no
/// patterns), then checked. `None` = no group_by; an empty list = every field was skipped under
/// `validate_field_names: false`.
fn parse_group_by(state: &crate::collection::SchemaState, a: &SearchArgs) -> ApiResult<Option<Vec<String>>> {
    if a.group_by_fields.is_empty() {
        return Ok(None);
    }
    let mut expanded = Vec::new();
    for name in &a.group_by_fields {
        match extract_field_name(state, name, false, false) {
            Ok(names) => expanded.extend(names),
            Err(e) if e.code == 404 && !a.validate_field_names => {}
            Err(e) => return Err(e),
        }
    }
    let mut out = Vec::new();
    for name in expanded {
        if name == "id" {
            return Err(ApiError::bad_request("Cannot use `id` as a group by field."));
        }
        let Some(f) = state.search_field(&name) else {
            if !a.validate_field_names {
                continue;
            }
            return Err(ApiError::not_found(format!("Could not find a field named `{name}` in the schema.")));
        };
        if !f.facet {
            return Err(ApiError::bad_request(format!("Group by field `{name}` should be a facet field.")));
        }
        out.push(name);
    }
    Ok(Some(out))
}
