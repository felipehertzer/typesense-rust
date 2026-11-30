//! `collection_search_args_t` and its `init` (src/collection.cpp:9713-10126), plus the parameter checks that open
//! `Collection::init_index_search_args` before it touches the schema (src/collection.cpp:2746-2786).

use std::collections::{BTreeMap, BTreeSet};

use ts_schema::{ApiError, ApiResult};

use super::cstr;
use super::join::{RefIncludeExcludeFields, initialize_ref_include_exclude_fields_vec};
use super::names::*;
use super::num::{is_uint32_t, stoul};
use super::sort_by::{SortBy, parse_sort_by};
use super::split::{split_facet, split_include_exclude_fields};

/// `Index::DROP_TOKENS_THRESHOLD` (include/index.h:747).
pub const DROP_TOKENS_THRESHOLD_DEFAULT: usize = 1;
/// `Index::TYPO_TOKENS_THRESHOLD` (include/index.h:731).
pub const TYPO_TOKENS_THRESHOLD_DEFAULT: usize = 1;
/// `Index::COMBINATION_MAX_LIMIT` (include/index.h:739).
pub const COMBINATION_MAX_LIMIT: usize = 10000;
/// `Index::NUM_CANDIDATES_DEFAULT_MIN` (include/index.h:742).
pub const NUM_CANDIDATES_DEFAULT_MIN: usize = 4;
/// `Index::NUM_CANDIDATES_DEFAULT_MAX` (include/index.h:743).
pub const NUM_CANDIDATES_DEFAULT_MAX: usize = 10;
/// `Index::DEFAULT_TOPSTER_SIZE` (include/index.h:749).
pub const DEFAULT_TOPSTER_SIZE: usize = 250;
/// `DEFAULT_FILTER_BY_CANDIDATES` (include/filter.h:23).
pub const DEFAULT_FILTER_BY_CANDIDATES: usize = 4;
/// `diversity_t::DEFAULT_LAMDA_VALUE` (include/diversity.h:15).
pub const DEFAULT_DIVERSITY_LAMBDA: f32 = 0.5;
/// `Config::max_group_limit` default (include/tsconfig.h:159).
pub const DEFAULT_MAX_GROUP_LIMIT: usize = 99;
/// `Config::max_per_page` default (include/tsconfig.h:155).
pub const DEFAULT_MAX_PER_PAGE: usize = 250;

/// v31 `enable_t` (include/index.h:89), parsed with `magic_enum::enum_cast` (exact, case-sensitive names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enable {
    Always,
    Fallback,
    Off,
}

impl Enable {
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "always" => Some(Self::Always),
            "fallback" => Some(Self::Fallback),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// v31 `text_match_type_t` (include/index.h:108).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMatchType {
    MaxScore,
    SumScore,
    MaxWeight,
}

impl TextMatchType {
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "max_score" => Some(Self::MaxScore),
            "sum_score" => Some(Self::SumScore),
            "max_weight" => Some(Self::MaxWeight),
            _ => None,
        }
    }
}

/// v31 `token_ordering` (include/art.h:143).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenOrdering {
    NotSet,
    Frequency,
    MaxScore,
}

/// v31 `drop_tokens_mode_t` (include/index.h:114).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTokensMode {
    LeftToRight,
    RightToLeft,
    BothSides,
}

impl DropTokensMode {
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "left_to_right" => Some(Self::LeftToRight),
            "right_to_left" => Some(Self::RightToLeft),
            "both_sides" => Some(Self::BothSides),
            _ => None,
        }
    }
}

/// v31 `drop_tokens_param_t` (include/index.h:120).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropTokensParam {
    pub mode: DropTokensMode,
    pub token_limit: usize,
}

