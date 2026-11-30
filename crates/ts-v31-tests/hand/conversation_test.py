"""Hand edits of the conversation_test draft: (test, old, new), or (test, None, port) for a whole test."""

# v31's singletons become calls on the test's collection manager; a write callback is the provider's.
CPP_RULES = [
    (r"ConversationManager::get_instance\(\)\.", "cmgr(&env)."),
    (r"OpenAIConversationModel::_async_write_callback", "Provider::OpenAi"),
    (r"CFConversationModel::_async_write_callback", "Provider::Cloudflare"),
    (r"vLLMConversationModel::_async_write_callback", "Provider::Vllm"),
    (r"GeminiConversationModel::_async_write_callback", "Provider::Gemini"),
    (r"AzureConversationModel::_async_write_callback", "Provider::Azure"),
    (r"std::shared_ptr<http_req> (\w+) = std::make_shared<http_req>\(\);", r"auto \1 = new_ctx();"),
    (r"std::shared_ptr<http_res> (\w+) = std::make_shared<http_res>\(nullptr\);", r"auto \1 = ();"),
    (r'ConversationModel::_add_async_conversation\((\w+), "(\w+)"\);', r'\1.borrow_mut().conversation_id = "\2".into();'),
    (r"auto \[req, res\] = make_async_context\(\);", "auto (req, res) = make_async_context();"),
]
RS_RULES = [
    (r"auto \((\w+), (\w+)\) = make_async_context\(\);", r"let (\1, \2) = make_async_context();"),
    (r"auto (\w+) = new_ctx\(\);", r"let \1 = new_ctx();"),
    (r"auto (\w+) = \(\);", r"let \1 = ();"),
    (r"(Provider::\w+)\((\w+), (\w+), (\w+)\);", r"\2 = conv::model::write_callback(\1, &mut \3.borrow_mut(), &\2);"),
    (r"\.delete_conversation\(([^,]+), model\[\"id\"\]\)", r'.delete_conversation(\1, model["id"].clone())'),
    (r"\.get_full_conversation\((\w+), (\w+), (\w+), ", r".get_full_conversation(&\1, &\2, &\3, "),
    (r'message = "invalid"\.to_string\(\);', 'message = json!("invalid");'),
    (r"\.delete_conversation\((\w+), ", r".delete_conversation(&\1, "),
    (r"\.push_back\(message\)", ".push_back(message.clone())"),
    (r"\.push_back\((conversation_history\[\"conversation\"\]\[\d\])\)", r".push_back(\1.clone())"),
    (r"(get_full_conversation\(&question, &answer, &dummy_model, )conversation_id\)", r"\1&conversation_id)"),
    (r"truncated\.get\(\)\.dump\(0\)\.size\(\)", "conv::model::dump0(&truncated.get()).len()"),
    (r"\.add_conversation\(([\w.]+), ([\w\"]+)\)", r'.add_conversation(\1.clone(), \2.clone(), "")'),
    (r"\.add_conversation\(([\w.]+), ([\w\"]+), (\w+)\)", r".add_conversation(\1.clone(), \2.clone(), &\3)"),
    (r"\.get_conversation\((\w+), model\)", r".get_conversation(&\1, &model)"),
    (r'\.get_conversation\(("\w+"), model\)', r".get_conversation(\1, &model)"),
    (r"\.truncate_conversation\((\w+), (\d+)\)", r".truncate_conversation(\1.clone(), \2)"),
    (r"expect_stream_output\((Provider::\w+), (\w+), (\w+), (\w+), (\w+)\)", r"expect_stream_output(\1, &\2, &\3, &\4, &\5)"),
]
EDITS = []
