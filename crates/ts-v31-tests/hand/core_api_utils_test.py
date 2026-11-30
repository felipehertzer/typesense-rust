"""Hand edits of the core_api_utils_test draft: (test, old, new), or (test, None, port) for a whole test."""

HANDLERS = ("post_multi_search|get_search|post_proxy|get_fetch_document|get_collections|patch_update_collection|"
            "del_remove_documents|del_remove_document|post_conversation_model|get_conversation_models|"
            "get_conversation_model|del_conversation_model|put_curation_set_item|get_synonym_set_items|"
            "get_curation_set_items|get_collection_summary|get_export_documents")

# `http_req` / `http_res` are the test's own structs; a handler takes the env.
CPP_RULES = [
    (r"CollectionManager\s*&\s*collectionManager\w*\s*=\s*CollectionManager::get_instance\(\);", ""),
    (r"auto (\w+) = (collectionManager\.get_collection\()", r"Collection* \1;\n    \1 = \2"),
    # `deletion_state_t` / `filter_result_t` (the harness's `DeletionShim` / `FilterResult`).
    (r"deletion_state_t (\w+);", r"auto \1 = DeletionShim::default();"),
    (r"export_state_t (\w+);", r"auto \1 = ExportShim::default();"),
    (r"(?m)^\s*\w+\.res_body = &\w+;\n", ""),
    (r"(?m)^\s*delete dynamic_cast<export_state_t\*>\(\w+->data\);\n", ""),
    (r"(?m)^\s*\w+->data = nullptr;\n", ""),
    (r"(\w+)\.collection = (\w+)\.get\(\);", r"\1.set_collection(&\2);"),
    (r"(\w+)\.res_body->c_str\(\)", r"\1.res_body"),
    (r"(\w+)\.collection = (\w+);", r"\1.set_collection(&\2);"),
    (r"filter_result_t (\w+);", r"auto \1 = FilterResult::default();"),
    (r"(\w+) = filter_result_t\((?:0, nullptr)?\);", r"\1 = FilterResult::default();"),
    (r"static_cast<uint32_t>\(((?:[^()]|\([^()]*\))*)\)", r"(\1)"),
    (r"(\w+)\.index_ids\.emplace_back\((\w+)\.count, \2\.docs\);", r"\1.index_ids.push(\2.docs.clone());"),
    (r"(?m)^\s*\w+\.docs = nullptr;\n", ""),
    (r"for\s*\(auto& kv: \w+\.index_ids\)\s*\{\s*delete \[\] kv\.second;\s*\}", ""),
    # A scoped key: `base64(hmac(parent, params) + parent[:4] + params)`, at once or through its payload.
    (r"StringUtils::base64_encode\(\s*StringUtils::hmac\((\w+(?:\.|->)value),\s*(\w+)\)\s*\+\s*\1\.substr\(0,\s*api_key_t::PREFIX_LEN\)\s*\+\s*\2\s*\)",
     r"ts_auth::generate_scoped_search_key(&\1, &\2)"),
    (r"StringUtils::hmac\((\w+(?:\.|->)value),\s*(\w+)\)\s*\+\s*\1\.substr\(0,\s*api_key_t::PREFIX_LEN\)\s*\+\s*\2\b",
     r"scoped_key_payload(&\1, &\2)"),
    (r"std::vector<collection_key_t> (\w+);", r"auto \1 = Vec::<ts_auth::CollectionKey>::new();"),
    # `handle_authentication(…, &api_key_prefix)`: the prefix out-parameter.
    (r"handle_authentication\(([^;]*?),\s*&(\w+)\)", r"handle_authentication_with_prefix(\1, &mut \2)"),
    (r"api_key_t (\w+)\(", r"auto \1 = api_key_t("),
    (r"api_key_t::FAR_FUTURE_TIMESTAMP", "ts_auth::FAR_FUTURE_TIMESTAMP"),
    (r"api_key_t::PREFIX_LEN", "ts_auth::PREFIX_LEN"),
    (r"route_path (\w+) = route_path\(", r"auto \1 = route_path("),
    (r"route_path (\w+)\(", r"auto \1 = route_path("),
    (r"auto search_body = R\"", r'std::string search_body = R"'),
    (r"(\w+)->route_hash = (\w+)\.route_hash\(\);", r"\1.route = Some(\2.route());"),
    (r"handle_authentication\((\w+)->params,\s*(\w+)->embedded_params_vec,\s*(\w+)->body,\s*(\w+),\s*",
     r"handle_authentication(&env, &mut \1.params, &mut \2.embedded_params_vec, &\3.body, &\4, "),
    (r"StringUtils::randstring\(", "randstring("),
    (r"StringUtils::hmac\(", "ts_auth::hmac_sha256_base64("),
    (r"StringUtils::base64_encode\(", "ts_auth::base64_encode("),
    (r"(?m)^(\s*)bool (\w+);", r"\1bool \2 = false;"),
    (r"(?m)^(\s*)(\w+) = std::make_shared<http_req>\(\);", r"\1\2 = HttpReq::new();"),
    (r"(?m)^(\s*)(\w+) = std::make_shared<http_res>\(nullptr\);", r"\1\2 = HttpRes::new();"),
    (r"AuthManager& (\w+) = collectionManager\.getAuthManager\(\);", r"auto \1 = collectionManager.getAuthManager();"),
    (r"CollectionManager\s*&\s*collectionManager3\s*=\s*collectionManager;", ""),
    (r"\bcollectionManager3\b", "collectionManager"),
    (r"CollectionManager & collectionManager = collectionManager;", ""),
    (r"std::shared_ptr<http_req> (\w+) = std::make_shared<http_req>\(\);", r"auto \1 = HttpReq::new();"),
    (r"std::shared_ptr<http_res> (\w+) = std::make_shared<http_res>\(nullptr\);", r"auto \1 = HttpRes::new();"),
    (r"auto (\w+) = std::make_shared<http_req>\(\);", r"auto \1 = HttpReq::new();"),
    (r"auto (\w+) = std::make_shared<http_res>\(nullptr\);", r"auto \1 = HttpRes::new();"),
    (r"(\w+)->params\[([^\]]+)\]\s*=\s*([^;]+);", r"\1.set_param(\2, \3);"),
    (r"(\w+)->params\[([^\]]+)\]", r"\1.param(\2)"),
    (r"(\w+)->params\.erase\(([^)]*)\)", r"\1.params.remove(\2)"),
    (r"\b(" + HANDLERS + r")\((\w+), (\w+)\)", r"\1(&env, &mut \2, &mut \3)"),
    (r"(\w+)->final\b", r"\1.r#final"),
    (r"(\w+)->", r"\1."),
    (r"AzureConversationModel::get_minimum_required_bytes\(\)", "azure_minimum_required_bytes()"),
    (r"ConversationModelManager::insert_model_for_testing\(", "insert_conversation_model(&env, "),
    (r"ConversationModelManager::init\(store\);", ""),
]
RS_RULES = [
    (r"\.s\(\) \+ \(", ".s() + &("),
    (r"(\w+)\.body = (r#\"[\s\S]*?\"#);", r"\1.body = \2.to_string();"),
    (r"std::vector<nlohmann::json>\((\d+), (\w+)\)", r"vec![\2.clone(); \1]"),
    (r"\(([\w]+(?:\[\"[^\"]*\"\])+)\)\.into\(\)", r"\1.clone()"),
    (r"add_curation_index\((\"[^\"]*\")\)", r"add_curation_index(\1, env.curation_index(\1))"),
    # Values the C++ copies: a key given to the auth manager, a json pushed, a string a key is made from.
    (r"\.create_key\((\w+)\)", r".create_key(\1.clone())"),
    (r"\.push_back\(([a-z_]\w*)\)", r".push_back(\1.clone())"),
    (r"api_key_t\(([a-z_]\w*),", r"api_key_t(&\1,"),
    (r"(api_key_t\([^;]*?\[)([a-z_]\w*)\]", r"\1\2.clone()]"),
    (r"(handle_authentication\(&env, &mut [\w.]+, &mut [\w.]+, &[\w.]+, &\w+, )([a-z_][\w.]*)\)", r"\1&\2)"),
    (r"(handle_authentication_with_prefix\(&env, &mut [\w.]+, &mut [\w.]+, &[\w.]+, &\w+, )([a-z_][\w.]*), ", r"\1&\2, "),
    (r"\bsign\((\w+)\)", r"sign(&\1)"),
    (r"stateful_remove_docs\(&(\w+), ([^,()]+), (\w+)\)", r"stateful_remove_docs(&env, &mut \1, \2, &mut \3)"),
    (r"get_filter_ids_with_lock\(([^;,]*?), (\w+), (\w+), (\w+)\)", r"get_filter_ids_with_lock_opts(\1, &mut \2, \3, \4)"),
    (r"get_filter_ids_with_lock\(([^;]*?), ([\w.]+)\)", r"get_filter_ids_with_lock(\1, &mut \2)"),
    (r"stateful_export_docs\(&(\w+), ([^,()]+), (\w+)\)", r"stateful_export_docs(&env, &mut \1, \2, &mut \3)"),
    (r"\.include_fields\.insert\((\"[^\"]*\")\)", r".include_fields.insert(\1.to_string())"),
    (r"\.exclude_fields\.insert\((\"[^\"]*\")\)", r".exclude_fields.insert(\1.to_string())"),
    (r"\.offsets\.push_back\(0\)", ".offsets.push(0)"),
    (r"(\w+)\.docs\.is_none\(\)", r"\1.docs.is_empty()"),
    (r"let mut seq_ids: Vec<i64> =", "let mut seq_ids: Vec<u32> ="),
    (r"remove_if_found_many\((\w+), (true|false), &(\w+)\)", r"remove_if_found_many_into(&\1, \2, &mut \3)"),
    (r"remove_if_found_many\(\[([^\]]*)\], (true|false)\)", r"remove_if_found_many(&[\1], \2)"),
    (r"= params\(&\[", "= ts_v31_tests::params(&["),
    (r"base64_encode\((\w+)\)", r"base64_encode(\1.as_bytes())"),
    (r"hash_request\((\w+)\)", r"hash_request(&\1)"),
    (r"insert_conversation_model\(&env, (\w+), (\w+)\)", r"insert_conversation_model(&env, &\1, \2.clone())"),
    (r"handle_authentication_with_prefix\((\w+), (\w+), (\w+), (\w+), ",
     r"handle_authentication_with_prefix(&env, &mut \1, &mut \2, &\3, &\4, "),
    (r"get_collections_for_auth\((\w+), ((?:[^(),]|\([^()]*\))+), (\w+), ((?:[^(),]|\([^()]*\))+), (\w+), (\w+)\)",
     r"get_collections_for_auth(&env, &\1, &\2, &\3, \4, &mut \5, &mut \6)"),
    (r"\.push_back\((search|message|doc|search_params|embedded_params)\)", r".push_back(\1.clone())"),
    (r"\.set_param\(([^,()]+), (\w+)\);", r".set_param(\1, &\2);"),
    (r"hmac_sha256_base64\(([^,()]+), ([^,()]+)\)", r"hmac_sha256_base64(\1.as_bytes(), \2.as_bytes())"),
    (r"handle_authentication\((\w+), (\w+), (\w+), (\w+), ", r"handle_authentication(&env, &mut \1, &mut \2, &\3, &\4, "),
    (r"(embedded_params_vec\[\d+\]\[[^\]]+\]) = ([^;]+);", r"\1 = json!(\2);"),
    (r"use_response_cache\((\w+)\)", r"use_response_cache(&\1)"),
    (r"= (parse\(&\w+\.body\)(?:\[[^\];]+\])+);", r"= \1.clone();"),
]
EDITS = []
# `req->params = {…}`: the request's params map.
EXTRA_MAPS = [r"\w+\.params"]