/// What `init` takes besides the params: `coll_num_documents` is a separate argument of
/// [`parse_search_params`]; these are the rest (`stopwords_set`, `start_ts`) and the one config value it reads.
#[derive(Debug, Clone, Default)]
pub struct InitContext {
    /// Already checked to exist by the caller (`get_stopword_set`, src/collection_manager.cpp:3258).
    pub stopwords_set: String,
    pub start_ts: u64,
    /// `Config::enable_lazy_filter` (`TYPESENSE_ENABLE_LAZY_FILTER`, default false), the default of
    /// `enable_lazy_filter`.
    pub enable_lazy_filter: bool,
}

/// v31 `collection_search_args_t` (include/collection.h:89): every value `init` parses, with v31's names,
/// and the join policy `do_search` attaches. `result_group_kvs` is filled later and is not here.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchArgs {
    pub raw_query: String,
    pub original_nl_query: String,
    pub search_fields: Vec<String>,
    pub filter_query: String,
    /// `boolean_query` (not in v31).
    pub boolean_query: String,
    pub facet_fields: Vec<String>,
    pub sort_fields: Vec<SortBy>,
    pub num_typos: Vec<u32>,
    pub per_page: usize,
    pub page: usize,
    pub token_order: TokenOrdering,
    pub prefixes: Vec<bool>,
    /// Not in v31: per `query_by` field (or one for all), `q` is searched in the field as written: words keep their
    /// case, exact spelling (no typos), prefixes as written. Empty: off.
    pub case_sensitive: Vec<bool>,
    pub drop_tokens_threshold: usize,
    /// v31 keeps these in hash sets; the `$Coll(...)` entries are moved to `ref_include_exclude_fields_vec`.
    pub include_fields: BTreeSet<String>,
    pub exclude_fields: BTreeSet<String>,
    pub max_facet_values: usize,
    /// The caller writes the response with `ts_json` and reads nothing of it (the server's search routes, through
    /// `WRITTEN_ONLY`): parts of it may then be JSON text (`ts_json::raw`), a facet of many values' counts and the
    /// hits' documents. A request that sends the parameter itself gets the same bytes.
    pub written_only: bool,
    pub simple_facet_query: String,
    pub snippet_threshold: usize,
    pub highlight_affix_num_tokens: usize,
    pub highlight_full_fields: String,
    pub typo_tokens_threshold: usize,
    pub pinned_hits_str: String,
    pub hidden_hits_str: String,
    pub group_by_fields: Vec<String>,
    pub group_limit: usize,
    pub highlight_start_tag: String,
    pub highlight_end_tag: String,
    pub query_by_weights: Vec<u32>,
    pub limit_hits: usize,
    pub prioritize_exact_match: bool,
    pub pre_segmented_query: bool,
    pub enable_curations: bool,
    pub highlight_fields: String,
    pub exhaustive_search: bool,
    pub search_cutoff_ms: usize,
    /// When the search began (`search_time_start_us`): the request's arrival, or the union's start; now when
    /// unset.
    pub search_begin: Option<std::time::Instant>,
    pub min_len_1typo: usize,
    pub min_len_2typo: usize,
    pub split_join_tokens: Enable,
    pub max_candidates: usize,
    pub infixes: Vec<Enable>,
    pub max_extra_prefix: usize,
    pub max_extra_suffix: usize,
    pub facet_query_num_typos: usize,
    pub filter_curated_hits_option: bool,
    pub prioritize_token_position: bool,
    pub vector_query: String,
    pub enable_highlight_v1: bool,
    pub start_ts: u64,
    pub match_type: TextMatchType,
    pub facet_sample_percent: usize,
    pub facet_sample_threshold: usize,
    pub facet_sample_slope: usize,
    pub facet_min_occurrence_ratio: f32,
    pub offset: usize,
    pub facet_strategy: String,
    pub remote_embedding_timeout_ms: usize,
    pub remote_embedding_num_tries: usize,
    pub stopwords_set: String,
    pub facet_return_parent: Vec<String>,
    pub ref_include_exclude_fields_vec: Vec<RefIncludeExcludeFields>,
    /// v31 `join_policy`: the API key's join policy, when it has one (`prepare_execution_join_policy`).
    pub join_policy: Option<std::sync::Arc<crate::params::JoinPolicyContext>>,
    /// v31 `join_policy_collection`: the collection the policy is checked from.
    pub join_policy_collection: String,
    /// v31 `apply_join_policy_to_facet_parent` / `apply_join_policy_to_facets`.
    pub apply_join_policy_to_facet_parent: bool,
    pub apply_join_policy_to_facets: bool,
    pub drop_tokens_mode_str: String,
    pub prioritize_num_matching_fields: bool,
    pub group_missing_values: bool,
    pub conversation: bool,
    pub conversation_model_id: String,
    pub conversation_id: String,
    pub curation_tags: String,
    pub voice_query: String,
    pub enable_typos_for_numerical_tokens: bool,
    pub enable_synonyms: bool,
    pub demote_synonym_match: bool,
    pub synonym_prefix: bool,
    pub synonym_num_typos: usize,
    pub synonym_sets: Vec<String>,
    pub enable_lazy_filter: bool,
    /// The search's place in a union (v31 `is_union_search` / `union_search_index`); None outside a union.
    pub union_search_index: Option<u32>,
    pub enable_typos_for_alpha_numerical_tokens: bool,
    pub max_filter_by_candidates: usize,
    pub rerank_hybrid_matches: bool,
    pub enable_analytics: bool,
    pub validate_field_names: bool,
    pub analytics_tag: String,
    pub personalization_user_id: String,
    pub personalization_model_id: String,
    pub personalization_type: String,
    pub personalization_user_field: String,
    pub personalization_item_field: String,
    pub personalization_event_name: String,
    pub personalization_n_events: usize,
    /// Spelled as in v31.
    pub diversity_lamda: f32,
    pub group_max_candidates: usize,
    pub diversity_limit: usize,
}

