//! v31 `test/filter_test.cpp`, ported (see `src/lib.rs`): the tests of filter syntax and validation, over the
//! engine's filter parser (`ts_query::filter::parse_filter_query` through `Collection::parse_filter`) and its
//! search. The tests of v31's lazily evaluated `filter_result_iterator_t` itself are n/a (not_applicable.tsv).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_v31_tests::*;

/// v31 `filter::parse_filter_query(query, coll->get_schema(), store, doc_id_prefix, root)`: the status and the
/// tree (`root`, null when the parse fails or the filter is empty).
fn parse_filter_query(env: &Env, coll: &Coll<'_>, query: &str) -> (Op<bool>, Option<ts_query::filter::FilterNode>) {
    match coll.c.parse_filter(query, &*env.mgr, true) {
        Ok(root) => (Op::ok_with(true), root),
        Err(e) => (Op::err(u32::from(e.code), e.message), None),
    }
}

/// A search's `found` and its first hit's `name`.
fn found_and_first_name(r: &Value) -> (u64, String) {
    (r["found"].as_u64().unwrap_or(0), r["hits"][0]["document"]["name"].as_str().unwrap_or_default().to_string())
}