# The test's lambda takes an `http_req`: ported by hand.
EDITS.append(("JoinPolicyAppliesToExportAndDocumentGet", None, r"""
#[test]
fn JoinPolicyAppliesToExportAndDocumentGet() {
    let env = Env::new();
    setup_collection(&env);
    let create_op = env.create_collection_json(parse(r#"{"name": "endpoint_policy_authors", "fields": [
        {"name": "name", "type": "string"}, {"name": "private_notes", "type": "string"}]}"#));
    assert!(create_op.ok());
    assert!(create_op.get().add(r#"{"id":"author-1","name":"Alice","private_notes":"secret"}"#).ok());
    let create_op = env.create_collection_json(parse(r#"{"name": "endpoint_policy_books", "fields": [
        {"name": "title", "type": "string"}, {"name": "author_id", "type": "string", "reference": "endpoint_policy_authors.id"}]}"#));
    assert!(create_op.ok());
    assert!(create_op.get().add(r#"{"id":"book-1","title":"One","author_id":"author-1"}"#).ok());

    let st = env.server();
    let key = |value: &str, description: &str, joins: Value| {
        let mut k = ts_auth::ApiKey::new(value, description, vec!["documents:get".into(), "documents:export".into()],
                                         vec!["endpoint_policy_books".into()], ts_auth::FAR_FUTURE_TIMESTAMP);
        k.joins = joins;
        k
    };
    let no_joins_key = key("NoEndpointJoinsKey", "no endpoint joins", json!({}));
    assert!(st.auth.create_key(no_joins_key.clone()).is_ok());
    let attach_auth_context = |req: &mut HttpReq, action: &str, key: &str| -> bool {
        let presets = st.manager.presets();
        match st.auth.authenticate(action, &[ts_auth::CollectionKey::new("endpoint_policy_books", key)], &*presets) {
            Some(embedded) => {
                req.embedded_params_vec = embedded.into_iter().map(Value::Object).collect();
                true
            }
            None => false,
        }
    };
    let request = |pairs: &[(&str, &str)]| {
        let mut req = HttpReq::new();
        for (k, v) in pairs {
            req.set_param(k, v);
        }
        req
    };

    let mut req = request(&[("collection", "endpoint_policy_books"), ("id", "book-1"), ("include_fields", "title,$endpoint_policy_authors(name)")]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:get", &no_joins_key.value));
    assert!(!get_fetch_document(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);
    assert_eq!("Joining collection `endpoint_policy_authors` is not allowed by this API key.", parse(&res.body)["message"]);

    let mut req = request(&[("collection", "endpoint_policy_books"), ("filter_by", "$endpoint_policy_authors(name:=Alice)"), ("include_fields", "title,$endpoint_policy_authors(name)")]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:export", &no_joins_key.value));
    assert!(!get_export_documents(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);
    assert_eq!("Joining collection `endpoint_policy_authors` is not allowed by this API key.", parse(&res.body)["message"]);

    let policy = json!({"endpoint_policy_authors": {"allowed_fields": ["name"], "denied_fields": ["private_notes"]}});
    let restricted_key = key("RestrictedEndpointJoinsKey", "restricted endpoint joins", policy);
    assert!(st.auth.create_key(restricted_key.clone()).is_ok());

    let mut req = request(&[("collection", "endpoint_policy_books"), ("id", "book-1"), ("include_fields", "title,$endpoint_policy_authors(name)")]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:get", &restricted_key.value));
    assert!(get_fetch_document(&env, &mut req, &mut res));
    let response = parse(&res.body);
    assert_eq!("Alice", response["endpoint_policy_authors"]["name"]);
    assert_eq!(0, response["endpoint_policy_authors"].count("private_notes"));

    let mut req = request(&[("collection", "endpoint_policy_books"), ("id", "book-1"), ("include_fields", "$endpoint_policy_authors(private_notes)")]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:get", &restricted_key.value));
    assert!(!get_fetch_document(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);

    let mut req = request(&[("collection", "endpoint_policy_books"), ("filter_by", "$endpoint_policy_authors(name:=Alice)"), ("include_fields", "title,$endpoint_policy_authors(name)")]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:export", &restricted_key.value));
    assert!(get_export_documents(&env, &mut req, &mut res));
    let response = parse(&res.body);
    assert_eq!("Alice", response["endpoint_policy_authors"]["name"]);
    assert_eq!(0, response["endpoint_policy_authors"].count("private_notes"));

    let mut req = request(&[("collection", "endpoint_policy_books"), ("filter_by", "$endpoint_policy_authors(private_notes:=secret)")]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:export", &restricted_key.value));
    assert!(!get_export_documents(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);
}
"""))

