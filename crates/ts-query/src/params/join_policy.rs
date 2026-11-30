//! The data of an API key's join policy (v31 `join_policy_context_t` and `resolved_join_policy_t`,
//! collection_manager.cpp:2253): what a search carries. The checks are in `ts_engine::join_policy`.

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// v31 `resolved_join_policy_t`: one collection's policy with its patterns expanded against its schema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolvedJoinPolicy {
    pub allow_all_fields: bool,
    pub allowed_fields: Vec<String>,
    pub denied_fields: Vec<String>,
    pub denied_field_patterns: Vec<String>,
}

/// v31 `join_policy_context_t`: the key's normalized policies (by collection name) and the policies resolved
/// so far (by the collection's name, so an alias shares its collection's).
#[derive(Debug, Default)]
pub struct JoinPolicyContext {
    pub policies: Map<String, Value>,
    pub resolved: Mutex<HashMap<String, Arc<ResolvedJoinPolicy>>>,
}

impl JoinPolicyContext {
    pub fn new(policies: Map<String, Value>) -> Self {
        Self { policies, resolved: Mutex::new(HashMap::new()) }
    }
}

impl PartialEq for JoinPolicyContext {
    fn eq(&self, other: &Self) -> bool {
        self.policies == other.policies
    }
}
