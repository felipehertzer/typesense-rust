#!/bin/bash
# Regenerates every ported test file with its prelude (the first lines of each test, after `let env = Env::new();`).
# usage: V31_SRC=/path/to/typesense regen.sh [STEM...]   (all when none is given; see gen.sh)
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
QS='let mut query_fields: Vec<String> = vec![]; let mut sort_fields: Vec<SortBy> = vec![];'
QS2='let mut query_fields: Vec<String> = Vec::new(); let mut sort_fields: Vec<SortBy> = Vec::new();'
ALL="collection_test collection_sorting_test collection_specific_test collection_filtering_test collection_grouping_test
collection_faceting_test collection_optimized_faceting_test collection_synonyms_test collection_nested_fields_test
collection_join_test collection_vector_search_test collection_curation_test curation_index_manager_test
collection_curation_sets_test collection_specific_more_test collection_schema_change_test collection_infix_search_test collection_all_fields_test collection_manager_test union_test ratelimit_test api_acl_test analytics_manager_test natural_language_search_model_test natural_language_search_model_manager_test conversation_test core_api_utils_test tsconfig_test geo_filtering_test geo_filtering_old_test stopwords_manager_test synonym_index_manager_test tokenizer_test collection_locale_test personalization_model_test personalization_model_manager_test personalization_auto_embedding_test personalization_search_test string_utils_test collection_operations_test archive_utils_test vector_query_ops_test app_metrics_test store_test index_test housekeeper_test system_metrics_test match_score_test adi_tree_test numeric_range_trie_test raft_server_test topster_test facet_index_test filter_test"
prelude() {
  case "$1" in
    collection_test) echo 'let (collection, mut query_fields, mut sort_fields, words) = setup(&env);' ;;
    collection_grouping_test) echo 'let mut coll_group = setup(&env); let store = ();' ;;
    collection_faceting_test|collection_optimized_faceting_test) echo "$QS2" ;;
    collection_synonyms_test) echo 'let coll_mul_fields = setup(&env); let manager = env.synonym_manager(); let mut sort_fields: Vec<SortBy> = vec![];' ;;
    collection_nested_fields_test) echo 'let mut sort_fields: Vec<SortBy> = vec![]; let mut query_fields: Vec<String> = vec![];' ;;
    collection_vector_search_test) echo "setup(&env); $QS" ;;
    collection_curation_test) echo 'let coll_mul_fields = setup(&env); let ov_manager = env.curation_manager(); let manager = env.synonym_manager(); let store = (); let mut sort_fields: Vec<SortBy> = vec![];' ;;
    curation_index_manager_test) echo 'let mgr = env.curation_manager();' ;;
    collection_curation_sets_test) echo 'let coll = setup(&env); let ovManager = env.curation_manager();' ;;
    collection_specific_more_test) echo "$QS let store = ();" ;;
    collection_manager_test) echo 'let (mut schema, mut collection1) = setup(&env); let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")]; let store = ();' ;;
    analytics_manager_test) echo 'setup(&env); let analyticsManager = AnalyticsManager(&env); let search_analytics = SearchAnalytics(&env); let doc_analytics = DocAnalytics(&env); let analytics_minute_rate_limit = 5u32;' ;;
    natural_language_search_model_test) echo 'let nlsm = setup();' ;;
    natural_language_search_model_manager_test) echo 'setup(&env); let store = TestStore(&env);' ;;
    synonym_index_manager_test) echo 'let mgr = env.synonym_manager(); let store = ();' ;;
    personalization_model_test|personalization_model_manager_test) echo 'let _serial = setup(&env); let store = ();' ;;
    personalization_auto_embedding_test) echo 'let _serial = personalization_test_lock(); env.use_fresh_model_dir(); let store = (); let model_id = "test_model";' ;;
    personalization_search_test) echo 'let (_serial, collection) = setup(&env); let model_id = "test_model"; let store = ();' ;;
    stopwords_manager_test) echo 'let stopwordsManager = env.stopwords_manager(); let store = ();' ;;
    core_api_utils_test) echo "$QS setup_collection(&env); let store = ();" ;;
    conversation_test) echo 'let model = setup(&env);' ;;
    ratelimit_test) echo 'let manager = Manager(env.rate_limit_manager());' ;;
    union_test) echo 'let mut req_params: BTreeMap<String, String> = BTreeMap::new(); let mut embedded_params: Vec<Value> = vec![]; let mut searches = json!(null); let mut json_res = json!(null); let now_ts = 0i64; let store = ();' ;;
    *) echo "$QS" ;;
  esac
}
stems="$*"
[ -z "$stems" ] && stems=$ALL
for stem in $stems; do
  printf '%s: ' "$stem"
  "$HERE/gen.sh" "$stem" "$(prelude "$stem")" 2>&1 | tail -1 | cut -c1-120
done
