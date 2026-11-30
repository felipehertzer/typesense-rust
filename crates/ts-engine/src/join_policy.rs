//! An API key's join policy (`joins` on the key, `__typesense_join_policy` among a request's embedded
//! parameters): which collections a request may join and which of their fields it may read. Port of v31
//! collection_manager.cpp:2253-3214 (`normalize_join_policy`, `resolve_join_policy`, `validate_join_filter`,
//! `validate_join_sorts`, `apply_join_projection_policy`, `apply_join_facet_policy`, `enforce_join_policy`,
//! `enforce_join_policy_for_params`, `prepare_execution_join_policy`) and the in-search checks of
//! `collection_search_args_t` (`filter_reference_facets`, `prune_reference_facet_parent`,
//! `validate_post_curation_filter_sort`).

use crate::collection::Collection;
use crate::facets::Facet;
use crate::references::Peers;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use ts_query::filter::{FilterNode, FilterNodeKind};
use ts_query::params::{
    AUTH_JOIN_POLICY_PARAM, JoinPolicyContext, Params, RefIncludeExcludeFields, ResolvedJoinPolicy, SearchArgs, SortBy,
};
use ts_schema::{ApiError, ApiResult};

fn not_allowed(name: &str) -> ApiError {
    ApiError::new(403, format!("Joining collection `{name}` is not allowed by this API key."))
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map_or_default(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
}

/// v31 `canonicalize_join_field_policy`: no `allowed_fields` is `["*"]`; both lists sorted, without repeats.
fn canonical_policy(p: &Value) -> Value {
    let mut allowed =
        if p.get("allowed_fields").is_some() { strings(p.get("allowed_fields")) } else { vec!["*".to_string()] };
    let mut denied = strings(p.get("denied_fields"));
    allowed.sort();
    allowed.dedup();
    denied.sort();
    denied.dedup();
    json!({"allowed_fields": allowed, "denied_fields": denied})
}

/// v31 `normalize_join_policy`: the policies under their collections' names (an alias names its collection).
pub fn normalize(joins: &Value, peers: &dyn Peers) -> ApiResult<Map<String, Value>> {
    let mut out = Map::new();
    let mut items: Vec<(&String, &Value)> = joins.as_object().map_or_default(|o| o.iter().collect());
    items.sort_by(|a, b| a.0.cmp(b.0));
    for (name, policy) in items {
        let canonical = peers.collection(name).map_or_else(|| name.clone(), |c| c.name());
        let p = canonical_policy(policy);
        if out.get(&canonical).is_some_and(|e| *e != p) {
            return Err(ApiError::new(
                403,
                format!("Conflicting join policies are configured for collection `{canonical}`."),
            ));
        }
        out.insert(canonical, p);
    }
    Ok(out)
}

/// v31 `init_join_policy_context`: the context of the embedded parameters' policy, None without one.
pub fn context_from_embedded(
    embedded: &Map<String, Value>,
    peers: &dyn Peers,
) -> ApiResult<Option<Arc<JoinPolicyContext>>> {
    match embedded.get(AUTH_JOIN_POLICY_PARAM) {
        None => Ok(None),
        Some(p) => Ok(Some(Arc::new(JoinPolicyContext::new(normalize(p, peers)?)))),
    }
}

/// v31 `resolve_join_policy`: the collection `requested` names and its policy, expanded against its schema.
/// A collection the key does not name is not allowed, whether it exists or not.
pub fn resolve(
    ctx: &JoinPolicyContext,
    requested: &str,
    peers: &dyn Peers,
) -> ApiResult<(Arc<Collection>, Arc<ResolvedJoinPolicy>)> {
    let Some(c) = peers.collection(requested) else {
        if !ctx.policies.contains_key(requested) {
            return Err(not_allowed(requested));
        }
        return Err(ApiError::bad_request(format!("Referenced collection `{requested}` not found.")));
    };
    let canonical = c.name();
    let Some(pj) = ctx.policies.get(&canonical) else {
        return Err(not_allowed(requested));
    };
    if let Some(r) = ctx.resolved.lock().expect("join policy cache").get(&canonical) {
        return Ok((c, r.clone()));
    }
    let mut policy = ResolvedJoinPolicy::default();
    let mut allowed_patterns: BTreeSet<String> = BTreeSet::new();
    let mut denied_patterns: BTreeSet<String> = BTreeSet::new();
    match pj.get("allowed_fields").and_then(Value::as_array) {
        Some(a) => {
            policy.allow_all_fields = a.iter().any(|f| f.as_str() == Some("*"));
            if !policy.allow_all_fields {
                allowed_patterns
                    .extend(a.iter().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string));
            }
        }
        None => policy.allow_all_fields = true,
    }
    denied_patterns.extend(strings(pj.get("denied_fields")).into_iter().filter(|s| !s.is_empty()));
    {
        let state = c.state();
        let nested = state.schema.enable_nested_fields;
        let allowed: Vec<String> = allowed_patterns.iter().cloned().collect();
        let denied: Vec<String> = denied_patterns.iter().cloned().collect();
        // An unmatched wildcard stays in a projection (it can pick stored-only fields) but grants nothing here.
        for f in crate::prune::expand(&allowed, &state.search_fields, nested, false) {
            if !(f.ends_with('*') && allowed_patterns.contains(&f)) {
                policy.allowed_fields.push(f);
            }
        }
        for f in crate::prune::expand(&denied, &state.search_fields, nested, true) {
            if !(f.ends_with('*') && denied_patterns.contains(&f)) {
                policy.denied_fields.push(f);
            }
        }
    }
    // Every deny pattern as written, for the fields a schema expansion leaves out.
    policy.denied_field_patterns = denied_patterns.into_iter().collect();
    policy.allowed_fields.sort();
    policy.denied_fields.sort();
    let r = Arc::new(policy);
    ctx.resolved.lock().expect("join policy cache").insert(canonical, r.clone());
    Ok((c, r))
}

