//! `filter_by`: parsing and validation against the schema, a port of v31 `src/filter.cpp` (tokenizer, shunting
//! yard, `toFilter`) and `Join::parse_reference_filter` (src/join.cpp:726). It accepts and rejects the same
//! strings as v31 with the same messages. Evaluating the tree against an index is not here.
//!
//! Entry point: [`parse_filter_query`]. The tree keeps v31's shapes ([`Filter`] is `struct filter`, [`FilterNode`]
//! is `struct filter_node_t`), so the evaluation port can follow `filter_result_iterator.cpp` field by field.

pub(crate) mod cstr;
mod geo;
mod parse;
mod to_filter;
pub(crate) mod tokenize;

pub use cstr::split_to_values;
pub use parse::{ParseOptions, parse_filter_query};
pub use tokenize::tokenize_filter_query;

use std::collections::HashMap;
use ts_schema::Field;

/// `Config::FILTER_BY_DEFAULT_OPERATIONS` (include/tsconfig.h:183).
pub const DEFAULT_FILTER_BY_MAX_OPS: usize = 100;
/// Prefix the tokenizer puts on an object filter token (include/string_utils.h:17).
pub const OBJECT_FILTER_MARKER: &str = ".{";
pub const RANGE_OPERATOR: &str = "..";
pub const GEO_FILTER_RADIUS_KEY: &str = "radius";
pub const EXACT_GEO_FILTER_RADIUS_KEY: &str = "exact_filter_radius";
/// Meters.
pub const DEFAULT_EXACT_GEO_FILTER_RADIUS_VALUE: f64 = 10000.0;
pub const MISSING_FILTER_KEY: &str = "_missing";

/// v31 `NUM_COMPARATOR` (include/filter.h:25), used by every field type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumComparator {
    LessThan,
    LessThanEquals,
    Equals,
    NotEquals,
    Contains,
    GreaterThan,
    GreaterThanEquals,
    RangeInclusive,
    ContainsPhrase,
    Missing,
}

/// v31 `FILTER_OPERATOR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterOperator {
    And,
    Or,
}

/// One operand, v31 `struct filter` (include/filter.h:47).
///
/// - Field filters: `values[i]` goes with `comparators[i]`. Numbers stay as written; bools are "1"/"0"; a range
///   `a..b` is two `RangeInclusive` entries; geo values are `"lat, lng, dist, unit"` or the polygon's points with
///   one `params` entry (`{"exact_filter_radius": meters}`) per value.
/// - `id`: document ids as written, or `["*"]`. v31 swaps them for sequence ids while parsing; here that is
///   [`FilterNode::resolve_ids`].
/// - Reference filters (`$Coll(...)`, `!$Coll(...)`): `field_name` holds the inner filter string, unparsed, as in
///   v31; it is parsed against `referenced_collection_name` when evaluated.
/// - `is_ignored_filter`: unknown field with `validate_field_names = false`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Filter {
    pub field_name: String,
    pub values: Vec<String>,
    pub comparators: Vec<NumComparator>,
    /// Negate the union of the value matches (`field:!= [...]`, `field:!x`, strings' `!=`).
    pub apply_not_equals: bool,
    pub referenced_collection_name: String,
    pub is_negate_join: bool,
    pub params: Vec<serde_json::Value>,
    pub is_ignored_filter: bool,
    /// `field:(expression)` (not in v31): `values[0]` is a text expression in `boolean_query`'s syntax, searched in this
    /// field; with `apply_not_equals` (`field:!=(…)`), the documents it does not match.
    pub expression: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FilterNodeKind {
    Operator { op: FilterOperator, left: Box<FilterNode>, right: Box<FilterNode> },
    Filter(Filter),
}

/// v31 `struct filter_node_t` (include/filter.h:101).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterNode {
    pub kind: FilterNodeKind,
    /// The text this node came from; `left op right` for operators, the whole input at the root, and
    /// `field.{...}` at an object filter root.
    pub filter_query: String,
    /// Root of a `field.{...}` subtree; `object_field_name` is `field`.
    pub is_object_filter_root: bool,
    pub object_field_name: String,
}

impl FilterNode {
    pub fn new(kind: FilterNodeKind, filter_query: String) -> Self {
        Self { kind, filter_query, is_object_filter_root: false, object_field_name: String::new() }
    }

    pub fn is_operator(&self) -> bool {
        matches!(self.kind, FilterNodeKind::Operator { .. })
    }

