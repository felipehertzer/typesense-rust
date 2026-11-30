//! v31 `test/collection_specific_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::collections::BTreeMap;
use ts_v31_tests::*;

/// `CollectionSpecificTest::setupPhraseFilterCollection`: `phrase_filter`, 12 "in stock item<i>" documents.
fn setupPhraseFilterCollection(env: &Env) {
    let op = env.create_collection_json(parse(
        r#"{"name": "phrase_filter", "fields": [{"name": "title", "type": "string"}, {"name": "category", "type": "string", "facet": true}]}"#,
    ));
    assert!(op.ok(), "{}", op.error());
    let collection = op.get();
    for i in 0..12 {
        let doc = json!({"id": i.to_string(), "title": format!("in stock item{i}"), "category": if i % 2 == 0 { "kitchen" } else { "garden" }});
        assert!(collection.add(doc.dump()).ok());
    }
}

/// `CollectionSpecificTest::searchPhraseWithEmptyFilter`: a phrase search whose filter matches nothing.
fn searchPhraseWithEmptyFilter(env: &Env, mut p: BTreeMap<String, String>) -> Value {
    for (k, v) in [("collection", "phrase_filter"), ("query_by", "title"), ("q", "\"in stock\""), ("filter_by", "category:=nothing")] {
        p.entry(k.to_string()).or_insert_with(|| v.to_string());
    }
    let r = env.do_search(&p, &json!({}));
    assert!(r.ok(), "{}", r.error());
    r.get()
}

/// `CollectionSpecificTest::setupInfixFilterCollection`: `infix_filter`, 12 "restocked<i>" documents.
fn setupInfixFilterCollection(env: &Env) {
    let op = env.create_collection_json(parse(
        r#"{"name": "infix_filter", "fields": [{"name": "title", "type": "string", "infix": true}, {"name": "category", "type": "string", "facet": true}]}"#,
    ));
    assert!(op.ok(), "{}", op.error());
    let collection = op.get();
    for i in 0..12 {
        let doc = json!({"id": i.to_string(), "title": format!("restocked{i}"), "category": if i % 2 == 0 { "kitchen" } else { "garden" }});
        assert!(collection.add(doc.dump()).ok());
    }
}

/// `CollectionSpecificTest::searchInfix`: `q=stock` with `infix: always`.
fn searchInfix(env: &Env, mut p: BTreeMap<String, String>) -> Value {
    for (k, v) in [("collection", "infix_filter"), ("query_by", "title"), ("q", "stock"), ("infix", "always")] {
        p.entry(k.to_string()).or_insert_with(|| v.to_string());
    }
    let r = env.do_search(&p, &json!({}));
    assert!(r.ok(), "{}", r.error());
    r.get()
}

/// The phrase tests' search: `params` (with `q`) through `do_search`, the response (an empty object when it fails).
fn phrase_search(env: &Env, params: &BTreeMap<String, String>) -> Value {
    let r = env.do_search(params, &json!({}));
    assert!(r.ok(), "{}", r.error());
    if r.ok() { r.get() } else { json!({}) }
}

/// Each hit's `text_match` by document id.
fn phrase_scores(response: &Value) -> BTreeMap<String, i64> {
    response["hits"].iter().into_iter().map(|hit| (hit["document"]["id"].s(), hit["text_match"].i())).collect()
}