/// v31 `join_field_pattern_matches` / `matches_policy_field_pattern`: `*`, a `prefix*`, the field itself or
/// a field nested in it.
pub fn pattern_matches(pattern: &str, field_name: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return field_name.starts_with(prefix);
    }
    field_name == pattern
        || (field_name.len() > pattern.len()
            && field_name.starts_with(pattern)
            && field_name.as_bytes()[pattern.len()] == b'.')
}

/// v31 `join_field_allowed`.
pub fn field_allowed(policy: &ResolvedJoinPolicy, field_name: &str) -> bool {
    let allowed = policy.allow_all_fields || policy.allowed_fields.iter().any(|p| pattern_matches(p, field_name));
    allowed
        && !policy.denied_fields.iter().any(|p| pattern_matches(p, field_name))
        && !policy.denied_field_patterns.iter().any(|p| pattern_matches(p, field_name))
}

fn check_field(policy: &ResolvedJoinPolicy, collection_name: &str, field_name: &str) -> ApiResult<()> {
    if field_allowed(policy, field_name) {
        return Ok(());
    }
    Err(ApiError::new(
        403,
        format!("Field `{field_name}` of joined collection `{collection_name}` is not allowed by this API key."),
    ))
}

/// v31 `prune_join_parent_fields`: the fields of a joined document the policy does not allow, taken out.
pub fn prune_parent_fields(object: &mut Map<String, Value>, policy: &ResolvedJoinPolicy, parent_name: &str) {
    let keys: Vec<String> = object.keys().cloned().collect();
    for key in keys {
        let field_name = if parent_name.is_empty() { key.clone() } else { format!("{parent_name}.{key}") };
        let Some(v) = object.get_mut(&key) else { continue };
        let keep = match v {
            Value::Object(o) => {
                prune_parent_fields(o, policy, &field_name);
                !o.is_empty() || field_allowed(policy, &field_name)
            }
            Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_object) => {
                let mut has_allowed_values = false;
                for el in a.iter_mut() {
                    if let Value::Object(o) = el {
                        prune_parent_fields(o, policy, &field_name);
                        has_allowed_values |= !o.is_empty();
                    }
                }
                has_allowed_values || field_allowed(policy, &field_name)
            }
            _ => field_allowed(policy, &field_name),
        };
        if !keep {
            object.remove(&key);
        }
    }
}