impl SearchArgs {
    /// The locals `init` starts from (src/collection.cpp:9726-9837).
    pub fn defaults(raw_query: String, ctx: &InitContext) -> Self {
        Self {
            raw_query,
            original_nl_query: String::new(),
            search_fields: Vec::new(),
            filter_query: String::new(),
            boolean_query: String::new(),
            facet_fields: Vec::new(),
            sort_fields: Vec::new(),
            num_typos: vec![2],
            per_page: 10,
            page: 0,
            token_order: TokenOrdering::NotSet,
            prefixes: vec![true],
            case_sensitive: Vec::new(),
            drop_tokens_threshold: DROP_TOKENS_THRESHOLD_DEFAULT,
            include_fields: BTreeSet::new(),
            exclude_fields: BTreeSet::new(),
            max_facet_values: 10,
            written_only: false,
            simple_facet_query: String::new(),
            snippet_threshold: 30,
            highlight_affix_num_tokens: 4,
            highlight_full_fields: String::new(),
            typo_tokens_threshold: TYPO_TOKENS_THRESHOLD_DEFAULT,
            pinned_hits_str: String::new(),
            hidden_hits_str: String::new(),
            group_by_fields: Vec::new(),
            group_limit: 3,
            highlight_start_tag: "<mark>".to_string(),
            highlight_end_tag: "</mark>".to_string(),
            query_by_weights: Vec::new(),
            limit_hits: 1_000_000,
            prioritize_exact_match: true,
            pre_segmented_query: false,
            enable_curations: true,
            highlight_fields: String::new(),
            exhaustive_search: false,
            search_cutoff_ms: 30 * 1000,
            search_begin: None,
            join_policy: None,
            join_policy_collection: String::new(),
            apply_join_policy_to_facet_parent: true,
            apply_join_policy_to_facets: true,
            min_len_1typo: 4,
            min_len_2typo: 7,
            split_join_tokens: Enable::Fallback,
            max_candidates: 0,
            infixes: Vec::new(),
            max_extra_prefix: i16::MAX as usize,
            max_extra_suffix: i16::MAX as usize,
            facet_query_num_typos: 2,
            filter_curated_hits_option: false,
            prioritize_token_position: false,
            vector_query: String::new(),
            enable_highlight_v1: true,
            start_ts: ctx.start_ts,
            match_type: TextMatchType::MaxScore,
            facet_sample_percent: 100,
            facet_sample_threshold: 0,
            facet_sample_slope: 0,
            facet_min_occurrence_ratio: 0.5,
            offset: 0,
            facet_strategy: "automatic".to_string(),
            remote_embedding_timeout_ms: 5000,
            remote_embedding_num_tries: 2,
            stopwords_set: ctx.stopwords_set.clone(),
            facet_return_parent: Vec::new(),
            ref_include_exclude_fields_vec: Vec::new(),
            drop_tokens_mode_str: "right_to_left".to_string(),
            prioritize_num_matching_fields: true,
            group_missing_values: true,
            conversation: false,
            conversation_model_id: String::new(),
            conversation_id: String::new(),
            curation_tags: String::new(),
            voice_query: String::new(),
            enable_typos_for_numerical_tokens: true,
            enable_synonyms: true,
            demote_synonym_match: false,
            synonym_prefix: false,
            synonym_num_typos: 0,
            synonym_sets: Vec::new(),
            enable_lazy_filter: ctx.enable_lazy_filter,
            union_search_index: None,
            enable_typos_for_alpha_numerical_tokens: true,
            max_filter_by_candidates: DEFAULT_FILTER_BY_CANDIDATES,
            rerank_hybrid_matches: false,
            enable_analytics: true,
            validate_field_names: true,
            analytics_tag: String::new(),
            personalization_user_id: String::new(),
            personalization_model_id: String::new(),
            personalization_type: String::new(),
            personalization_user_field: String::new(),
            personalization_item_field: String::new(),
            personalization_event_name: String::new(),
            personalization_n_events: 0,
            diversity_lamda: DEFAULT_DIVERSITY_LAMBDA,
            group_max_candidates: DEFAULT_TOPSTER_SIZE,
            diversity_limit: DEFAULT_TOPSTER_SIZE,
        }
    }

