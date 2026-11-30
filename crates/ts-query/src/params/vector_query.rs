//! `vector_query`: v31 `VectorQueryOps::parse_vector_query_str` (src/vector_query_ops.cpp:5) and the
//! `vector_query_t` defaults (include/vector_query_ops.h:10). The checks that need the schema or the
//! documents (`id`, `distance_threshold` range, the field) are done by the caller with the parsed values.

use super::cstr;
use super::num::{is_uint32_t, stoul};
use ts_json::cnum;
use ts_schema::{ApiError, ApiResult};

#[derive(Debug, Clone, PartialEq)]
pub struct VectorQuery {
    pub field_name: String,
    pub k: usize,
    pub flat_search_cutoff: usize,
    pub distance_threshold: f32,
    pub values: Vec<f32>,
    /// The `id` parameter (query by document), resolved by the caller.
    pub id: Option<String>,
    pub alpha: f32,
    pub ef: u32,
    pub queries: Vec<String>,
    pub query_weights: Vec<f32>,
    /// `distance_threshold` as given, for the caller's range check.
    pub distance_threshold_given: bool,
}

impl Default for VectorQuery {
    fn default() -> Self {
        Self {
            field_name: String::new(),
            k: 0,
            flat_search_cutoff: 0,
            distance_threshold: f32::MAX,
            values: Vec::new(),
            id: None,
            alpha: 0.3,
            ef: 10,
            queries: Vec::new(),
            query_weights: Vec::new(),
            distance_threshold_given: false,
        }
    }
}

fn malformed(detail: &str) -> ApiError {
    ApiError::bad_request(format!("Malformed vector query string{detail}"))
}

