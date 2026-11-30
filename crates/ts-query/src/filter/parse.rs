//! Tokens to a tree: v31 `toPostfix` (src/filter.cpp:335), `toParseTree` (:775) and `filter::parse_filter_query`
//! (:901).

use super::cstr::trim;
use super::to_filter::to_filter;
use super::tokenize::tokenize_filter_query;
use super::{
    CollectionLookup, DEFAULT_FILTER_BY_MAX_OPS, Filter, FilterNode, FilterNodeKind, FilterOperator,
    OBJECT_FILTER_MARKER, SchemaView,
};
use ts_schema::{ApiError, ApiResult};

/// Settings of [`parse_filter_query`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseOptions {
    /// v31 `validate_field_names`: when false, an unknown field becomes an ignored filter instead of an error.
    pub validate_field_names: bool,
    /// v31 `validate_max_ops` for the top level; object filters (`field.{...}`) always check.
    pub validate_max_ops: bool,
    /// v31 `filter_by_max_ops` (`--filter-by-max-ops`), operands plus operators.
    pub max_ops: usize,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self { validate_field_names: true, validate_max_ops: true, max_ops: DEFAULT_FILTER_BY_MAX_OPS }
    }
}

/// `filter::parse_filter_query`: parses and validates `filter_by` against the collection's search schema.
/// `Ok(None)` for an empty (or all-space) filter. Every error is a 400, as in v31.
pub fn parse_filter_query(
    filter_query: &str,
    schema: &dyn SchemaView,
    collections: &dyn CollectionLookup,
    options: &ParseOptions,
) -> ApiResult<Option<FilterNode>> {
    let ctx = Ctx { schema, collections, validate_field_names: options.validate_field_names, max_ops: options.max_ops };
    parse(filter_query, &ctx, "", options.validate_max_ops)
}

struct Ctx<'a> {
    schema: &'a dyn SchemaView,
    collections: &'a dyn CollectionLookup,
    validate_field_names: bool,
    max_ops: usize,
}

fn parse(
    filter_query: &str,
    ctx: &Ctx,
    object_field_prefix: &str,
    validate_max_ops: bool,
) -> ApiResult<Option<FilterNode>> {
    if trim(filter_query).is_empty() {
        return Ok(None);
    }
    let tokens = tokenize_filter_query(filter_query)?;
    let postfix = to_postfix(tokens)?;
    if validate_max_ops && postfix.len() > ctx.max_ops {
        return Err(ApiError::bad_request(format!(
            "`filter_by` has too many operations. Maximum allowed: {}. Use `--filter-by-max-ops` command line \
             argument to customize this value.",
            ctx.max_ops
        )));
    }
    let mut root = to_parse_tree(postfix, ctx, object_field_prefix)?;
    root.filter_query = filter_query.to_string();
    Ok(Some(root))
}

fn is_operator(expression: &str) -> bool {
    expression == "&&" || expression == "||"
}

/// Shunting yard. `&&` and `||` have the same precedence and are left associative: `a || b && c` is
/// `(a || b) && c` (src/filter.cpp:343).
fn to_postfix(tokens: Vec<String>) -> ApiResult<Vec<String>> {
    let unbalanced = || ApiError::bad_request("Could not parse the filter query: unbalanced parentheses.");
    let mut operator_stack: Vec<String> = Vec::new();
    let mut postfix = Vec::with_capacity(tokens.len());
    for expression in tokens {
        if is_operator(&expression) {
            while operator_stack.last().is_some_and(|top| top != "(") {
                postfix.extend(operator_stack.pop());
            }
            operator_stack.push(expression);
        } else if expression == "(" {
            operator_stack.push(expression);
        } else if expression == ")" {
            while operator_stack.last().is_some_and(|top| top != "(") {
                postfix.extend(operator_stack.pop());
            }
            if operator_stack.pop().as_deref() != Some("(") {
                return Err(unbalanced());
            }
        } else {
            postfix.push(expression);
        }
    }
    while let Some(top) = operator_stack.pop() {
        if top == "(" {
            return Err(unbalanced());
        }
        postfix.push(top);
    }
    Ok(postfix)
}

/// `std::regex_match(expression, R"(^(\$|(\!\$)).+\(.+\)$)")` (src/filter.cpp:816). ECMAScript `.` matches
/// any byte but `\n` and `\r`.
fn is_reference_filter(expression: &str) -> bool {
    let b = expression.as_bytes();
    let rest = if let Some(r) = b.strip_prefix(b"$") {
        r
    } else if let Some(r) = b.strip_prefix(b"!$") {
        r
    } else {
        return false;
    };
    if rest.len() < 4 || rest.last() != Some(&b')') || rest.iter().any(|&c| c == b'\n' || c == b'\r') {
        return false;
    }
    // `.+\(.+` before the final `)`: a `(` with at least one byte on each side.
    let inner = &rest[..rest.len() - 1];
    inner[1..inner.len() - 1].contains(&b'(')
}