# Deviation from v31: a page of collections is taken in name order (v31: its hash map's order, cp2 first).
EDITS.append(("CollectionsPagination", '"name":"cp2",', '"name":"cp1",'))
EDITS.append(("CollectionsPagination", "let mut req = HttpReq::new();",
              "// DEV: the first page holds cp1 (name order; v31's hash map order puts cp2 first).\n    let mut req = HttpReq::new();"))

EDITS.append(("SearchCacheShouldIncludeParamNamesAndAuthorizedCollections", "AuthManager::AUTH_RESOLVED_COLLECTION_PARAM", "ts_auth::AUTH_RESOLVED_COLLECTION_PARAM"))

EDITS.append(("ExportWithJoin",
              'export_state.ref_include_exclude_fields_vec.emplace_back(ref_include_exclude_fields{"Customers", ["product_price"], "",\n                                                                                        "", ref_include::nest});',
              'export_state.ref_include_exclude_fields_vec.push(ts_query::params::RefIncludeExcludeFields { collection_name: "Customers".into(), include_fields: "product_price".into(), strategy: ts_query::params::IncludeStrategy::Nest, ..Default::default() });'))

EDITS.append(("ScopedPresetCacheIsolatesAuthorizedCollections", None, r"""
#[test]
fn ScopedPresetCacheIsolatesAuthorizedCollections() {
    let env = Env::new();
    setup_collection(&env);
    let suffix = randstring(8);
    let collection_a = format!("preset_cache_a_{suffix}");
    let collection_b = format!("preset_cache_b_{suffix}");
    let preset_name = format!("preset_cache_{suffix}");
    for name in [&collection_a, &collection_b] {
        let op = env.create_collection_json(json!({"name": name, "fields": [{"name": "title", "type": "string"}]}));
        assert!(op.ok(), "{}", op.error());
        assert!(op.get().add(json!({"id": "1", "title": name}).dump()).ok());
    }
    let parent_a = api_key_t(format!("PresetCacheParentA{suffix}"), "cache parent A", ["documents:search"], [collection_a.as_str()], ts_auth::FAR_FUTURE_TIMESTAMP);
    let parent_b = api_key_t(format!("PresetCacheParentB{suffix}"), "cache parent B", ["documents:search"], [collection_b.as_str()], ts_auth::FAR_FUTURE_TIMESTAMP);
    assert!(env.getAuthManager().create_key(parent_a.clone()).ok());
    assert!(env.getAuthManager().create_key(parent_b.clone()).ok());
    let payload = json!({"preset": preset_name}).dump();
    let key_a = ts_auth::generate_scoped_search_key(&parent_a.value, &payload);
    let key_b = ts_auth::generate_scoped_search_key(&parent_b.value, &payload);
    let route = route_path("POST", ["multi_search"], (), false, false);

    for is_union in [false, true] {
        let body = json!({"union": is_union, "searches": [{"q": "*", "query_by": "title"}]}).dump();
        // Through the server's pipeline: authentication, the response cache, the handler.
        let execute = |key: &str, cached: bool| -> Value {
            let uri = format!("/multi_search?{}", query_string(&[("use_cache", if cached { "1" } else { "0" }), ("cache_ttl", "3600")]));
            let (status, res) = pipeline(&env, "POST", &uri, &body, key);
            assert_eq!(200, status, "{res}");
            let response = parse(&res);
            if is_union { response } else { response["results"][0].clone() }
        };
        assert!(env.upsert_preset(&preset_name, json!({"collection": collection_a})).ok());
        let warm_a = execute(&key_a, true);
        assert_eq!(collection_a, warm_a["hits"][0]["document"]["title"]);

        assert!(env.upsert_preset(&preset_name, json!({"collection": collection_b})).ok());
        let mut params = BTreeMap::new();
        params.insert("use_cache".to_string(), "1".to_string());
        let mut embedded: Vec<Value> = vec![];
        assert!(handle_authentication(&env, &mut params, &mut embedded, &body, &route, &key_b));
        assert_eq!(collection_b, embedded[0][ts_auth::AUTH_RESOLVED_COLLECTION_PARAM]);
        let cached_b = execute(&key_b, true);
        assert_eq!(collection_b, cached_b["hits"][0]["document"]["title"]);
        let cold_b = execute(&key_b, false);
        assert_eq!(cold_b["hits"][0]["document"], cached_b["hits"][0]["document"]);
        if !is_union {
            assert_eq!(collection_b, cached_b["request_params"]["collection_name"]);
        }

        // A corpus change makes a cache hit observable, independently of identical responses.
        let collection_b_view = env.get_collection(&collection_b).unwrap();
        assert!(collection_b_view.add_with(json!({"id": "1", "title": "changed"}).dump(), "upsert", "", "").ok());
        let repeated_b = execute(&key_b, true);
        assert_eq!(collection_b, repeated_b["hits"][0]["document"]["title"]);
        assert_eq!("changed", execute(&key_b, false)["hits"][0]["document"]["title"]);
        assert!(collection_b_view.add_with(json!({"id": "1", "title": collection_b}).dump(), "upsert", "", "").ok());

        let mut denied_params = BTreeMap::new();
        let mut denied_embedded: Vec<Value> = vec![];
        assert!(!handle_authentication(&env, &mut denied_params, &mut denied_embedded, &body, &route, &key_a));
    }
}
"""))