/// v31 `StringUtils::split_list_with_backticks`: comma-separated, commas inside backticks kept.
fn split_list_with_backticks(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_ticks = false;
    for c in s.chars() {
        match c {
            '`' => {
                in_ticks = !in_ticks;
                cur.push(c);
            }
            ',' if !in_ticks => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// What embeds a vector query's `image` parameter: `(field name, base64 image)` → the vector, or None to leave it.
pub type ImageEmbedder<'a> = dyn FnMut(&str, &str) -> ApiResult<Option<Vec<f32>>> + 'a;

/// Parses `field:([v1, v2, ...], k: 10, alpha: 0.3, ...)`; `allow_empty_query` lets `[]` through without
/// an `id` (auto-embedding fields). An `image` parameter is ignored (see `parse_vector_query_with`).
pub fn parse_vector_query(s: &str, allow_empty_query: bool) -> ApiResult<VectorQuery> {
    parse_vector_query_with(s, allow_empty_query, &mut |_, _| Ok(None))
}

/// `parse_vector_query` where the `image` parameter (a base64 image) is embedded, where it stands among the
/// parameters, by `image(field_name, image)`: its vector, when it gives one, becomes the query's values.
pub fn parse_vector_query_with(
    s: &str,
    allow_empty_query: bool,
    image: &mut ImageEmbedder<'_>,
) -> ApiResult<VectorQuery> {
    let mut vq = VectorQuery::default();
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut name: Vec<u8> = Vec::new();
    while i < b.len() {
        if b[i] == b'(' || b[i] == b'[' {
            return Err(malformed(": `:` is missing after the vector field name."));
        }
        if b[i] != b':' {
            name.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        vq.field_name = String::from_utf8_lossy(&name).trim().to_string();
        while i < b.len() && b[i] != b'(' {
            i += 1;
        }
        if i >= b.len() {
            return Err(malformed("."));
        }
        i += 1;
        while i < b.len() && b[i] != b'[' {
            i += 1;
        }
        if i >= b.len() {
            return Err(malformed("."));
        }
        i += 1;
        let start = i;
        while i < b.len() && b[i] != b']' {
            i += 1;
        }
        if i >= b.len() {
            return Err(malformed("."));
        }
        let values_str = String::from_utf8_lossy(&b[start..i]).into_owned();
        i += 1;
        for v in cstr::split(&values_str, ",") {
            if !cnum::is_float(&v) {
                return Err(malformed(": one of the vector values is not a float."));
            }
            vq.values.push(cnum::stof(&v));
        }
        if i + 1 >= b.len() {
            if vq.values.is_empty() && !allow_empty_query {
                return Err(ApiError::bad_request(
                    "When a vector query value is empty, an `id` parameter must be present.",
                ));
            }
            return Ok(vq);
        }
        let param_str = String::from_utf8_lossy(&b[i..]).into_owned();
        let mut kvs = cstr::split(&param_str, ",");
        let mut j = 0;
        while j < kvs.len() {
            let mut kv_str = kvs[j].clone();
            // The query's closing parenthesis ends its last parameter only: `id: SKU-42(XL)` and
            // `queries:[red (bright), blue]` keep theirs (v31 stripped one from every parameter: typesense#3201).
            if j + 1 == kvs.len() && kv_str.ends_with(')') {
                kv_str.pop();
            }
            let kv = cstr::split(&kv_str, ":");
            if kv.len() != 2 {
                return Err(malformed("."));
            }
            if j + 1 < kvs.len() && kv[1].starts_with('[') && !kv[1].ends_with(']') {
                // An array parameter split on its commas: glue it to the next piece.
                kvs[j + 1] = format!("{kv_str},{}", kvs[j + 1]);
                j += 1;
                continue;
            }
            let (key, val) = (kv[0].as_str(), kv[1].as_str());
            match key {
                "id" => {
                    if !vq.values.is_empty() {
                        return Err(malformed(": cannot pass both vector query and `id` parameter."));
                    }
                    vq.id = Some(val.to_string());
                }
                "k" => {
                    if !is_uint32_t(val) {
                        return Err(malformed(": `k` parameter must be an integer."));
                    }
                    vq.k = stoul(val).unwrap_or(0) as usize;
                }
                "flat_search_cutoff" => {
                    if !is_uint32_t(val) {
                        return Err(malformed(": `flat_search_cutoff` parameter must be an integer."));
                    }
                    vq.flat_search_cutoff = stoul(val).unwrap_or(0) as usize;
                }
                "distance_threshold" => {
                    if !cnum::is_float(val) {
                        return Err(malformed(": `distance_threshold` parameter must be a float."));
                    }
                    vq.distance_threshold = cnum::stof(val);
                    vq.distance_threshold_given = true;
                }
                "alpha" => {
                    if !cnum::is_float(val) || !(0.0..=1.0).contains(&cnum::stof(val)) {
                        return Err(malformed(": `alpha` parameter must be a float between 0.0-1.0."));
                    }
                    vq.alpha = cnum::stof(val);
                }
                "ef" => {
                    if !is_uint32_t(val) || stoul(val) == Some(0) {
                        return Err(malformed(": `ef` parameter must be a positive integer."));
                    }
                    vq.ef = stoul(val).unwrap_or(10) as u32;
                }
                "queries" => {
                    if !(val.starts_with('[') && val.ends_with(']')) {
                        return Err(malformed(": `queries` parameter must be a list of strings."));
                    }
                    vq.queries = split_list_with_backticks(&val[1..val.len() - 1]);
                }
                "image" => {
                    if let Some(v) = image(&vq.field_name, val)? {
                        vq.values = v;
                    }
                }
                "query_weights" => {
                    if !(val.starts_with('[') && val.ends_with(']')) {
                        return Err(malformed(": `query_weights` parameter must be a list of floats."));
                    }
                    for w in cstr::split(&val[1..val.len() - 1], ",") {
                        if !cnum::is_float(&w) {
                            return Err(malformed(": `query_weights` parameter must be a list of floats."));
                        }
                        vq.query_weights.push(cnum::stof(&w));
                    }
                }
                _ => {}
            }
            j += 1;
        }
        if !vq.query_weights.is_empty() && vq.queries.len() != vq.query_weights.len() {
            return Err(malformed(": `queries` and `query_weights` must be of the same length."));
        }
        if !vq.query_weights.is_empty() && vq.query_weights.iter().sum::<f32>() != 1.0 {
            return Err(malformed(": `query_weights` must sum to 1.0."));
        }
        return Ok(vq);
    }
    Err(malformed(": `:` is missing."))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// typesense#3201: the query's closing parenthesis comes off its last parameter only.
    #[test]
    fn a_closing_parenthesis_inside_a_value_stays() {
        let q = parse_vector_query("vec:([], id: SKU-42(XL), k: 11)", true).expect("parses");
        assert_eq!((q.id.as_deref(), q.k), (Some("SKU-42(XL)"), 11));
        let q = parse_vector_query("vec:([], queries:[red (bright), blue], k: 2)", true).expect("parses");
        assert_eq!(q.queries, ["red (bright)", "blue"]);
        let q = parse_vector_query("vec:([], k: 2, id: SKU-42(XL))", true).expect("parses");
        assert_eq!(q.id.as_deref(), Some("SKU-42(XL)"));
    }

    #[test]
    fn corpus_forms() {
        let q = parse_vector_query(
            "embedding:([], k: 3, alpha: 0.80, distance_threshold: 0.85, flat_search_cutoff: 20000)",
            true,
        )
        .expect("parses");
        assert_eq!(q.field_name, "embedding");
        assert_eq!((q.k, q.flat_search_cutoff, q.ef), (3, 20000, 10));
        assert!((q.alpha - 0.8).abs() < 1e-7 && (q.distance_threshold - 0.85).abs() < 1e-7);
        let q = parse_vector_query("v:([0.5, -0.25,1e-3], k: 2)", false).expect("parses");
        assert_eq!(q.values, vec![0.5, -0.25, 0.001]);
        assert_eq!(
            parse_vector_query("v:([])", false).unwrap_err().message,
            "When a vector query value is empty, an `id` parameter must be present."
        );
        assert_eq!(
            parse_vector_query("v([1])", false).unwrap_err().message,
            "Malformed vector query string: `:` is missing after the vector field name."
        );
        assert_eq!(
            parse_vector_query("v:([1], alpha: 2)", false).unwrap_err().message,
            "Malformed vector query string: `alpha` parameter must be a float between 0.0-1.0."
        );
    }
}
