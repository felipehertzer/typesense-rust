//! Collection schema: field definitions and their parsing/validation, as in v31 `include/field.h`,
//! `src/field.cpp` and the schema parts of `src/collection_manager.cpp`.

pub mod collection;
pub mod error;
pub mod field;
pub mod parse;

pub use collection::CollectionSchema;
pub use error::{ApiError, ApiResult};
pub use field::{Field, StemmerRef, VecDist, types};
pub use parse::SchemaContext;

/// v31 `Collection::remove_flat_fields`: drops the keys listed in `.flat` and `.flat` itself.
pub fn remove_flat_fields(doc: &mut serde_json::Map<String, serde_json::Value>) {
    remove_listed(doc, ".flat");
}

/// v31 `Collection::remove_reference_helper_fields`: drops the keys listed in `.ref` and `.ref` itself.
pub fn remove_reference_helper_fields(doc: &mut serde_json::Map<String, serde_json::Value>) {
    remove_listed(doc, field::REFERENCE_HELPER_FIELDS);
}

fn remove_listed(doc: &mut serde_json::Map<String, serde_json::Value>, list_key: &str) {
    if let Some(serde_json::Value::Array(names)) = doc.remove(list_key) {
        for n in names {
            if let serde_json::Value::String(n) = n {
                doc.remove(&n);
            }
        }
    }
}

/// v31 `StringUtils::split(s, out, delim)` with the defaults: pieces trimmed of spaces (only ' ', as
/// `StringUtils::trim`), empty pieces dropped.
pub fn split_trimmed(s: &str, delim: char) -> Vec<String> {
    s.split(delim).map(|p| p.trim_matches(' ')).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// v31 `StemmerManager::validate_language`: whether snowball's `sb_stemmer_new(locale)` knows the language;
/// "" and "de_en" mean English. Any of libstemmer's names for an algorithm (`ts_snowball::MODULES`).
pub fn stem_language_supported(locale: &str) -> bool {
    let l = if locale.is_empty() || locale == "de_en" { "english" } else { locale };
    ts_snowball::algorithm(l).is_some()
}
