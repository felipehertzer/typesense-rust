//! v31 `test/collection_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// `CollectionTest::setupCollection`: `collection` (title string, points int32, sorted by points), a dummy
/// record 0 so the seq ids match the fixture's line numbers, then `test/documents.jsonl`.
fn setup(env: &Env) -> (Coll<'_>, Vec<String>, Vec<SortBy>, Vec<String>) {
    let search_fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    let collection = env.create_collection("collection", 4, &search_fields, "points").get();
    collection.add(r#"{"points":10,"title":"z"}"#);
    for line in fixture_lines("test/documents.jsonl") {
        collection.add(&line);
    }
    let words = fixture_lines("test/resources/common100_english.txt");
    (collection, strs(&["title"]), vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "DESC")], words)
}

/// `CollectionTest::get_text`: `num_words` random words of the fixture list.
fn get_text(words: &[String], num_words: usize) -> String {
    let mut s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
    (0..num_words)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            words[(s % words.len() as u64) as usize].clone()
        })
        .collect::<Vec<_>>()
        .join(" ")
}


/// The import result lines as JSON (`import_res_to_json` of collection_test.cpp).
fn import_res_to_json(lines: &[String]) -> Vec<Value> {
    lines.iter().map(|l| parse(l)).collect()
}

/// `get_prune_doc` of collection_test.cpp.
fn get_prune_doc() -> Value {
    json!({"one": 1, "two": 2, "three": 3, "four": 4})
}
