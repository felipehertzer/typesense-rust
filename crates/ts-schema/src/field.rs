//! One schema field, mirroring v31's `struct field` (include/field.h:116). The type stays a string, as in v31,
//! because schemas carry dynamic forms (`string*`, `auto`, `.*` names) next to the concrete types.

use serde_json::Value;

pub mod types {
    pub const AUTO: &str = "auto";
    pub const OBJECT: &str = "object";
    pub const OBJECT_ARRAY: &str = "object[]";
    pub const STRING: &str = "string";
    pub const INT32: &str = "int32";
    pub const INT64: &str = "int64";
    pub const FLOAT: &str = "float";
    pub const BOOL: &str = "bool";
    pub const NIL: &str = "nil";
    pub const GEOPOINT: &str = "geopoint";
    pub const STRING_ARRAY: &str = "string[]";
    pub const INT32_ARRAY: &str = "int32[]";
    pub const INT64_ARRAY: &str = "int64[]";
    pub const FLOAT_ARRAY: &str = "float[]";
    pub const BOOL_ARRAY: &str = "bool[]";
    pub const GEOPOINT_ARRAY: &str = "geopoint[]";
    pub const GEOPOLYGON: &str = "geopolygon";
    pub const IMAGE: &str = "image";
    /// `string*`: string or string array, decided by the first value.
    pub const STRING_STAR: &str = "string*";

    pub fn is_array(type_def: &str) -> bool {
        type_def.len() > 2 && type_def.ends_with("[]")
    }
}

/// Suffix of the hidden helper field that holds the referenced document's sequence id (`brand.id_sequence_id`).
pub const REFERENCE_HELPER_FIELD_SUFFIX: &str = "_sequence_id";
/// Name of the hidden field listing a document's reference helper fields.
pub const REFERENCE_HELPER_FIELDS: &str = ".ref";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VecDist {
    #[default]
    Cosine,
    Ip,
}

impl VecDist {
    pub fn as_str(self) -> &'static str {
        match self {
            VecDist::Cosine => "cosine",
            VecDist::Ip => "ip",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub type_: String,
    pub facet: bool,
    pub optional: bool,
    pub index: bool,
    pub locale: String,
    pub sort: bool,
    pub infix: bool,
    /// Field inside an object.
    pub nested: bool,
    pub store: bool,
    /// Truncate string tokens at this many chars (0 = no truncation).
    pub truncate_len: u32,
    /// Field inside an array of objects that is forced to be an array: 1 true, 0 false, 2 not known yet.
    pub nested_array: i32,
    pub num_dim: usize,
    /// The `embed` object as given (`from`, `model_config`); `Value::Null` when absent.
    pub embed: Value,
    pub vec_dist: VecDist,
    /// `Collection.field` this field references; empty when none.
    pub reference: String,
    pub is_async_reference: bool,
    pub range_index: bool,
    pub track_missing_values: bool,
    pub is_reference_helper: bool,
    pub cascade_delete: bool,
    pub stem: bool,
    pub stem_dictionary: String,
    /// Not in v31: the field's words are also indexed as written (capitals kept), so a boolean query's
    /// `caseSensitive:` can find them (`ts_index::analyze::CASE_SUFFIX`). Off unless set.
    pub case_sensitive: bool,
    /// Not in v31: `ingress:` in a boolean query searches this field's first paragraph (up to its first line break;
    /// a `string[]`'s first element). Off unless set.
    pub ingress: bool,
    /// The dynamic field (`x.*`) a document's value made this field from; empty for a declared one. Kept in the
    /// stored schema, not shown by the API: dropping `x.*` drops the fields it made and no others (v31 dropped every
    /// field its pattern matched, declared children and objects named alike too: typesense#2947).
    pub from_dynamic: String,
    /// An embedding field whose `num_dim` its model chose (none was given): a remote model is not sent `dimensions`
    /// after a restart, which fixed-size models refuse (v31 sends the stored `num_dim` to every remote model then:
    /// typesense#3123). Kept in the stored schema, not shown by the API.
    pub num_dim_from_model: bool,
    /// `{"M": .., "ef_construction": ..}`; `Value::Null` when not a vector field.
    pub hnsw_params: Value,
    pub token_separators: Vec<char>,
    pub symbols_to_index: Vec<char>,
    /// v31 `field::stemmer` (`stem`, `stem_dictionary`): set by the collection that holds the field.
    pub stemmer: StemmerRef,
}

/// A field's stemmer. It follows from `stem`, `stem_dictionary` and `locale`, so fields compare equal
/// whatever it holds.
#[derive(Clone, Default)]
pub struct StemmerRef(pub Option<std::sync::Arc<dyn ts_text::Stemmer>>);

impl StemmerRef {
    pub fn get(&self) -> Option<&dyn ts_text::Stemmer> {
        self.0.as_deref()
    }
}

impl std::fmt::Debug for StemmerRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "StemmerRef(Some)" } else { "StemmerRef(None)" })
    }
}

impl PartialEq for StemmerRef {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Field {
    pub const VAL_UNKNOWN: i32 = 2;

    /// A field with v31's constructor defaults (`field(name, type, facet)`), `sort` and `infix` computed as in
    /// `set_computed_defaults`.
    pub fn new(name: &str, type_: &str, facet: bool) -> Self {
        let mut f = Field {
            name: name.to_string(),
            type_: type_.to_string(),
            facet,
            optional: false,
            index: true,
            locale: String::new(),
            sort: false,
            infix: false,
            nested: false,
            store: true,
            truncate_len: 100,
            nested_array: 0,
            num_dim: 0,
            embed: Value::Null,
            vec_dist: VecDist::Cosine,
            reference: String::new(),
            is_async_reference: false,
            range_index: false,
            track_missing_values: false,
            is_reference_helper: false,
            cascade_delete: true,
            stem: false,
            stem_dictionary: String::new(),
            case_sensitive: false,
            ingress: false,
            from_dynamic: String::new(),
            num_dim_from_model: false,
            hnsw_params: Value::Null,
            token_separators: Vec::new(),
            symbols_to_index: Vec::new(),
            stemmer: StemmerRef::default(),
        };
        f.set_computed_defaults(-1, -1);
        f.is_reference_helper =
            name.len() > REFERENCE_HELPER_FIELD_SUFFIX.len() && name.ends_with(REFERENCE_HELPER_FIELD_SUFFIX);
        f
    }