/// `toParseTree`: postfix to a tree, validating each operand. When more than one operand is left over (as in
/// `(a:1)(b:2)`), the last one is the tree and the others are dropped, as in v31 (src/filter.cpp:896).
fn to_parse_tree(postfix: Vec<String>, ctx: &Ctx, object_field_prefix: &str) -> ApiResult<FilterNode> {
    let mut node_stack: Vec<FilterNode> = Vec::new();
    for expression in postfix {
        if is_operator(&expression) {
            let unbalanced = || {
                ApiError::bad_request(format!("Could not parse the filter query: unbalanced `{expression}` operands."))
            };
            let right = node_stack.pop().ok_or_else(unbalanced)?;
            let left = node_stack.pop().ok_or_else(unbalanced)?;
            let op = if expression == "&&" { FilterOperator::And } else { FilterOperator::Or };
            let filter_query = format!("{} {} {}", left.filter_query, expression, right.filter_query);
            node_stack.push(FilterNode::new(
                FilterNodeKind::Operator { op, left: Box::new(left), right: Box::new(right) },
                filter_query,
            ));
        } else if is_reference_filter(&expression) {
            let is_negate_join = expression.starts_with('!');
            let parenthesis_index = expression.find('(').unwrap_or(0);
            let collection_name = &expression[1 + usize::from(is_negate_join)..parenthesis_index];
            if !ctx.collections.collection_exists(collection_name) {
                return Err(ApiError::bad_request(format!("Referenced collection `{collection_name}` not found.")));
            }
            // The inner filter stays a string; it is parsed against the referenced collection when evaluated.
            let filter = Filter {
                field_name: expression[parenthesis_index + 1..expression.len() - 1].to_string(),
                referenced_collection_name: collection_name.to_string(),
                is_negate_join,
                ..Default::default()
            };
            node_stack.push(FilterNode::new(FilterNodeKind::Filter(filter), expression));
        } else if expression.len() > OBJECT_FILTER_MARKER.len() && expression.starts_with(OBJECT_FILTER_MARKER) {
            let object_expression = &expression[OBJECT_FILTER_MARKER.len()..];
            let curly_pos = object_expression.find('{').unwrap_or(0);
            // The token always ends with the `}` that closes this `{` (tokenize.rs `parse_object_filter`).
            let object_filter_query =
                object_expression.get(curly_pos + 1..object_expression.len().saturating_sub(1)).unwrap_or("");
            let object_prefix = &object_expression[..curly_pos];
            let Some(mut node) = parse(object_filter_query, ctx, object_prefix, true)? else {
                return Err(ApiError::bad_request("Object filter cannot be empty."));
            };
            node.is_object_filter_root = true;
            node.object_field_name = object_prefix[..object_prefix.len().saturating_sub(1)].to_string();
            node.filter_query = object_expression.to_string();
            node_stack.push(node);
        } else {
            // `toFilter`'s own codes (404 for unknown and vector fields) are not kept (src/filter.cpp:784,871).
            let filter = to_filter(&expression, ctx.schema, ctx.validate_field_names, object_field_prefix)
                .map_err(|e| ApiError::bad_request(e.message))?;
            node_stack.push(FilterNode::new(FilterNodeKind::Filter(filter), expression));
        }
    }
    node_stack.pop().ok_or_else(|| ApiError::bad_request("Filter query cannot be empty."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_regex() {
        for yes in ["$C(x)", "!$C(x)", "$C(x:(1))", "$ C (a)", "$((a)"] {
            assert!(is_reference_filter(yes), "{yes}");
        }
        for no in ["$C()", "$(x)", "C(x)", "$C(x", "$C(x\n)", "!C(x)", "$C(x) "] {
            assert!(!is_reference_filter(no), "{no}");
        }
    }

    #[test]
    fn postfix_is_left_associative() {
        let t = |v: &[&str]| v.iter().map(std::string::ToString::to_string).collect::<Vec<_>>();
        assert_eq!(to_postfix(t(&["a", "||", "b", "&&", "c"])).unwrap(), ["a", "b", "||", "c", "&&"]);
        assert_eq!(to_postfix(t(&["a", "||", "(", "b", "&&", "c", ")"])).unwrap(), ["a", "b", "c", "&&", "||"]);
        assert!(to_postfix(t(&["(", "a"])).is_err());
        assert!(to_postfix(t(&["a", ")"])).is_err());
    }
}