EDITS.append(("MaxQueryLengthTruncatesSingleMultiAndUnionWithCache", None, r"""
#[test]
fn MaxQueryLengthTruncatesSingleMultiAndUnionWithCache() {
    let env = Env::new();
    setup_collection(&env);
    let st = env.server();
    st.cache.clear();
    env.set_max_query_len(4);
    for kind in ["single", "multi", "union"] {
        let name = format!("query_limit_{kind}");
        let created = env.create_collection_json(json!({"name": name, "fields": [{"name": "title", "type": "string"}]}));
        assert!(created.ok(), "{}", created.error());
        let collection = created.get();
        assert!(collection.add(r#"{"id":"1","title":"café"}"#).ok());
        let invoke = |query: &str, cache: bool| -> Value {
            let common = [("use_cache", if cache { "true" } else { "false" }), ("cache_ttl", "600")];
            let (status, res) = if kind == "single" {
                let mut p: Vec<(&str, &str)> = common.to_vec();
                p.extend([("q", query), ("query_by", "title"), ("num_typos", "0"), ("prefix", "false"), ("drop_tokens_threshold", "0")]);
                pipeline(&env, "GET", &format!("/collections/{name}/documents/search?{}", query_string(&p)), "", "auth_key")
            } else {
                let search = json!({"collection": name, "q": query, "query_by": "title", "num_typos": 0, "prefix": false, "drop_tokens_threshold": 0});
                let mut body = json!({"searches": [search.clone(), search]});
                if kind == "union" {
                    body["union"] = json!(true);
                }
                pipeline(&env, "POST", &format!("/multi_search?{}", query_string(&common)), &body.dump(), "auth_key")
            };
            assert_eq!(200, status, "{res}");
            parse(&res)
        };
        let members = |response: &Value| -> Vec<Value> {
            if kind == "multi" { response["results"].as_array().unwrap().clone() } else { vec![response.clone()] }
        };
        let prefix = members(&invoke("café", false));
        let first_response = invoke("cafézzzzzz", true);
        let first = members(&first_response);
        assert_eq!(prefix.len(), first.len());
        for i in 0..first.len() {
            assert_eq!(prefix[i]["hits"], first[i]["hits"]);
            assert_eq!(prefix[i]["found"], first[i]["found"]);
            if kind == "union" {
                for params in first[i]["union_request_params"].as_array().unwrap() {
                    assert_eq!("café", params["q"]);
                }
            } else {
                assert_eq!("café", first[i]["request_params"]["q"]);
            }
        }
        // Mutating the corpus independently proves the next response is cached.
        assert!(collection.add(r#"{"id":"2","title":"café"}"#).ok());
        assert_eq!(first_response, invoke("cafézzzzzz", true));
        let fresh = members(&invoke("cafézzzzzz", false));
        for i in 0..fresh.len() {
            assert!(fresh[i]["found"].as_u64().unwrap() > first[i]["found"].as_u64().unwrap());
        }
        st.cache.clear();
        env.set_max_query_len(0);
        for member in members(&invoke("cafézzzzzz", false)) {
            assert_eq!(0, member["found"]);
        }
        env.set_max_query_len(4);
    }
    st.cache.clear();
}
"""))

