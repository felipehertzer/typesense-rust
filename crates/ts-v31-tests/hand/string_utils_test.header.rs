//! v31 `test/string_utils_test.cpp`, ported (see `src/lib.rs`): v31's `StringUtils` helpers are the Rust
//! functions that do their work (the query string parser, filter tokenizer, facet and include/exclude
//! splitters, the curation helpers, the API key HMAC, the query truncation).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, dead_code, clippy::all)]

use std::collections::BTreeMap;
use ts_v31_tests::*;

fn tokenize_test_helper(filter_query: &str, token_list: &[&str]) {
    let tokens = ts_query::filter::tokenize_filter_query(filter_query).expect("tokenized");
    assert_eq!(token_list.len(), tokens.len(), "{filter_query}: {tokens:?}");
    for (i, t) in tokens.iter().enumerate() {
        assert_eq!(token_list[i], t, "{filter_query}");
    }
}

fn split_include_exclude_test_helper(include_exclude_fields: &str, expected: &[&str]) {
    let output = ts_query::params::split_include_exclude_fields(include_exclude_fields).expect("split");
    assert_eq!(expected.len(), output.len(), "{include_exclude_fields}: {output:?}");
    for (i, o) in output.iter().enumerate() {
        assert_eq!(expected[i], o);
    }
}

fn parse_qs(qs: &str) -> BTreeMap<String, String> {
    let mut qmap = BTreeMap::new();
    ts_server::http::parse_query_string(qs, &mut qmap);
    qmap
}