/// v31 `prune_policy_excluded_fields` (join.cpp:21): the fields matching a denied pattern taken out of an
/// included document; an object emptied by it goes too.
pub fn prune_policy_excluded_fields(doc: &mut Map<String, Value>, patterns: &[String], parent_name: &str) {
    let keys: Vec<String> = doc.keys().cloned().collect();
    for key in keys {
        let field_name = if parent_name.is_empty() { key.clone() } else { format!("{parent_name}.{key}") };
        if patterns.iter().any(|p| pattern_matches(p, &field_name)) {
            doc.remove(&key);
            continue;
        }
        let Some(v) = doc.get_mut(&key) else { continue };
        match v {
            Value::Object(o) => {
                let was_empty = o.is_empty();
                prune_policy_excluded_fields(o, patterns, &field_name);
                if !was_empty && o.is_empty() {
                    doc.remove(&key);
                }
            }
            Value::Array(a) => {
                for el in a.iter_mut() {
                    if let Value::Object(o) = el {
                        prune_policy_excluded_fields(o, patterns, &field_name);
                    }
                }
            }
            _ => {}
        }
    }
}

/// v31 `validate_join_filter`: every join of `filter_query` (on `coll`) names a collection the key may join,
/// and inside a join every filtered field is allowed. Parsed without checking field names or resolving ids.
pub fn validate_filter(
    filter_query: &str,
    coll: &Collection,
    ctx: &JoinPolicyContext,
    joined: bool,
    peers: &dyn Peers,
) -> ApiResult<()> {
    if filter_query.is_empty() {
        return Ok(());
    }
    let Some(root) = coll.parse_filter(filter_query, peers, false)? else {
        return Ok(());
    };
    validate_filter_tree(&root, coll, ctx, joined, peers)
}

/// `boolean_query` (not in v31) under the policy: the collections its reference fields join (`author:` searches
/// `$authors(name:=…)`, checked as that filter). (`joined` checks, as for a filter inside a join, every field of
/// `coll` it reads: those it names, and every indexed string field when a word names none or names `ingress:`.) A
/// query that does not parse is left to the search, which refuses it. A filter's text expression (`field:(…)`) is
/// a leaf of its field, checked as any other.
fn validate_boolean(
    query: &str,
    coll: &Collection,
    ctx: &JoinPolicyContext,
    joined: bool,
    peers: &dyn Peers,
) -> ApiResult<()> {
    let state = coll.state();
    let schema = &state.search_schema;
    let known = |name: &str| ts_query::filter::boolean_field_known(schema, name);
    let Ok(node) = ts_query::boolean::parse(query, &known) else { return Ok(()) };
    let (named, mut bare) = node.fields();
    let mut read: BTreeSet<String> = BTreeSet::new();
    for name in named {
        if let Some(other) = ts_query::filter::boolean_reference(schema, name) {
            validate_filter(&format!("${other}(name:=`x`)"), coll, ctx, joined, peers)?;
        } else if ts_query::filter::SchemaView::field(schema, name).is_some() {
            read.insert(name.to_string());
        } else {
            bare = true;
        }
    }
    if !joined {
        return Ok(());
    }
    if bare {
        read.extend(
            state.search_fields.iter().filter(|f| f.index && f.is_string() && f.num_dim == 0).map(|f| f.name.clone()),
        );
    }
    let name = coll.name();
    let (_, policy) = resolve(ctx, &name, peers)?;
    read.iter().try_for_each(|f| check_field(&policy, &name, f))
}