EDITS.append(("MultiSearchConversationZeroHitTrimmingShouldNotHang", None, r"""
#[test]
fn MultiSearchConversationZeroHitTrimmingShouldNotHang() {
    let env = Env::new();
    setup_collection(&env);
    let op = env.create_collection_json(parse(r#"{"name": "conversation_zero_hits_docs", "fields": [{"name": "title", "type": "string"}]}"#));
    assert!(op.ok());
    assert!(op.get().add(r#"{"id":"1","title":"duck story"}"#).ok());

    let model_id = format!("conversation-zero-hits-model-{}", randstring(8));
    let model = json!({
        "id": model_id,
        "model_name": "azure/test-model",
        "api_key": "dummy",
        "url": "http://127.0.0.1:1",
        "history_collection": "conversation_store",
        "max_bytes": azure_minimum_required_bytes() + 1
    });
    insert_conversation_model(&env, &model_id, model);

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    req.set_param("q", "x");
    req.embedded_params_vec.push(json!({}));
    req.body = json!({"searches": [{"collection": "conversation_zero_hits_docs", "query_by": "title"}]}).dump();

    // v31 runs it under a one-second alarm: it must come back with an error, not hang.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let handled = post_multi_search(&env, &mut req, &mut res);
            let _ = tx.send((handled, res.status_code));
        });
        let (handled, status) = rx.recv_timeout(std::time::Duration::from_secs(1)).expect("the multi search returned within a second");
        assert!(!handled && status != 0);
    });
}
"""))