    /// `unsigned_int_values` (src/collection.cpp:9839). `limit` is an alias of `per_page`.
    fn unsigned_int_slot(&mut self, key: &str) -> Option<&mut usize> {
        Some(match key {
            MIN_LEN_1TYPO => &mut self.min_len_1typo,
            MIN_LEN_2TYPO => &mut self.min_len_2typo,
            DROP_TOKENS_THRESHOLD => &mut self.drop_tokens_threshold,
            TYPO_TOKENS_THRESHOLD => &mut self.typo_tokens_threshold,
            MAX_FACET_VALUES => &mut self.max_facet_values,
            LIMIT_HITS => &mut self.limit_hits,
            SNIPPET_THRESHOLD => &mut self.snippet_threshold,
            HIGHLIGHT_AFFIX_NUM_TOKENS => &mut self.highlight_affix_num_tokens,
            PAGE => &mut self.page,
            OFFSET => &mut self.offset,
            PER_PAGE | LIMIT => &mut self.per_page,
            GROUP_LIMIT => &mut self.group_limit,
            GROUP_MAX_CANDIDATES => &mut self.group_max_candidates,
            SEARCH_CUTOFF_MS => &mut self.search_cutoff_ms,
            MAX_EXTRA_PREFIX => &mut self.max_extra_prefix,
            MAX_EXTRA_SUFFIX => &mut self.max_extra_suffix,
            MAX_CANDIDATES => &mut self.max_candidates,
            FACET_QUERY_NUM_TYPOS => &mut self.facet_query_num_typos,
            FACET_SAMPLE_PERCENT => &mut self.facet_sample_percent,
            FACET_SAMPLE_THRESHOLD => &mut self.facet_sample_threshold,
            FACET_SAMPLE_SLOPE => &mut self.facet_sample_slope,
            REMOTE_EMBEDDING_TIMEOUT_MS => &mut self.remote_embedding_timeout_ms,
            REMOTE_EMBEDDING_NUM_TRIES => &mut self.remote_embedding_num_tries,
            SYNONYM_NUM_TYPOS => &mut self.synonym_num_typos,
            MAX_FILTER_BY_CANDIDATES => &mut self.max_filter_by_candidates,
            PERSONALIZATION_N_EVENTS => &mut self.personalization_n_events,
            DIVERSITY_LIMIT => &mut self.diversity_limit,
            _ => return None,
        })
    }