/// v31 `validate_join_filter_tree`.
fn validate_filter_tree(
    node: &FilterNode,
    coll: &Collection,
    ctx: &JoinPolicyContext,
    joined: bool,
    peers: &dyn Peers,
) -> ApiResult<()> {
    match &node.kind {
        FilterNodeKind::Operator { left, right, .. } => {
            validate_filter_tree(left, coll, ctx, joined, peers)?;
            validate_filter_tree(right, coll, ctx, joined, peers)
        }
        FilterNodeKind::Filter(f) => {
            if !f.referenced_collection_name.is_empty() {
                let (ref_coll, _) = resolve(ctx, &f.referenced_collection_name, peers)?;
                return validate_filter(&f.field_name, &ref_coll, ctx, true, peers);
            }
            if joined {
                let name = coll.name();
                let (_, policy) = resolve(ctx, &name, peers)?;
                return check_field(&policy, &name, &f.field_name);
            }
            Ok(())
        }
    }
}

/// v31 `sort_field_name`: the field of a sort expression (what precedes its parameters).
fn sort_field_name(expression: &str) -> String {
    expression.split('(').next().unwrap_or("").trim().to_string()
}

fn is_internal_sort_field(name: &str) -> bool {
    matches!(name, "_text_match" | "_seq_id" | "_group_found" | "_vector_distance" | "_rand" | "_union_search_index")
}

/// v31 `vector_query_sort_field_name`: the vector field of `_vector_query(field:(…))`.
fn vector_query_sort_field_name(expression: &str) -> ApiResult<String> {
    let malformed = || ApiError::bad_request("The vector query in sort_by is malformed.");
    let open = expression.find('(').ok_or_else(malformed)?;
    if !expression.ends_with(')') {
        return Err(malformed());
    }
    let inner = &expression[open + 1..expression.len() - 1];
    let colon = inner.find(':').ok_or_else(malformed)?;
    let field = inner[..colon].trim();
    if field.is_empty() {
        return Err(malformed());
    }
    Ok(field.to_string())
}

/// v31 `validate_join_sorts`: every joined collection of the sorts may be joined, and a sort inside a join
/// uses allowed fields.
pub fn validate_sorts(
    sort_fields: &[SortBy],
    coll: &Collection,
    ctx: &JoinPolicyContext,
    joined: bool,
    peers: &dyn Peers,
) -> ApiResult<()> {
    for s in sort_fields {
        if s.name.is_empty() {
            continue;
        }
        for nested in &s.nested_join_collection_names {
            resolve(ctx, nested, peers)?;
        }
        if s.name.starts_with('$') {
            let malformed = || ApiError::bad_request("Reference `sort_by` is malformed.");
            let open = s.name.find('(').ok_or_else(malformed)?;
            let ref_name = &s.name[1..open];
            let (ref_coll, _) = resolve(ctx, ref_name, peers)?;
            let inner = s.name.get(open + 1..s.name.len().saturating_sub(1)).unwrap_or("");
            let inner_fields = ts_query::params::parse_sort_by(inner).ok_or_else(malformed)?;
            validate_sorts(&inner_fields, &ref_coll, ctx, true, peers)?;
            continue;
        }
        if s.name == "_eval" {
            for e in &s.eval_expressions {
                validate_filter(e, coll, ctx, joined, peers)?;
            }
            continue;
        }
        if joined {
            let name = coll.name();
            let (_, policy) = resolve(ctx, &name, peers)?;
            let field_name = sort_field_name(&s.name);
            if field_name == "_vector_query" {
                check_field(&policy, &name, &vector_query_sort_field_name(&s.name)?)?;
                continue;
            }
            if is_internal_sort_field(&field_name) {
                continue;
            }
            check_field(&policy, &name, &field_name)?;
        }
    }
    Ok(())
}

fn split_join_fields(fields: &str) -> Vec<String> {
    fields.split(',').map(str::trim).filter(|f| !f.is_empty()).map(str::to_string).collect()
}

fn append_join_fields(target: &mut String, fields: &[String]) {
    for f in fields.iter().filter(|f| !f.is_empty()) {
        if !target.is_empty() {
            target.push(',');
        }
        target.push_str(f);
    }
}