EDITS.append(("TestProxy", None, r"""
#[test]
fn TestProxy() {
    let env = Env::new();
    setup_collection(&env);
    // DEV: a local server stands for https://typesense.org (the test needs no network).
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    rt.spawn(async move {
        let app = axum::Router::new().route("/", axum::routing::get(|| async { "<html>typesense</html>" }));
        axum::serve(listener, app).await.unwrap();
    });
    let url = format!("http://127.0.0.1:{port}/");

    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut direct = agent.get(&url).call().unwrap();
    let expected_status_code = u32::from(direct.status().as_u16());
    let res = direct.body_mut().read_to_string().unwrap();

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();
    let body = json!({"url": url, "method": "GET", "headers": {}});
    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(expected_status_code, resp.status_code);
    assert_eq!(res, resp.body);
}
"""))

EDITS.append(("SampleGzipIndexTest", None, r"""
#[test]
fn SampleGzipIndexTest() {
    let env = Env::new();
    setup_collection(&env);
    let fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    // DEV: v31 does not look at the result (a string default sorting field is refused, as here).
    let _ = env.create_collection("coll_hnstories", 4, &fields, "title");

    let body = std::fs::read(fixture("test/resources/hnstories.jsonl.gz")).unwrap();
    let mut z = ts_server::http::GzipStream::default();
    let out = match z.push(&body, true) {
        Ok(out) => out,
        Err((_, e)) => panic!("{e}"),
    };
    let outbuffer = String::from_utf8(out).unwrap();
    let doc_lines: Vec<&str> = outbuffer.lines().collect();

    assert_eq!(14, doc_lines.len());
    assert_eq!(r#"{"points":1,"title":"DuckDuckGo Settings"}"#, doc_lines[0]);
    assert_eq!(r#"{"points":1,"title":"Making Twitter Easier to Use"}"#, doc_lines[1]);
    assert_eq!(r#"{"points":2,"title":"London refers Uber app row to High Court"}"#, doc_lines[2]);
    assert_eq!(r#"{"points":1,"title":"Young Global Leaders, who should be nominated? (World Economic Forum)"}"#, doc_lines[3]);
    assert_eq!(r#"{"points":1,"title":"Blooki.st goes BETA in a few hours"}"#, doc_lines[4]);
    assert_eq!(r#"{"points":1,"title":"Unicode Security Data: Beta Review"}"#, doc_lines[5]);
    assert_eq!(r#"{"points":2,"title":"FileMap: MapReduce on the CLI"}"#, doc_lines[6]);
    assert_eq!(r#"{"points":1,"title":"[Full Video] NBC News Interview with Edward Snowden"}"#, doc_lines[7]);
    assert_eq!(r#"{"points":1,"title":"Hybrid App Monetization Example with Mobile Ads and In-App Purchases"}"#, doc_lines[8]);
    assert_eq!(r#"{"points":1,"title":"We need oppinion from Android Developers"}"#, doc_lines[9]);
    assert_eq!(r#"{"points":1,"title":"\\t Why Mobile Developers Should Care About Deep Linking"}"#, doc_lines[10]);
    assert_eq!(r#"{"points":2,"title":"Are we getting too Sassy? Weighing up micro-optimisation vs. maintainability"}"#, doc_lines[11]);
    assert_eq!(r#"{"points":2,"title":"Google's XSS game"}"#, doc_lines[12]);
    assert_eq!(r#"{"points":1,"title":"Telemba Turns Your Old Roomba and Tablet Into a Telepresence Robot"}"#, doc_lines[13]);
}
"""))