    pub fn filter(&self) -> Option<&Filter> {
        match &self.kind {
            FilterNodeKind::Filter(f) => Some(f),
            FilterNodeKind::Operator { .. } => None,
        }
    }

    /// What v31 does to `id` filters while parsing (src/filter.cpp:462-502): each document id becomes the
    /// sequence id `lookup` returns, and ids it does not know are dropped with their comparators. `*` stays.
    pub fn resolve_ids(&mut self, lookup: &mut dyn FnMut(&str) -> Option<String>) {
        match &mut self.kind {
            FilterNodeKind::Operator { left, right, .. } => {
                left.resolve_ids(lookup);
                right.resolve_ids(lookup);
            }
            FilterNodeKind::Filter(f) => {
                if f.field_name != "id"
                    || !f.referenced_collection_name.is_empty()
                    || f.values.first().is_some_and(|v| v == "*")
                {
                    return;
                }
                let mut values = Vec::with_capacity(f.values.len());
                let mut comparators = Vec::with_capacity(f.values.len());
                for (doc_id, comparator) in f.values.iter().zip(&f.comparators) {
                    if let Some(seq_id) = lookup(doc_id) {
                        values.push(seq_id);
                        comparators.push(*comparator);
                    }
                }
                f.values = values;
                f.comparators = comparators;
            }
        }
    }
}

/// The lookups `filter_by` parsing does on v31's `search_schema`.
pub trait SchemaView {
    /// `search_schema.find(name)`: exact name, nested fields flattened (`author.id`).
    fn field(&self, name: &str) -> Option<&Field>;
    /// Every field, by name (a `_boolean` clause searches the string ones).
    fn fields(&self) -> Vec<&Field> {
        Vec::new()
    }
}

/// Whether a `boolean_query` may name `name` in this schema: a string field, or a field referencing another
/// collection (`author` for `author.id`).
pub fn boolean_field_known(schema: &dyn SchemaView, name: &str) -> bool {
    // `ingress:`: the first paragraph (`ts_search::boolean::INGRESS`).
    name == "ingress" || schema.field(name).is_some_and(Field::is_string) || boolean_reference(schema, name).is_some()
}

/// The collection a boolean query's `name:` joins (not in v31): the one `name` references, or a `name.<x>` field
/// (`author.id` for `author:`). The same for `boolean_query` and `_boolean:`, and for the join policy.
pub fn boolean_reference(schema: &dyn SchemaView, name: &str) -> Option<String> {
    let reference = schema.field(name).filter(|f| !f.reference.is_empty()).or_else(|| {
        schema
            .fields()
            .into_iter()
            .find(|f| !f.reference.is_empty() && f.name.strip_prefix(name).is_some_and(|r| r.starts_with('.')))
    })?;
    reference.reference.split_once('.').map(|(c, _)| c.to_string())
}

/// Collection names a reference filter may name.
pub trait CollectionLookup {
    /// `CollectionManager::get_collection(name) != nullptr`; aliases count.
    fn collection_exists(&self, name: &str) -> bool;
}

impl<F: Fn(&str) -> bool> CollectionLookup for F {
    fn collection_exists(&self, name: &str) -> bool {
        self(name)
    }
}

/// A [`SchemaView`] built from a collection's fields the way v31 fills `search_schema`
/// (src/collection.cpp:8481-8490): every field but `.*` and dynamic ones (`auto`, `string*`, `x.*`), including
/// non-indexed fields and reference helpers (`brand.id_sequence_id`).
#[derive(Debug, Clone, Default)]
pub struct SearchSchema {
    fields: HashMap<String, Field>,
}

impl SearchSchema {
    pub fn new(fields: impl IntoIterator<Item = Field>) -> Self {
        let fields =
            fields.into_iter().filter(|f| f.name != ".*" && !f.is_dynamic()).map(|f| (f.name.clone(), f)).collect();
        Self { fields }
    }
}

impl SchemaView for SearchSchema {
    fn field(&self, name: &str) -> Option<&Field> {
        self.fields.get(name)
    }

    fn fields(&self) -> Vec<&Field> {
        let mut v: Vec<&Field> = self.fields.values().collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }
}

impl SchemaView for HashMap<String, Field> {
    fn field(&self, name: &str) -> Option<&Field> {
        self.get(name)
    }

    fn fields(&self) -> Vec<&Field> {
        let mut v: Vec<&Field> = self.values().collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }
}