/// v31 `intersect_join_field_patterns`: a requested `prefix*` against one allowed field or pattern, the
/// narrower of the two (None when they do not meet).
fn intersect_patterns(requested: &str, allowed: &str) -> Option<String> {
    let requested_prefix = &requested[..requested.len() - 1];
    if allowed == "*" {
        return Some(requested.to_string());
    }
    if let Some(allowed_prefix) = allowed.strip_suffix('*') {
        if requested_prefix.starts_with(allowed_prefix) {
            return Some(requested.to_string());
        }
        if allowed_prefix.starts_with(requested_prefix) {
            return Some(allowed.to_string());
        }
        return None;
    }
    if requested_prefix.starts_with(&format!("{allowed}.")) {
        return Some(requested.to_string());
    }
    if allowed.starts_with(requested_prefix) {
        return Some(allowed.to_string());
    }
    None
}

/// v31 `apply_join_projection_policy`: each `$Coll(...)` include of a collection the key may join is narrowed
/// to the allowed fields (an explicit field the policy denies is an error) and excludes the denied ones.
/// Includes of `trusted` collections (the key's own embedded includes) are left as they are.
pub fn apply_projection(
    refs: &mut [RefIncludeExcludeFields],
    ctx: &JoinPolicyContext,
    trusted: Option<&BTreeSet<String>>,
    peers: &dyn Peers,
) -> ApiResult<()> {
    for r in refs.iter_mut() {
        let is_trusted = trusted.is_some_and(|t| {
            t.contains(&r.collection_name)
                || peers.collection(&r.collection_name).is_some_and(|c| t.contains(&c.name()))
        });
        if is_trusted {
            apply_projection(&mut r.nested_join_includes, ctx, trusted, peers)?;
            continue;
        }
        let (ref_coll, policy) = resolve(ctx, &r.collection_name, peers)?;
        let ref_name = ref_coll.name();
        let requested = split_join_fields(&r.include_fields);
        if !policy.allow_all_fields {
            if policy.allowed_fields.is_empty() {
                return Err(ApiError::new(
                    403,
                    format!("No fields of joined collection `{ref_name}` are allowed by this API key."),
                ));
            }
            if requested.is_empty() {
                r.include_fields = policy.allowed_fields.join(",");
            } else {
                let mut effective: Vec<String> = Vec::new();
                for q in &requested {
                    if q == "*" {
                        effective.extend(policy.allowed_fields.iter().cloned());
                    } else if q.ends_with('*') {
                        effective.extend(policy.allowed_fields.iter().filter_map(|a| intersect_patterns(q, a)));
                    } else {
                        check_field(&policy, &ref_name, q)?;
                        effective.push(q.clone());
                    }
                }
                if effective.is_empty() {
                    return Err(ApiError::new(
                        403,
                        format!("No requested fields of joined collection `{ref_name}` are allowed by this API key."),
                    ));
                }
                r.include_fields = effective.join(",");
            }
        } else {
            for q in requested.iter().filter(|q| !q.ends_with('*')) {
                check_field(&policy, &ref_name, q)?;
            }
        }
        append_join_fields(&mut r.exclude_fields, &policy.denied_fields);
        r.policy_exclude_field_patterns.clone_from(&policy.denied_field_patterns);
        if !r.sort_by_str.is_empty() {
            let sorts = ts_query::params::parse_sort_by(&r.sort_by_str)
                .ok_or_else(|| ApiError::bad_request("Reference `include_fields` sort is malformed."))?;
            validate_sorts(&sorts, &ref_coll, ctx, true, peers)?;
        }
        apply_projection(&mut r.nested_join_includes, ctx, trusted, peers)?;
    }
    Ok(())
}