EDITS.append(("TestGetConversations", None, r"""
#[test]
fn TestGetConversations() {
    let env = Env::new();
    setup_collection(&env);
    env.set_model_dir(test_models_dir());
    // v31 runs it only with an OpenAI key in `api_key`.
    let Ok(api_key) = std::env::var("api_key") else { return };
    let op = env.create_collection_json(parse(r#"{
        "name": "Products",
        "fields": [
            {"name": "product_name", "type": "string", "infix": true},
            {"name": "category", "type": "string"},
            {"name": "embedding", "type":"float[]", "embed":{"from": ["product_name", "category"], "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#));
    assert!(op.ok(), "{}", op.error());
    let coll = op.get();
    for (name, category) in [("moisturizer", "beauty"), ("shampoo", "beauty"), ("shirt", "clothing"), ("pants", "clothing")] {
        let add_op = coll.add(json!({"product_name": name, "category": category}).dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.body = json!({"model_name": "openai/gpt-3.5-turbo", "api_key": api_key, "history_collection": "conversation_store"}).dump();
    assert!(post_conversation_model(&env, &mut req, &mut res), "{}", res.body);
    let model_id = parse(&res.body)["id"].s();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "Products");
    req.set_param("q", "how many products are there for clothing category?");
    req.set_param("query_by", "embedding");
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    assert!(get_search(&env, &mut req, &mut res), "{}", res.body);
    let id = parse(&res.body)["conversation"]["id"].s();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "conversation_store");
    req.set_param("q", &id);
    req.set_param("query_by", "conversation_id");
    assert!(get_search(&env, &mut req, &mut res), "{}", res.body);
    assert_eq!(2, parse(&res.body)["hits"].as_array().unwrap().len());
}
"""))

EDITS.append(("CollectionMetadataUpdate", 'store.get(Collection::get_meta_key("collection_meta"), collection_meta_json);',
              'env.store_get(Collection::get_meta_key("collection_meta"), &mut collection_meta_json);'))
