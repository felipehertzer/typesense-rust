//! The params parser against v31's answers to the same requests, recorded from a 31.0.rc25 server holding a
//! 20-document `docs` collection (`GET .../documents/search` and `POST /multi_search`).
//!
//! Each line of `fixtures/params-v31.jsonl` is one request with v31's status, its message on errors, and
//! `stage`, which says where in v31 the message comes from:
//! - `parse`: `collection_search_args_t::init` and what it calls; ours must give the same error;
//! - `args`: the schema-free checks opening `init_index_search_args`; ours via `validate_search_args`;
//! - `drop`: `parse_drop_tokens_mode`;
//! - `search`: later, schema-dependent checks; ours must accept;
//! - `ok`: 200; ours must accept and give the `per_page`, `q`, `page`/`offset`, number of facets and grouping
//!   v31's response shows;
//! - `request`: a multi_search request-level 400 (body, limit, merge);
//! - `hang`: v31 never answered (an exception swallowed by its thread pool, or an endless loop).

use serde_json::{Map, Value};
use ts_query::params::*;

const NUM_DOCUMENTS: u32 = 20;

fn params_of(v: &Value) -> Params {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect()
}

/// `get_search` reads `req->params["q"]` before searching (src/core_api.cpp:687), which adds an empty `q`; so a
/// GET search never fails with "Parameter `q` is required.".
fn as_get_search(mut params: Params) -> Params {
    params.entry("q".to_string()).or_default();
    params
}

fn describe(r: &Result<SearchArgs, ts_schema::ApiError>) -> String {
    match r {
        Ok(_) => "accepted".to_string(),
        Err(e) => format!("{} {}", e.code, e.message),
    }
}

/// One search's params against what v31 answered for them.
fn check(params: &Params, stage: &str, message: Option<&str>, echo: Option<&Value>) -> Result<(), String> {
    let parsed = parse_search_params(params, NUM_DOCUMENTS, &InitContext::default());
    let want = |e: &ts_schema::ApiError| e.code == 400 && Some(e.message.as_str()) == message;
    if stage == "parse" {
        return match &parsed {
            Err(e) if want(e) => Ok(()),
            other => Err(format!("parse: want {message:?}, got {}", describe(other))),
        };
    }
    let a = parsed.map_err(|e| format!("{stage}: rejected with {} {}", e.code, e.message))?;
    let validated = validate_search_args(&a, DEFAULT_MAX_GROUP_LIMIT);
    if stage == "args" {
        return match validated {
            Err(e) if want(&e) => Ok(()),
            Err(e) => Err(format!("args: want {message:?}, got {}", e.message)),
            Ok(()) => Err(format!("args: want {message:?}, validate accepted")),
        };
    }
    validated.map_err(|e| format!("{stage}: validate rejected with {}", e.message))?;
    let drop = parse_drop_tokens_mode(&a.drop_tokens_mode_str);
    match stage {
        "drop" => match drop {
            Err(e) if want(&e) => Ok(()),
            other => Err(format!("drop: want {message:?}, got {other:?}")),
        },
        "search" => check_quoted_names(&a, message.unwrap_or("")),
        "ok" => {
            drop.map_err(|e| format!("ok: drop tokens mode rejected with {}", e.message))?;
            let echo = echo.unwrap();
            // `add_nl_query_data_to_results` echoes `_original_nl_query` as `q` whenever the param is there
            // (src/natural_language_search_model_manager.cpp:686).
            let q = params.get("_original_nl_query").unwrap_or(&a.raw_query);
            let mut got = serde_json::json!({
                "per_page": a.per_page,
                "q": q,
                "facet_counts": a.facet_fields.len(),
                "grouped": !a.group_by_fields.is_empty(),
            });
            if a.page == 0 && a.offset != 0 {
                got["offset"] = a.offset.into();
            } else {
                got["page"] = a.page.max(1).into();
            }
            let mut expected = echo.clone();
            expected.as_object_mut().unwrap().remove("found");
            // A reference facet `$Coll(a, b)` comes back as one entry per field.
            if a.facet_fields.iter().any(|f| f.starts_with('$')) {
                expected["facet_counts"] = got["facet_counts"].clone();
            }
            if got == expected { Ok(()) } else { Err(format!("ok: v31 {expected}, ours {got}")) }
        }
        _ => Err(format!("unknown stage {stage}")),
    }
}

