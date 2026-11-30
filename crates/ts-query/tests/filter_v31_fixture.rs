//! The parser against v31's answers to the same `filter_by` strings, recorded from a 31.0.rc25 server holding
//! a `docs` collection (`GET .../documents/search?q=*&per_page=0&filter_by=...`).
//!
//! Each line of `fixtures/filters-v31.jsonl`: `filter`, v31's HTTP `status`, its `message` on errors, and
//! `stage`: `parse` when the answer comes from v31's parser (accept, or this exact message), `eval` when v31's
//! parser accepts and the error comes from evaluation (non-indexed fields, joins, empty string tokens, infix).

use serde_json::Value;
use ts_query::filter::{ParseOptions, SearchSchema, parse_filter_query};
use ts_schema::Field;

const COLLECTIONS: &[&str] = &["docs", "people", "sites", "topics", "series"];

/// `docs` as v31 holds it: the fields from the API plus the hidden reference helpers
/// (`site.id_sequence_id`, src/field.cpp:511).
fn docs() -> SearchSchema {
    let schema: Value = serde_json::from_str(include_str!("fixtures/docs.schema.json")).unwrap();
    let mut fields = Vec::new();
    for f in schema["fields"].as_array().unwrap() {
        let name = f["name"].as_str().unwrap();
        let type_ = f["type"].as_str().unwrap();
        let flag = |k: &str| f.get(k).and_then(Value::as_bool).unwrap_or(false);
        let mut field = Field::new(name, type_, flag("facet"));
        field.optional = flag("optional");
        field.index = f.get("index").and_then(Value::as_bool).unwrap_or(true);
        field.range_index = flag("range_index");
        field.track_missing_values = flag("track_missing_values");
        field.num_dim = f.get("num_dim").and_then(Value::as_u64).unwrap_or(0) as usize;
        field.reference = f.get("reference").and_then(Value::as_str).unwrap_or("").to_string();
        field.nested = name.contains('.');
        if !field.reference.is_empty() {
            let helper_type = if field.is_array() { "int64[]" } else { "int64" };
            let mut helper = Field::new(&format!("{name}_sequence_id"), helper_type, false);
            helper.optional = field.optional;
            helper.nested = field.nested;
            fields.push(helper);
        }
        fields.push(field);
    }
    SearchSchema::new(fields)
}

/// Filters this parser answers differently from v31 on purpose, with its answer (a 400 and its message).
const DEVIATIONS: &[(&str, &str)] = &[
    ("title:=`unterminated", "Could not parse the filter query: unbalanced backticks."),
    ("$people(name:=`a)b`)", "Could not parse the filter query: unbalanced backticks."),
];

#[test]
fn parser_agrees_with_v31() {
    let schema = docs();
    let collections = |name: &str| COLLECTIONS.contains(&name);
    let options = ParseOptions::default();
    let mut checked = 0;
    let mut mismatches = Vec::new();

    for line in include_str!("fixtures/filters-v31.jsonl").lines().filter(|l| !l.trim().is_empty()) {
        let row: Value = serde_json::from_str(line).unwrap();
        let filter = row["filter"].as_str().unwrap();
        let status = row["status"].as_u64().unwrap();
        let stage = row["stage"].as_str().unwrap();
        let ours = parse_filter_query(filter, &schema, &collections, &options);
        checked += 1;
        // Intentional deviations: a backtick left open is refused (v31 swallowed the rest of the filter into one
        // value: typesense#3107).
        if let Some((_, message)) = DEVIATIONS.iter().find(|(f, _)| *f == filter) {
            assert_eq!(
                ours.as_ref().map_err(|e| (e.code, e.message.as_str())).err(),
                Some((400, *message)),
                "{filter:?}"
            );
            continue;
        }

        let agrees = match (status, stage, &ours) {
            (200, _, Ok(_)) | (_, "eval", Ok(_)) => true,
            (400, "parse", Err(e)) => e.code == 400 && Some(e.message.as_str()) == row["message"].as_str(),
            _ => false,
        };
        if !agrees {
            let ours = match &ours {
                Ok(_) => "accepted".to_string(),
                Err(e) => format!("{} {}", e.code, e.message),
            };
            mismatches.push(format!("{filter:?}\n  v31:  {status} {stage} {}\n  ours: {ours}", row["message"]));
        }
    }

    assert!(checked >= 150, "fixture has {checked} rows");
    assert!(mismatches.is_empty(), "{} of {checked} disagree:\n{}", mismatches.len(), mismatches.join("\n"));
}