    /// `str_values` (src/collection.cpp:9870).
    fn str_slot(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            FILTER => &mut self.filter_query,
            BOOLEAN_QUERY => &mut self.boolean_query,
            VECTOR_QUERY => &mut self.vector_query,
            FACET_QUERY => &mut self.simple_facet_query,
            HIGHLIGHT_FIELDS => &mut self.highlight_fields,
            HIGHLIGHT_FULL_FIELDS => &mut self.highlight_full_fields,
            HIGHLIGHT_START_TAG => &mut self.highlight_start_tag,
            HIGHLIGHT_END_TAG => &mut self.highlight_end_tag,
            PINNED_HITS => &mut self.pinned_hits_str,
            HIDDEN_HITS => &mut self.hidden_hits_str,
            CONVERSATION_ID => &mut self.conversation_id,
            DROP_TOKENS_MODE => &mut self.drop_tokens_mode_str,
            OVERRIDE_TAGS => &mut self.curation_tags,
            CONVERSATION_MODEL_ID => &mut self.conversation_model_id,
            VOICE_QUERY => &mut self.voice_query,
            FACET_STRATEGY => &mut self.facet_strategy,
            TAGS => &mut self.analytics_tag,
            PERSONALIZATION_USER_ID => &mut self.personalization_user_id,
            PERSONALIZATION_MODEL_ID => &mut self.personalization_model_id,
            PERSONALIZATION_TYPE => &mut self.personalization_type,
            PERSONALIZATION_USER_FIELD => &mut self.personalization_user_field,
            PERSONALIZATION_ITEM_FIELD => &mut self.personalization_item_field,
            PERSONALIZATION_EVENT_NAME => &mut self.personalization_event_name,
            _ => return None,
        })
    }

    /// `bool_values` (src/collection.cpp:9895): exactly `"true"` is true, anything else false.
    fn bool_slot(&mut self, key: &str) -> Option<&mut bool> {
        Some(match key {
            PRIORITIZE_EXACT_MATCH => &mut self.prioritize_exact_match,
            PRIORITIZE_TOKEN_POSITION => &mut self.prioritize_token_position,
            PRE_SEGMENTED_QUERY => &mut self.pre_segmented_query,
            EXHAUSTIVE_SEARCH => &mut self.exhaustive_search,
            ENABLE_CURATIONS => &mut self.enable_curations,
            ENABLE_HIGHLIGHT_V1 => &mut self.enable_highlight_v1,
            CONVERSATION => &mut self.conversation,
            PRIORITIZE_NUM_MATCHING_FIELDS => &mut self.prioritize_num_matching_fields,
            GROUP_MISSING_VALUES => &mut self.group_missing_values,
            ENABLE_TYPOS_FOR_NUMERICAL_TOKENS => &mut self.enable_typos_for_numerical_tokens,
            ENABLE_SYNONYMS => &mut self.enable_synonyms,
            DEMOTE_SYNONYM_MATCH => &mut self.demote_synonym_match,
            SYNONYM_PREFIX => &mut self.synonym_prefix,
            ENABLE_LAZY_FILTER => &mut self.enable_lazy_filter,
            ENABLE_TYPOS_FOR_ALPHA_NUMERICAL_TOKENS => &mut self.enable_typos_for_alpha_numerical_tokens,
            FILTER_CURATED_HITS => &mut self.filter_curated_hits_option,
            ENABLE_ANALYTICS => &mut self.enable_analytics,
            RERANK_HYBRID_MATCHES => &mut self.rerank_hybrid_matches,
            VALIDATE_FIELD_NAMES => &mut self.validate_field_names,
            _ => return None,
        })
    }

    /// `float_values` (src/collection.cpp:9932).
    fn float_slot(&mut self, key: &str) -> Option<&mut f32> {
        Some(match key {
            DIVERSITY_LAMBDA => &mut self.diversity_lamda,
            FACET_MIN_OCCURRENCE_RATIO => &mut self.facet_min_occurrence_ratio,
            _ => return None,
        })
    }
}