    /// `sort`/`infix` of -1 mean "not given": sort defaults to `is_num_sort_field()`, infix to false.
    pub fn set_computed_defaults(&mut self, sort: i32, infix: i32) {
        self.sort = if sort != -1 { sort != 0 } else { self.is_num_sort_field() };
        self.infix = infix != -1 && infix != 0;
    }

    pub fn is_auto(&self) -> bool {
        self.type_ == types::AUTO
    }
    pub fn is_image(&self) -> bool {
        self.type_ == types::IMAGE
    }
    pub fn is_integer(&self) -> bool {
        matches!(self.type_.as_str(), types::INT32 | types::INT32_ARRAY | types::INT64 | types::INT64_ARRAY)
    }
    pub fn is_int32(&self) -> bool {
        matches!(self.type_.as_str(), types::INT32 | types::INT32_ARRAY)
    }
    pub fn is_int64(&self) -> bool {
        matches!(self.type_.as_str(), types::INT64 | types::INT64_ARRAY)
    }
    pub fn is_float(&self) -> bool {
        matches!(self.type_.as_str(), types::FLOAT | types::FLOAT_ARRAY)
    }
    pub fn is_bool(&self) -> bool {
        matches!(self.type_.as_str(), types::BOOL | types::BOOL_ARRAY)
    }
    pub fn is_geopoint(&self) -> bool {
        matches!(self.type_.as_str(), types::GEOPOINT | types::GEOPOINT_ARRAY)
    }
    pub fn is_object(&self) -> bool {
        matches!(self.type_.as_str(), types::OBJECT | types::OBJECT_ARRAY)
    }
    pub fn is_string(&self) -> bool {
        matches!(self.type_.as_str(), types::STRING | types::STRING_ARRAY)
    }
    pub fn is_string_star(&self) -> bool {
        self.type_ == types::STRING_STAR
    }
    pub fn is_array(&self) -> bool {
        matches!(
            self.type_.as_str(),
            types::STRING_ARRAY
                | types::INT32_ARRAY
                | types::FLOAT_ARRAY
                | types::INT64_ARRAY
                | types::BOOL_ARRAY
                | types::GEOPOINT_ARRAY
                | types::OBJECT_ARRAY
                | types::GEOPOLYGON
        )
    }
    pub fn get_single_field_type(&self) -> &str {
        if types::is_array(&self.type_) { &self.type_[..self.type_.len() - 2] } else { &self.type_ }
    }
    pub fn is_dynamic_def(name: &str, type_: &str) -> bool {
        type_ == types::STRING_STAR || (name != ".*" && type_ == types::AUTO) || (name != ".*" && name.contains(".*"))
    }
    pub fn is_dynamic(&self) -> bool {
        Self::is_dynamic_def(&self.name, &self.type_)
    }
    pub fn has_numerical_index(&self) -> bool {
        matches!(self.type_.as_str(), types::INT32 | types::INT64 | types::FLOAT | types::BOOL)
    }
    pub fn is_num_sort_field(&self) -> bool {
        self.has_numerical_index() || self.is_geopoint() || self.is_geopolygon()
    }
    pub fn is_sort_field(&self) -> bool {
        self.is_num_sort_field() || self.type_ == types::STRING
    }
    pub fn is_num_sortable(&self) -> bool {
        self.sort && self.is_num_sort_field()
    }
    pub fn is_str_sortable(&self) -> bool {
        self.sort && self.type_ == types::STRING
    }
    pub fn is_sortable(&self) -> bool {
        self.is_num_sortable() || self.is_str_sortable()
    }
    pub fn is_geopolygon(&self) -> bool {
        self.type_ == types::GEOPOLYGON
    }
    pub fn has_valid_type(&self) -> bool {
        let basic = self.is_string()
            || self.is_integer()
            || self.is_float()
            || self.is_bool()
            || self.is_geopoint()
            || self.is_object()
            || self.is_auto()
            || self.is_image()
            || self.is_geopolygon();
        basic || self.is_string_star()
    }
    /// Name under which a non-string facet is indexed as strings (`_fstr_<name>`).
    pub fn faceted_name(&self) -> String {
        if self.facet && !self.is_string() { format!("_fstr_{}", self.name) } else { self.name.clone() }
    }

    /// v31 `field::get_type`: the type implied by a JSON value (`int64` for integers, `float`, `string`, `bool`,
    /// `object`, arrays of the first element's type). None when not inferable.
    pub fn type_of_value(v: &Value) -> Option<String> {
        match v {
            Value::Array(a) => {
                let first = a.first()?;
                Self::single_type_of_value(first).map(|t| format!("{t}[]"))
            }
            other => Self::single_type_of_value(other).map(str::to_string),
        }
    }

    fn single_type_of_value(v: &Value) -> Option<&'static str> {
        match v {
            Value::String(_) => Some(types::STRING),
            Value::Number(n) if n.is_f64() => Some(types::FLOAT),
            Value::Number(_) => Some(types::INT64),
            Value::Bool(_) => Some(types::BOOL),
            Value::Object(_) => Some(types::OBJECT),
            _ => None,
        }
    }
}