/// A later v31 error that names a facet or sort field must name one we split out, which checks the split itself.
fn check_quoted_names(a: &SearchArgs, message: &str) -> Result<(), String> {
    let quoted = |prefix: &str, suffix: &str| message.strip_prefix(prefix)?.strip_suffix(suffix).map(str::to_string);
    if let Some(name) = quoted("Could not find a facet field named `", "` in the schema.")
        && !a.facet_fields.contains(&name)
    {
        return Err(format!("v31 names facet {name:?}, ours split {:?}", a.facet_fields));
    }
    if let Some(name) = quoted("Could not find a field named `", "` in the schema for sorting.")
        && !a.sort_fields.iter().any(|s| s.name == name)
    {
        return Err(format!("v31 names sort field {name:?}, ours {:?}", a.sort_fields));
    }
    Ok(())
}

/// Requests where our answer differs from v31's on purpose, with why. The test fails if one of these starts
/// agreeing (update the list) or another starts disagreeing.
const KNOWN_DIVERGENCES: &[(&str, &str)] = &[(
    "per_page -0",
    "nlohmann reads the JSON literal `-0` as the integer 0 (\"0\"); serde_json makes it the float -0.0, which \
     prints as \"-0.000000\" like v31 does for `-0.0`. A `Value` cannot tell them apart: the request body parser \
     has to keep that distinction.",
)];

/// What we answer where v31 never does: the error its code meant to give, or (multi_search limit) the value.
fn check_hang(case: &str, params: &Params) -> Result<(), String> {
    let parsed = parse_search_params(params, NUM_DOCUMENTS, &InitContext::default());
    let expect_error = |msg: &str| match &parsed {
        Err(e) if e.code == 400 && e.message == msg => Ok(()),
        other => Err(format!("hang: want {msg:?}, got {}", describe(other))),
    };
    match case {
        "hang per_page=NUL" => expect_error("Parameter `per_page` must be an unsigned integer."),
        "hang include limit abc" => expect_error("Error parsing `$people(name, limit: abc)`: limit: abc"),
        "hang eval score overflow" => expect_error("Parameter `sort_by` is malformed."),
        "hang exclude nested alias" => expect_error(
            "Invalid reference `$people(name, $x(y)) as z` in include_fields/exclude_fields, expected \
             `$CollectionName(fieldA, ...)`.",
        ),
        "hang include nested sort_by parens" => expect_error(
            "Invalid reference `$people($x(y), sort_by: _eval(y:1):desc, limit: 2)` in include_fields/exclude_fields, \
             expected `$CollectionName(fieldA, ...)`.",
        ),
        "hang num_typos=NUL" => {
            // The list stops at the bad value, leaving none for one `query_by` field.
            let a = parsed.map_err(|e| e.message)?;
            match validate_search_args(&a, DEFAULT_MAX_GROUP_LIMIT) {
                Err(e) if e.message.starts_with("Number of values in `num_typos`") => Ok(()),
                other => Err(format!("hang: num_typos {other:?}")),
            }
        }
        _ => Err(format!("no expectation for {case}")),
    }
}