/// `add_unsigned_int_param` (src/collection.cpp:9685). v31 then calls `std::stoul`, which throws (and the request
/// never gets an answer) for a value `is_uint32_t` lets through without digits, such as `"\0"` from `%00`; here
/// that is the same 400.
pub fn unsigned_int_param(key: &str, val: &str) -> ApiResult<usize> {
    let err = || ApiError::bad_request(format!("Parameter `{key}` must be an unsigned integer."));
    if !is_uint32_t(val) {
        return Err(err());
    }
    stoul(val).map(|v| v as usize).ok_or_else(err)
}

/// `add_unsigned_int_list_param` (src/collection.cpp:9703). Its error is ignored by `init`
/// (src/collection.cpp:10006): parsing stops at the first bad value and keeps the ones before it.
fn unsigned_int_list_param(val: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for s in cstr::split(val, ",") {
        match is_uint32_t(&s).then(|| stoul(&s)).flatten() {
            Some(v) => out.push(v as u32),
            None => break,
        }
    }
    out
}

/// `add_float_param` (src/collection.cpp:9694).
fn float_param(key: &str, val: &str) -> ApiResult<f32> {
    if !cstr::is_float(val) {
        return Err(ApiError::bad_request(format!("Parameter `{key}` must be a float.")));
    }
    Ok(cstr::stof(val))
}

/// The parameter the server's search routes add (and take out again) to set `SearchArgs::written_only`.
pub const WRITTEN_ONLY: &str = "\u{0}written_only";

