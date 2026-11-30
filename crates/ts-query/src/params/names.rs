//! Search parameter names, `collection_search_args_t::*` (include/collection.h:90-204).

pub const NUM_TYPOS: &str = "num_typos";
pub const MIN_LEN_1TYPO: &str = "min_len_1typo";
pub const MIN_LEN_2TYPO: &str = "min_len_2typo";

pub const PREFIX: &str = "prefix";
pub const DROP_TOKENS_THRESHOLD: &str = "drop_tokens_threshold";
pub const TYPO_TOKENS_THRESHOLD: &str = "typo_tokens_threshold";
pub const FILTER: &str = "filter_by";
/// Not in v31: a boolean keyword query (`ts_query::boolean`), its matches ANDed with `filter_by`.
pub const BOOLEAN_QUERY: &str = "boolean_query";
/// Not in v31: per `query_by` field (or one for all), search `q` in the field as written (`case_sensitive` fields).
pub const CASE_SENSITIVE: &str = "case_sensitive";
pub const QUERY: &str = "q";
pub const QUERY_BY: &str = "query_by";
pub const QUERY_BY_WEIGHTS: &str = "query_by_weights";
pub const SORT_BY: &str = "sort_by";
pub const TAGS: &str = "analytics_tag";

pub const FACET_BY: &str = "facet_by";
pub const FACET_QUERY: &str = "facet_query";
pub const FACET_QUERY_NUM_TYPOS: &str = "facet_query_num_typos";
pub const MAX_FACET_VALUES: &str = "max_facet_values";
pub const FACET_STRATEGY: &str = "facet_strategy";
pub const FACET_RETURN_PARENT: &str = "facet_return_parent";

pub const VECTOR_QUERY: &str = "vector_query";
pub const REMOTE_EMBEDDING_TIMEOUT_MS: &str = "remote_embedding_timeout_ms";
pub const REMOTE_EMBEDDING_NUM_TRIES: &str = "remote_embedding_num_tries";

pub const GROUP_BY: &str = "group_by";
pub const GROUP_LIMIT: &str = "group_limit";
pub const GROUP_MISSING_VALUES: &str = "group_missing_values";
pub const GROUP_MAX_CANDIDATES: &str = "group_max_candidates";

pub const LIMIT_HITS: &str = "limit_hits";
pub const PER_PAGE: &str = "per_page";
pub const PAGE: &str = "page";
pub const OFFSET: &str = "offset";
pub const LIMIT: &str = "limit";
pub const RANK_TOKENS_BY: &str = "rank_tokens_by";
pub const INCLUDE_FIELDS: &str = "include_fields";
pub const EXCLUDE_FIELDS: &str = "exclude_fields";

pub const PINNED_HITS: &str = "pinned_hits";
pub const HIDDEN_HITS: &str = "hidden_hits";
pub const ENABLE_CURATIONS: &str = "enable_curations";
pub const FILTER_CURATED_HITS: &str = "filter_curated_hits";
pub const ENABLE_SYNONYMS: &str = "enable_synonyms";
pub const DEMOTE_SYNONYM_MATCH: &str = "demote_synonym_match";

pub const MAX_CANDIDATES: &str = "max_candidates";

pub const INFIX: &str = "infix";
pub const MAX_EXTRA_PREFIX: &str = "max_extra_prefix";
pub const MAX_EXTRA_SUFFIX: &str = "max_extra_suffix";

pub const SNIPPET_THRESHOLD: &str = "snippet_threshold";
pub const HIGHLIGHT_AFFIX_NUM_TOKENS: &str = "highlight_affix_num_tokens";
pub const HIGHLIGHT_FULL_FIELDS: &str = "highlight_full_fields";
pub const HIGHLIGHT_FIELDS: &str = "highlight_fields";
pub const HIGHLIGHT_START_TAG: &str = "highlight_start_tag";
pub const HIGHLIGHT_END_TAG: &str = "highlight_end_tag";

pub const PRIORITIZE_EXACT_MATCH: &str = "prioritize_exact_match";
pub const PRIORITIZE_TOKEN_POSITION: &str = "prioritize_token_position";
pub const PRE_SEGMENTED_QUERY: &str = "pre_segmented_query";

pub const SEARCH_CUTOFF_MS: &str = "search_cutoff_ms";
pub const EXHAUSTIVE_SEARCH: &str = "exhaustive_search";
pub const SPLIT_JOIN_TOKENS: &str = "split_join_tokens";
pub const TEXT_MATCH_TYPE: &str = "text_match_type";
pub const ENABLE_HIGHLIGHT_V1: &str = "enable_highlight_v1";

pub const FACET_SAMPLE_PERCENT: &str = "facet_sample_percent";
pub const FACET_SAMPLE_THRESHOLD: &str = "facet_sample_threshold";
pub const FACET_SAMPLE_SLOPE: &str = "facet_sample_slope";
pub const FACET_MIN_OCCURRENCE_RATIO: &str = "facet_min_occurrence_ratio";

pub const CONVERSATION: &str = "conversation";
pub const CONVERSATION_ID: &str = "conversation_id";
pub const CONVERSATION_MODEL_ID: &str = "conversation_model_id";

pub const DROP_TOKENS_MODE: &str = "drop_tokens_mode";
pub const PRIORITIZE_NUM_MATCHING_FIELDS: &str = "prioritize_num_matching_fields";
pub const OVERRIDE_TAGS: &str = "curation_tags";

pub const VOICE_QUERY: &str = "voice_query";

pub const ENABLE_TYPOS_FOR_NUMERICAL_TOKENS: &str = "enable_typos_for_numerical_tokens";
pub const ENABLE_TYPOS_FOR_ALPHA_NUMERICAL_TOKENS: &str = "enable_typos_for_alpha_numerical_tokens";
pub const ENABLE_LAZY_FILTER: &str = "enable_lazy_filter";
pub const MAX_FILTER_BY_CANDIDATES: &str = "max_filter_by_candidates";

pub const SYNONYM_PREFIX: &str = "synonym_prefix";
pub const SYNONYM_NUM_TYPOS: &str = "synonym_num_typos";
pub const SYNONYM_SETS: &str = "synonym_sets";

pub const ENABLE_ANALYTICS: &str = "enable_analytics";
pub const RERANK_HYBRID_MATCHES: &str = "rerank_hybrid_matches";
pub const VALIDATE_FIELD_NAMES: &str = "validate_field_names";

pub const PERSONALIZATION_USER_ID: &str = "personalization_user_id";
pub const PERSONALIZATION_MODEL_ID: &str = "personalization_model_id";
pub const PERSONALIZATION_TYPE: &str = "personalization_type";
pub const PERSONALIZATION_USER_FIELD: &str = "personalization_user_field";
pub const PERSONALIZATION_ITEM_FIELD: &str = "personalization_item_field";
pub const PERSONALIZATION_EVENT_NAME: &str = "personalization_event_name";
pub const PERSONALIZATION_N_EVENTS: &str = "personalization_n_events";

pub const DIVERSITY_LAMBDA: &str = "diversity_lambda";
pub const DIVERSITY_LIMIT: &str = "diversity_limit";