/// A multi_search row: request-level checks, then each search merged and parsed.
fn check_multi(row: &Value, direct_found: &Map<String, Value>) -> Result<(), String> {
    let url = params_of(&row["url"]);
    let stage = row["stage"].as_str().unwrap();
    let message = row["message"].as_str();
    let request_error = |e: ts_schema::ApiError| {
        if stage == "request" && Some(e.message.as_str()) == message && e.code == 400 {
            Ok(())
        } else {
            Err(format!("request: v31 {stage} {message:?}, ours {}", e.message))
        }
    };

    let body: Value = match serde_json::from_str(row["body"].as_str().unwrap()) {
        Ok(v) => v,
        Err(_) => return request_error(ts_schema::ApiError::bad_request("Bad JSON.")),
    };
    let embedded = row.get("embedded").and_then(Value::as_object).cloned().unwrap_or_default();
    let searches = match check_multi_search_request(&url, &embedded, &body) {
        Ok(s) => s,
        Err(e) => return request_error(e),
    };
    if stage == "hang" {
        // `limit_multi_searches` above i32::MAX: `std::stoi` throws in v31; we take the value.
        return if row["case"] == "hang limit 3000000000" { Ok(()) } else { Err("unexpected hang".into()) };
    }
    let is_conversation = url.get("conversation").is_some_and(|c| c == "true");
    let mut merged = Vec::new();
    for search in searches {
        match merge_multi_search_params(&url, search, is_conversation) {
            Ok(p) => merged.push(p),
            Err(e) => return request_error(e),
        }
    }
    if stage != "ok" {
        return Err(format!("v31 {stage} {message:?}, ours accepted the request"));
    }
    let results = row["results"].as_array().unwrap();
    if results.len() != merged.len() {
        return Err(format!("{} results for {} searches", results.len(), merged.len()));
    }
    for (i, (mut params, result)) in merged.into_iter().zip(results).enumerate() {
        let (stage, message) = (result["stage"].as_str().unwrap(), result["message"].as_str());
        match apply_embedded_params(&embedded, &mut params) {
            Err(e) if stage == "parse" && Some(e.message.as_str()) == message => continue,
            Err(e) => return Err(format!("search {i}: scoped params rejected: {}", e.message)),
            Ok(()) => {}
        }
        check(&params, stage, message, result.get("echo")).map_err(|e| format!("search {i}: {e}"))?;
        check_filter_found(&params, result.get("echo"), direct_found).map_err(|e| format!("search {i}: {e}"))?;
    }
    Ok(())
}

/// A merged `filter_by` that was also run on its own must select the same documents.
fn check_filter_found(params: &Params, echo: Option<&Value>, direct_found: &Map<String, Value>) -> Result<(), String> {
    let (Some(filter), Some(echo)) = (params.get("filter_by"), echo) else {
        return Ok(());
    };
    match direct_found.get(filter) {
        Some(found) if *found != echo["found"] => {
            Err(format!("merged filter {filter:?} found {} but alone {found}", echo["found"]))
        }
        _ => Ok(()),
    }
}

#[test]
fn params_agree_with_v31() {
    let rows: Vec<Value> = include_str!("fixtures/params-v31.jsonl")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let direct_found: Map<String, Value> = rows
        .iter()
        .filter_map(|r| {
            let case = r["case"].as_str()?.strip_prefix("direct filter ")?;
            Some((case.to_string(), r["echo"]["found"].clone()))
        })
        .collect();

    let mut mismatches = Vec::new();
    let mut diverging = Vec::new();
    let mut checked = 0;
    for row in &rows {
        let case = row["case"].as_str().unwrap();
        let stage = row["stage"].as_str().unwrap();
        let outcome = if row["kind"] == "multi" {
            check_multi(row, &direct_found)
        } else {
            let mut params = as_get_search(params_of(&row["params"]));
            let embedded = row.get("embedded").and_then(Value::as_object).cloned().unwrap_or_default();
            let preset = row.get("preset").cloned();
            let before_init = apply_embedded_params(&embedded, &mut params).and_then(|()| match preset {
                Some(p) => apply_preset(&mut params, |_| (!p.is_null()).then_some(p)),
                None => Ok(()),
            });
            match before_init {
                Err(e) if stage == "parse" && row["message"] == e.message.as_str() => Ok(()),
                Err(e) => Err(format!("scoped params or preset rejected: {}", e.message)),
                _ if stage == "hang" => check_hang(case, &params),
                _ => check(&params, stage, row["message"].as_str(), row.get("echo"))
                    .and_then(|()| check_filter_found(&params, row.get("echo"), &direct_found)),
            }
        };
        checked += 1;
        if let Err(e) = outcome {
            if KNOWN_DIVERGENCES.iter().any(|(c, _)| *c == case) {
                diverging.push(case.to_string());
            } else {
                mismatches.push(format!("{case}: {e}"));
            }
        }
    }

    assert!(checked >= 150, "fixture has {checked} rows");
    let known: Vec<String> = KNOWN_DIVERGENCES.iter().map(|(c, _)| c.to_string()).collect();
    assert_eq!(diverging, known, "known divergences changed");
    assert!(mismatches.is_empty(), "{} of {checked} disagree:\n{}", mismatches.len(), mismatches.join("\n"));
}