/// v31 `collection_search_args_t::init` (src/collection.cpp:9713): the same values, defaults and errors.
///
/// - Params are read in key order (`std::map`), so the first bad key alphabetically is the one reported, and
///   `per_page` wins over its alias `limit`.
/// - v31 also writes to the map (`operator[]` adds empty `facet_query`/`sort_by`/`q`, `rank_tokens_by` is
///   uppercased in place); nothing reads those writes, so the map is taken by reference here.
pub fn parse_search_params(
    params: &BTreeMap<String, String>,
    num_documents: u32,
    ctx: &InitContext,
) -> ApiResult<SearchArgs> {
    if !params.contains_key(QUERY) && !params.contains_key(VOICE_QUERY) {
        return Err(ApiError::bad_request(format!("Parameter `{QUERY}` is required.")));
    }

    let mut a = SearchArgs::defaults(params.get(QUERY).cloned().unwrap_or_default(), ctx);
    let mut include_fields_vec = Vec::new();
    let mut exclude_fields_vec = Vec::new();

    for (key, val) in params {
        match key.as_str() {
            WRITTEN_ONLY => a.written_only = val == "true",
            PREFIX => {
                a.prefixes = if val == "true" || val == "false" {
                    vec![val == "true"]
                } else {
                    cstr::split(val, ",").iter().map(|p| p == "true").collect()
                };
            }
            CASE_SENSITIVE => a.case_sensitive = cstr::split(val, ",").iter().map(|p| p == "true").collect(),
            SPLIT_JOIN_TOKENS => match val.as_str() {
                "false" => a.split_join_tokens = Enable::Off,
                "true" => a.split_join_tokens = Enable::Fallback,
                other => {
                    if let Some(e) = Enable::from_name(other) {
                        a.split_join_tokens = e;
                    }
                }
            },
            TEXT_MATCH_TYPE => {
                if let Some(t) = TextMatchType::from_name(val) {
                    a.match_type = t;
                }
            }
            k => {
                if let Some(slot) = a.unsigned_int_slot(k) {
                    *slot = unsigned_int_param(k, val)?;
                } else if let Some(slot) = a.str_slot(k) {
                    slot.clone_from(val);
                } else if let Some(slot) = a.bool_slot(k) {
                    *slot = val == "true";
                } else if k == FACET_BY {
                    a.facet_fields.extend(split_facet(val));
                } else if k == INCLUDE_FIELDS {
                    include_fields_vec.extend(split_include_exclude_fields(val)?);
                } else if k == EXCLUDE_FIELDS {
                    exclude_fields_vec.extend(split_include_exclude_fields(val)?);
                } else if k == QUERY_BY {
                    a.search_fields.extend(cstr::split(val, ","));
                } else if k == GROUP_BY {
                    a.group_by_fields.extend(cstr::split(val, ","));
                } else if k == FACET_RETURN_PARENT {
                    a.facet_return_parent.extend(cstr::split(val, ","));
                } else if k == SYNONYM_SETS {
                    a.synonym_sets.extend(cstr::split(val, ","));
                } else if k == QUERY_BY_WEIGHTS {
                    a.query_by_weights = unsigned_int_list_param(val);
                } else if k == NUM_TYPOS {
                    a.num_typos = unsigned_int_list_param(val);
                } else if let Some(slot) = a.float_slot(k) {
                    *slot = float_param(k, val)?;
                }
            }
        }
    }

    // A facet query alone means no hits, unless `per_page` itself was given; `limit` does not count
    // (src/collection.cpp:10025).
    if params.get(FACET_QUERY).is_some_and(|q| !q.is_empty()) && !params.contains_key(PER_PAGE) {
        a.per_page = 0;
    }

    a.ref_include_exclude_fields_vec =
        initialize_ref_include_exclude_fields_vec(&a.filter_query, &mut include_fields_vec, &mut exclude_fields_vec)?;
    a.include_fields = include_fields_vec.into_iter().collect();
    a.exclude_fields = exclude_fields_vec.into_iter().collect();

    a.sort_fields = parse_sort_by(params.get(SORT_BY).map_or("", String::as_str))
        .ok_or_else(|| ApiError::bad_request(format!("Parameter `{SORT_BY}` is malformed.")))?;
    if a.sort_fields.len() > 3 {
        return Err(ApiError::bad_request("Only upto 3 sort fields are allowed."));
    }

    // Unknown names are dropped, so `infix=foo` gives an empty list (src/collection.cpp:10050).
    a.infixes = match params.get(INFIX) {
        Some(v) => cstr::split(v, ",").iter().filter_map(|s| Enable::from_name(s)).collect(),
        None => vec![Enable::Off],
    };

    if let Some(v) = params.get(RANK_TOKENS_BY) {
        match v.to_ascii_uppercase().as_str() {
            "DEFAULT_SORTING_FIELD" => a.token_order = TokenOrdering::MaxScore,
            "FREQUENCY" => a.token_order = TokenOrdering::Frequency,
            _ => {}
        }
    }

    if a.max_candidates == 0 {
        a.max_candidates = if a.exhaustive_search {
            COMBINATION_MAX_LIMIT
        } else if num_documents < 500_000 {
            NUM_CANDIDATES_DEFAULT_MAX
        } else {
            NUM_CANDIDATES_DEFAULT_MIN
        };
    }

    if a.group_by_fields.is_empty() {
        a.group_limit = 0;
    }

    // NaN fails both comparisons and stays (src/collection.cpp:10080).
    if a.diversity_lamda < 0.0 || a.diversity_lamda > 1.0 {
        a.diversity_lamda = DEFAULT_DIVERSITY_LAMBDA;
    }

    if a.facet_min_occurrence_ratio < 0.0 || a.facet_min_occurrence_ratio > 1.0 {
        return Err(ApiError::bad_request(format!(
            "Parameter `{FACET_MIN_OCCURRENCE_RATIO}` must be between 0.0 and 1.0."
        )));
    }

    if let Some(q) = params.get("_original_nl_query") {
        a.original_nl_query.clone_from(q);
    }
    Ok(a)
}

