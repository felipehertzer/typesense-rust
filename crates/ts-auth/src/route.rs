//! The action a route needs, as v31 derives it from the route's method and path template
//! (`route_path::_get_action`, src/http_data.cpp:3), e.g. `GET /collections/:collection/documents/search`
//! is `documents:search`.

/// `resource:operation` for a route template such as `["collections", ":collection", "documents", ":id"]`.
pub fn route_action(method: &str, path_parts: &[&str]) -> String {
    let mut resource_path = String::new();
    let mut identifier_index = 0usize;
    for (i, part) in path_parts.iter().enumerate() {
        // A collection's sub-resource (`/collections/:name/curations`) reads as a top-level resource.
        if i == 0 && path_parts.len() > 2 && *part == "collections" {
            continue;
        }
        if part.starts_with(':') {
            identifier_index = i;
        } else if resource_path.is_empty() {
            resource_path = (*part).to_string();
        } else {
            resource_path.push('/');
            resource_path.push_str(part);
        }
    }

    if resource_path == "multi_search" || resource_path == "documents/search" {
        return "documents:search".into();
    }
    if resource_path == "documents/import" || resource_path == "documents/export" {
        return format!("documents:{}", &resource_path["documents/".len()..]);
    }
    if resource_path == "operations/schema_changes" {
        return "operations/schema_changes:get".into();
    }

    // Any `:param` makes a GET a `get`, so `GET /collections/:collection/synonyms` is `synonyms:get`.
    let operation = match method {
        "GET" if identifier_index != 0 => "get",
        "GET" => "list",
        "POST" => "create",
        "PUT" => "upsert",
        "DELETE" => "delete",
        "PATCH" => "update",
        _ => "unknown",
    };
    format!("{resource_path}:{operation}")
}
