//! Search execution over a collection's index: filter evaluation, then (next) wildcard and text search,
//! sorting, facets, grouping and the response JSON.

pub mod boolean;
pub mod budget;
pub mod filter_eval;
pub mod group;
pub(crate) mod helpers;
pub mod highlight;
pub mod positions;
pub mod rank;
pub mod refs;
pub mod text;

pub use filter_eval::{
    EvalContext, FilterOut, JoinContext, NoJoins, candidate_independent, estimate, evaluate, evaluate_with_refs,
    evaluate_within, joins_another, numeric_only,
};

/// The tests' random numbers: xorshift64 from `seed`, each call a number below its `n` (repeatable, no crate).
#[cfg(test)]
pub(crate) fn xorshift(mut seed: u64) -> impl FnMut(u64) -> u64 {
    move |n| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    }
}