/// v31 `apply_join_facet_policy`: a `$Coll(...)` facet keeps only the inner facets the policy allows (none
/// allowed is an error); inside a join a field facet must be allowed, as must the field it sorts by.
pub fn apply_facet(
    expression: &str,
    ctx: &JoinPolicyContext,
    coll: &Collection,
    joined: bool,
    peers: &dyn Peers,
) -> ApiResult<String> {
    let expr = expression.trim();
    if expr.is_empty() {
        return Ok(String::new());
    }
    if expr.starts_with('$') {
        if joined {
            return Err(ApiError::bad_request("Nested reference facets are not supported."));
        }
        let malformed = || ApiError::bad_request("Reference `facet_by` is malformed.");
        let open = expr.find('(').ok_or_else(malformed)?;
        if !expr.ends_with(')') {
            return Err(malformed());
        }
        let ref_name = &expr[1..open];
        let (ref_coll, _) = resolve(ctx, ref_name, peers)?;
        let inner = &expr[open + 1..expr.len() - 1];
        let mut effective = Vec::new();
        for f in ts_query::params::split_facet(inner) {
            let applied = apply_facet(&f, ctx, &ref_coll, true, peers)?;
            if !applied.is_empty() {
                effective.push(applied);
            }
        }
        if effective.is_empty() {
            return Err(ApiError::new(
                403,
                format!("No facets of joined collection `{}` are allowed by this API key.", ref_coll.name()),
            ));
        }
        return Ok(format!("${ref_name}({})", effective.join(",")));
    }
    if !joined {
        return Ok(expr.to_string());
    }
    let name = coll.name();
    let (_, policy) = resolve(ctx, &name, peers)?;
    let field_name = expr.split('(').next().unwrap_or("").trim().to_string();
    if field_name == "*" || field_name.ends_with('*') {
        let prefix = if field_name == "*" { "" } else { &field_name[..field_name.len() - 1] };
        let state = coll.state();
        let any = state
            .search_fields
            .iter()
            .filter(|f| f.facet)
            .any(|f| f.name.starts_with(prefix) && field_allowed(&policy, &f.name));
        if !any {
            return Err(ApiError::new(
                403,
                format!("No facets of joined collection `{name}` are allowed by this API key."),
            ));
        }
        return Ok(expr.to_string());
    }
    check_field(&policy, &name, &field_name)?;
    // A facet ordered by another field (`name(sort_by:salary:desc)`) needs that field allowed too; a facet the
    // search will reject as malformed is left for the search to report.
    let state = coll.state();
    let mut parsed: Vec<Facet> = Vec::new();
    if crate::facets::parse_facet(&state, expr, &mut parsed, peers).is_ok() {
        for f in parsed.iter().filter(|f| !f.sort_field.is_empty()) {
            check_field(&policy, &name, &f.sort_field)?;
        }
    }
    Ok(expr.to_string())
}

/// v31 `CollectionManager::enforce_join_policy` (`GET` a document, export): the includes narrowed and the
/// filter's joins checked.
pub fn enforce_join_policy(
    embedded: &Map<String, Value>,
    coll: &Collection,
    filter_query: &str,
    refs: &mut [RefIncludeExcludeFields],
    peers: &dyn Peers,
) -> ApiResult<()> {
    let Some(ctx) = context_from_embedded(embedded, peers)? else {
        return Ok(());
    };
    apply_projection(refs, &ctx, None, peers)?;
    validate_filter(filter_query, coll, &ctx, false, peers)
}

/// The join-policy reading of a request's parameters (v31 `init_join_policy_args`).
struct PolicyArgs {
    filter_query: String,
    refs: Vec<RefIncludeExcludeFields>,
    sort_fields: Vec<SortBy>,
    facet_fields: Vec<String>,
}

fn policy_args(params: &Params) -> ApiResult<PolicyArgs> {
    let get = |k: &str| params.get(k).map_or("", String::as_str);
    let filter_query = get("filter_by").to_string();
    let mut inc = ts_query::params::split_include_exclude_fields(get("include_fields"))?;
    let mut exc = ts_query::params::split_include_exclude_fields(get("exclude_fields"))?;
    let refs = ts_query::params::initialize_ref_include_exclude_fields_vec(&filter_query, &mut inc, &mut exc)?;
    let sort_fields = ts_query::params::parse_sort_by(get("sort_by"))
        .ok_or_else(|| ApiError::bad_request("Parameter `sort_by` is malformed."))?;
    Ok(PolicyArgs { filter_query, refs, sort_fields, facet_fields: ts_query::params::split_facet(get("facet_by")) })
}

