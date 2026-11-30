//! v31 `test/vector_query_ops_test.cpp`, ported (see `src/lib.rs`): v31's `VectorQueryOps` is
//! `ts_query::params::parse_vector_query`.

#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

use ts_v31_tests::*;
#[test]
fn ParseVectorQueryString() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut vector_query = vector_query_t::default();
    let mut parsed = VectorQueryOps::parse_vector_query_str(
        "vec:([0.34, 0.66, 0.12, 0.68], k: 10)",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(parsed.ok(), "{}", parsed.error());
    assert_eq!("vec", vector_query.field_name);
    assert_eq!(10, vector_query.k);
    let mut fvs: Vec<f64> = vec![0.34, 0.66, 0.12, 0.68];
    assert_eq!(fvs.size(), vector_query.values.size());
    for i in 0..fvs.size() {
        assert_eq!(fvs[i] as f32, vector_query.values[i]);
    }

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str(
        "vec:([0.34, 0.66, 0.12, 0.68], k: 10)",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(parsed.ok(), "{}", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str("vec:([])", &mut vector_query, false, (), false);
    assert!(!parsed.ok());
    assert_eq!("When a vector query value is empty, an `id` parameter must be present.", parsed.error());

    // cannot pass both vector and id
    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str(
        "vec:([0.34, 0.66, 0.12, 0.68], id: 10)",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(!parsed.ok());
    assert_eq!("Malformed vector query string: cannot pass both vector query and `id` parameter.", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str("vec:([], k: 10)", &mut vector_query, false, (), false);
    assert!(parsed.ok(), "{}", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str("vec:([], k: 10)", &mut vector_query, true, (), false);
    assert!(parsed.ok(), "{}", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str(
        "vec:[0.34, 0.66, 0.12, 0.68], k: 10)",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(!parsed.ok());
    assert_eq!("Malformed vector query string.", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str(
        "vec:([0.34, 0.66, 0.12, 0.68], k: 10",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(parsed.ok(), "{}", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str(
        "vec:(0.34, 0.66, 0.12, 0.68, k: 10)",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(!parsed.ok());
    assert_eq!("Malformed vector query string.", parsed.error());

    vector_query._reset();
    parsed =
        VectorQueryOps::parse_vector_query_str("vec:([0.34, 0.66, 0.12, 0.68], )", &mut vector_query, false, (), false);
    assert!(!parsed.ok());
    assert_eq!("Malformed vector query string.", parsed.error());

    vector_query._reset();
    parsed =
        VectorQueryOps::parse_vector_query_str("vec([0.34, 0.66, 0.12, 0.68])", &mut vector_query, false, (), false);
    assert!(!parsed.ok());
    assert_eq!("Malformed vector query string: `:` is missing after the vector field name.", parsed.error());

    vector_query._reset();
    parsed = VectorQueryOps::parse_vector_query_str(
        "vec([0.34, 0.66, 0.12, 0.68], k: 10)",
        &mut vector_query,
        false,
        (),
        false,
    );
    assert!(!parsed.ok());
    assert_eq!("Malformed vector query string: `:` is missing after the vector field name.", parsed.error());
}
