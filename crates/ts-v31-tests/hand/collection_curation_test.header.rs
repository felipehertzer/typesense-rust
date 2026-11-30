//! v31 `test/collection_curation_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// `CollectionCurationTest::setupCollection`: the synonym set and the curation set `index`, then
/// `coll_mul_fields` (title, starring, cast, points) linked to the curation set, with
/// `test/multi_field_documents.jsonl`.
fn setup(env: &Env) -> Coll<'_> {
    env.synonym_manager().add_synonym_index("index", env.synonym_index("index"));
    env.curation_manager().add_curation_index("index", env.curation_index("index"));
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];
    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();
    coll_mul_fields.set_curation_sets(strs(&["index"]));
    for line in fixture_lines("test/multi_field_documents.jsonl") {
        coll_mul_fields.add(&line);
    }
    coll_mul_fields
}

/// v31 `diversity_t`.
#[derive(Debug, Default)]
struct DiversityShim {
    similarity_equation: Vec<ts_engine::curation::SimilarityMetric>,
}

/// `diversity_t::parse(json, diversity)`.
fn diversity_parse(json: &Value, d: &mut DiversityShim) -> Op<bool> {
    match ts_engine::curation::diversity_from_rule(json) {
        Ok(m) => {
            d.similarity_equation = m;
            Op::ok_with(true)
        }
        Err(e) => Op::err(u32::from(e.code), e.message),
    }
}

/// `diversity_t::similarity_methods`.
#[allow(non_upper_case_globals)]
mod similarity_methods {
    use ts_engine::curation::SimilarityMethod;
    pub const equality: SimilarityMethod = SimilarityMethod::Equality;
    pub const jaccard: SimilarityMethod = SimilarityMethod::Jaccard;
    pub const vector_distance: SimilarityMethod = SimilarityMethod::VectorDistance;
}