/// v31 `enforce_join_policy_for_params` + `enforce_search_join_policy`: the caller's (or the preset's)
/// parameters checked against the key's policy before they merge. `ctx` is created on the first call.
pub fn enforce_for_params(
    embedded: &Map<String, Value>,
    coll: &Collection,
    params: &Params,
    ctx: &mut Option<Arc<JoinPolicyContext>>,
    peers: &dyn Peers,
) -> ApiResult<()> {
    if !embedded.contains_key(AUTH_JOIN_POLICY_PARAM) {
        return Ok(());
    }
    let mut args = policy_args(params)?;
    if ctx.is_none() {
        *ctx = context_from_embedded(embedded, peers)?;
    }
    let Some(joins) = ctx.as_ref() else { return Ok(()) };
    // Reference names are checked before the filter parses, so unknown and disallowed collections look alike.
    apply_projection(&mut args.refs, joins, None, peers)?;
    validate_filter(&args.filter_query, coll, joins, false, peers)?;
    if let Some(q) = params.get("boolean_query") {
        validate_boolean(q, coll, joins, false, peers)?;
    }
    validate_sorts(&args.sort_fields, coll, joins, false, peers)?;
    for f in &args.facet_fields {
        apply_facet(f, joins, coll, false, peers)?;
    }
    Ok(())
}

fn collect_join_collections(refs: &[RefIncludeExcludeFields], out: &mut BTreeSet<String>, peers: &dyn Peers) {
    for r in refs {
        out.insert(r.collection_name.clone());
        if let Some(c) = peers.collection(&r.collection_name) {
            out.insert(c.name());
        }
        collect_join_collections(&r.nested_join_includes, out, peers);
    }
}

/// v31 `prepare_execution_join_policy`: the policy attached to the parsed search, the includes narrowed (the
/// key's own embedded includes trusted, unless the caller's `include_fields` names the same collection) and
/// the caller's facets checked (an embedded `facet_by` is the key's and stays).
pub fn prepare_execution(
    embedded: &Map<String, Value>,
    coll: &Collection,
    merged_params: &Params,
    args: &mut SearchArgs,
    ctx: &mut Option<Arc<JoinPolicyContext>>,
    peers: &dyn Peers,
) -> ApiResult<()> {
    if ctx.is_none() {
        *ctx = context_from_embedded(embedded, peers)?;
    }
    let Some(joins) = ctx.clone() else { return Ok(()) };
    args.join_policy = Some(joins.clone());
    args.join_policy_collection = coll.name();
    args.apply_join_policy_to_facet_parent =
        !embedded.contains_key("facet_return_parent") || !embedded.contains_key("facet_by");
    args.apply_join_policy_to_facets = !embedded.contains_key("facet_by");

    let mut trusted_params = Params::new();
    ts_query::params::apply_embedded_params(embedded, &mut trusted_params)?;
    let trusted_args = policy_args(&trusted_params)?;
    let mut trusted = BTreeSet::new();
    collect_join_collections(&trusted_args.refs, &mut trusted, peers);
    if !embedded.contains_key("include_fields") {
        let mut explicit = Params::new();
        if let Some(v) = merged_params.get("include_fields") {
            explicit.insert("include_fields".to_string(), v.clone());
        }
        let explicit_args = policy_args(&explicit)?;
        let mut untrusted = BTreeSet::new();
        collect_join_collections(&explicit_args.refs, &mut untrusted, peers);
        for c in &untrusted {
            trusted.remove(c);
        }
    }
    apply_projection(&mut args.ref_include_exclude_fields_vec, &joins, Some(&trusted), peers)?;
    if !embedded.contains_key("facet_by") {
        for f in &mut args.facet_fields {
            *f = apply_facet(f, &joins, coll, false, peers)?;
        }
    }
    Ok(())
}

