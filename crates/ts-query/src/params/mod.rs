//! Search parameters: the port of v31's `collection_search_args_t::init` (src/collection.cpp:9713) and the parsing
//! it calls, giving the same values, defaults and error messages for the same params.
//!
//! - [`parse_search_params`]: the params map into [`SearchArgs`]; [`validate_search_args`] adds the checks that
//!   open `init_index_search_args` before any schema lookup.
//! - [`parse_sort_by`], [`split_facet`], [`split_include_exclude_fields`],
//!   [`initialize_ref_include_exclude_fields_vec`], [`parse_drop_tokens_mode`]: the pieces, usable alone.
//! - [`merge_multi_search_params`], [`check_multi_search_request`], [`apply_embedded_params`], [`apply_preset`]:
//!   how the map is built before `init`.
//!
//! Not here: anything that needs the schema or other collections (`validate_and_standardize_sort_fields`, facet
//! and `query_by` field checks, the vector query's schema checks), presets storage, stopword lookup, union search.

mod args;
mod cxx;
mod join;
pub mod join_policy;
mod merge;
mod names;
mod num;
mod sort_by;
mod split;
mod vector_query;

use crate::filter::cstr;

pub use args::{
    COMBINATION_MAX_LIMIT, DEFAULT_DIVERSITY_LAMBDA, DEFAULT_FILTER_BY_CANDIDATES, DEFAULT_MAX_GROUP_LIMIT,
    DEFAULT_MAX_PER_PAGE, DEFAULT_TOPSTER_SIZE, DROP_TOKENS_THRESHOLD_DEFAULT, DropTokensMode, DropTokensParam, Enable,
    InitContext, NUM_CANDIDATES_DEFAULT_MAX, NUM_CANDIDATES_DEFAULT_MIN, SearchArgs, TYPO_TOKENS_THRESHOLD_DEFAULT,
    TextMatchType, TokenOrdering, WRITTEN_ONLY, parse_drop_tokens_mode, parse_search_params, unsigned_int_param,
    validate_search_args,
};
pub use join::{
    IncludeStrategy, RefIncludeExcludeFields, initialize_ref_include_exclude_fields_vec, reference_collection_levels,
};
pub use join_policy::{JoinPolicyContext, ResolvedJoinPolicy};
pub use merge::{
    AUTH_JOIN_POLICY_PARAM, AUTH_RESOLVED_COLLECTION_PARAM, DEFAULT_LIMIT_MULTI_SEARCHES, LIMIT_MULTI_SEARCHES, Params,
    add_item_to_params, apply_embedded_params, apply_preset, apply_preset_into, check_multi_search_request,
    enforce_scoped_filter_for_curated_hits, merge_multi_search_params, param_value_string, remove_global_params,
    remove_internal_fields,
};
pub use names::*;
pub use sort_by::{EvalMode, SortBy, parse_sort_by};
pub use split::{split_facet, split_include_exclude_fields, split_reference_include_exclude_fields};
pub use vector_query::{VectorQuery, parse_vector_query, parse_vector_query_with};