/// The checks `Collection::init_index_search_args` runs first, before any schema lookup
/// (src/collection.cpp:2746-2786). `max_group_limit` is `Config::max_group_limit`
/// ([`DEFAULT_MAX_GROUP_LIMIT`]).
pub fn validate_search_args(a: &SearchArgs, max_group_limit: usize) -> ApiResult<()> {
    let n = a.search_fields.len();
    if a.raw_query != "*" && n == 0 {
        return Err(ApiError::bad_request("No search fields specified for the query."));
    }
    if n != 0 && !a.query_by_weights.is_empty() && n != a.query_by_weights.len() {
        return Err(ApiError::bad_request(
            "Number of weights in `query_by_weights` does not match number of `query_by` fields.",
        ));
    }
    if !a.group_by_fields.is_empty() && (a.group_limit == 0 || a.group_limit > max_group_limit) {
        return Err(ApiError::bad_request(format!("Value of `group_limit` must be between 1 and {max_group_limit}.")));
    }
    if n != 0 && n != a.num_typos.len() && a.num_typos.len() != 1 {
        return Err(ApiError::bad_request(
            "Number of values in `num_typos` does not match number of `query_by` fields.",
        ));
    }
    if n != 0 && n != a.prefixes.len() && a.prefixes.len() != 1 {
        return Err(ApiError::bad_request(
            "Number of prefix values in `prefix` does not match number of `query_by` fields.",
        ));
    }
    if n != 0 && n != a.infixes.len() && a.infixes.len() != 1 {
        return Err(ApiError::bad_request(
            "Number of infix values in `infix` does not match number of `query_by` fields.",
        ));
    }
    // `case_sensitive` (not in v31): one value for every field, or one per field, as `prefix`.
    if n != 0 && !a.case_sensitive.is_empty() && n != a.case_sensitive.len() && a.case_sensitive.len() != 1 {
        return Err(ApiError::bad_request(
            "Number of values in `case_sensitive` does not match number of `query_by` fields.",
        ));
    }
    if a.facet_sample_percent > 100 {
        return Err(ApiError::bad_request("Value of `facet_sample_percent` must be less than 100."));
    }
    if a.facet_sample_slope > 100 {
        return Err(ApiError::bad_request("Value of `facet_sample_slope` must be less than 100."));
    }
    if a.facet_sample_slope > 0 && a.facet_sample_threshold == 0 {
        return Err(ApiError::bad_request(
            "Value of `facet_sample_threshold` must be greater than 0 with `facet_sample_slope`.",
        ));
    }
    // Read through a `const uint32_t&` (src/collection.cpp:2714); `init` already capped it at u32.
    if a.synonym_num_typos as u32 > 2 {
        return Err(ApiError::bad_request("Value of `synonym_num_typos` must not be greater than 2."));
    }
    Ok(())
}

/// `Collection::parse_drop_tokens_mode` (src/collection.cpp:7254), run later in the search. A known name alone
/// keeps the limit at 1000; `mode:N` sets it, and an unknown mode there falls back to `left_to_right`, not the
/// `right_to_left` default.
pub fn parse_drop_tokens_mode(s: &str) -> ApiResult<DropTokensParam> {
    let err = || ApiError::bad_request("Invalid format for drop tokens mode.");
    if let Some(mode) = DropTokensMode::from_name(s) {
        return Ok(DropTokensParam { mode, token_limit: 1000 });
    }
    let parts = cstr::split(s, ":");
    if parts.len() != 2 || !is_uint32_t(&parts[1]) {
        return Err(err());
    }
    let mode = DropTokensMode::from_name(&parts[0]).unwrap_or(DropTokensMode::LeftToRight);
    // `std::stoul` throws on a digit-less value `is_uint32_t` accepted ("\0"); the same 400 here.
    let token_limit = stoul(&parts[1]).ok_or_else(err)? as usize;
    Ok(DropTokensParam { mode, token_limit })
}