/// v31 `collection_search_args_t::filter_reference_facets`: wildcard facets of a joined collection keep only
/// the fields the policy allows; the facets are numbered again.
pub fn filter_reference_facets(a: &SearchArgs, facets: &mut Vec<Facet>, peers: &dyn Peers) -> ApiResult<()> {
    let Some(ctx) = a.join_policy.as_ref() else { return Ok(()) };
    if !a.apply_join_policy_to_facets {
        return Ok(());
    }
    let mut kept = Vec::with_capacity(facets.len());
    for f in facets.drain(..) {
        if f.reference_collection_name.is_empty() || !f.is_wildcard_match {
            kept.push(f);
            continue;
        }
        let (_, policy) = resolve(ctx, &f.reference_collection_name, peers)?;
        if field_allowed(&policy, &f.field_name) {
            kept.push(f);
        }
    }
    for (i, f) in kept.iter_mut().enumerate() {
        f.orig_index = i;
    }
    *facets = kept;
    Ok(())
}

/// v31 `collection_search_args_t::prune_reference_facet_parent`: the parent document of a reference facet
/// value loses the fields the policy does not allow (all of them when the collection may not be joined).
pub fn prune_reference_facet_parent(
    a: &SearchArgs,
    collection_name: &str,
    parent: &mut Map<String, Value>,
    peers: &dyn Peers,
) {
    let Some(ctx) = a.join_policy.as_ref() else { return };
    if !a.apply_join_policy_to_facet_parent {
        return;
    }
    match resolve(ctx, collection_name, peers) {
        Ok((_, policy)) => prune_parent_fields(parent, &policy, ""),
        Err(_) => parent.clear(),
    }
}

/// v31 `collection_search_args_t::validate_post_curation_filter_sort`: the filters and sorts curation rules
/// put in place checked like the caller's. v31 checks the filter tree after curation minus the subtree it
/// started from (already checked, and holding the key's own trusted filter): that is the rules' filters,
/// which are ANDed to it.
pub fn validate_post_curation_filter_sort(
    a: &SearchArgs,
    coll: &Collection,
    curation_filters: &[String],
    sort_fields: &[SortBy],
    peers: &dyn Peers,
) -> ApiResult<()> {
    let Some(ctx) = a.join_policy.as_ref() else { return Ok(()) };
    if a.join_policy_collection.is_empty() {
        return Ok(());
    }
    for f in curation_filters {
        validate_filter(f, coll, ctx, false, peers)?;
    }
    validate_sorts(sort_fields, coll, ctx, false, peers)
}

/// The join-policy state of one search between the parameters' merge and the search (v31 keeps it in
/// `do_search`'s locals): the parameters the preset brought, and the policy context once made.
#[derive(Debug, Default)]
pub struct SearchPolicy {
    pub preset_params: Params,
    pub ctx: Option<Arc<JoinPolicyContext>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_as_v31() {
        assert!(pattern_matches("*", "a.b"));
        assert!(pattern_matches("na*", "name"));
        assert!(pattern_matches("name", "name"));
        assert!(pattern_matches("name", "name.first"));
        assert!(!pattern_matches("name", "names"));
        assert!(!pattern_matches("name.first", "name"));
    }

    #[test]
    fn canonical_policy_defaults_and_sorts() {
        assert_eq!(canonical_policy(&json!({})), json!({"allowed_fields": ["*"], "denied_fields": []}));
        assert_eq!(
            canonical_policy(&json!({"allowed_fields": ["b", "a", "b"], "denied_fields": ["z", "y"]})),
            json!({"allowed_fields": ["a", "b"], "denied_fields": ["y", "z"]})
        );
    }

    #[test]
    fn parent_pruning_keeps_allowed_fields() {
        let policy = ResolvedJoinPolicy {
            allow_all_fields: false,
            allowed_fields: vec!["name".into(), "addr.city".into()],
            ..Default::default()
        };
        let mut doc = json!({"name": "A", "secret": 1, "addr": {"city": "X", "zip": "1"}, "tags": [{"t": 1}]})
            .as_object()
            .cloned()
            .unwrap();
        prune_parent_fields(&mut doc, &policy, "");
        assert_eq!(Value::Object(doc), json!({"name": "A", "addr": {"city": "X"}}));
    }
}
