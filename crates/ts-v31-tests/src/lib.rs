//! v31's C++ test suite (`test/*.cpp`, upstream `v31` 8532fc29) ported to Rust and run against the Rust
//! engine. Each file in `tests/` is one C++ file, each `#[test]` one `TEST_F` with the same name, so the
//! inventory (`inventory.py`) can tell what is ported, what passes, and what waits for a missing feature.
//!
//! The harness mirrors the C++ test API so a ported test reads like the original:
//! - `Env` is the `CollectionManager` over a fresh store (`init(store, 1.0, "auth_key")`);
//! - `field!(name, type, facet, optional, index, …)` takes `field`'s constructor arguments in order;
//! - `Coll::add` / `get` / `remove` are `Collection::add` / `get` / `remove` with their defaults;
//! - `search!(coll, q, fields, filter, facets, sort, num_typos, per_page, page, token_order, prefixes, …)` takes
//!   the test-only `Collection::search` overload's arguments in order, with that overload's defaults
//!   (include/collection.h:1095), and runs `Collection::search(collection_search_args_t&)`;
//! - `Env::do_search` is `CollectionManager::do_search` (HTTP-style parameters);
//! - `Op<T>` is v31's `Option<T>` (`ok()`, `get()`, `code()`, `error()`);
//! - the `J` trait gives `serde_json::Value` nlohmann's accessors (`size()`, `count()`, `get<T>()` as `s()`, `i()`…).
//!
//! Fixtures are v31's own files under `fixtures/test/`.

#![allow(non_upper_case_globals, non_snake_case, non_camel_case_types)]

pub use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
/// A set's `add`, `remove`, `get`, `list` and `to_view_json` (v31's names).
pub use ts_engine::rule_sets::RuleSet as _;
pub use ts_engine::{Collection, CollectionManager};
use ts_engine::{ImportOptions, IndexOperation};
pub use ts_query::params::{Enable, SearchArgs, SortBy, TextMatchType, TokenOrdering};

// ---------------------------------------------------------------------------------------------------
// Constants with v31's names.

pub const FREQUENCY: TokenOrdering = TokenOrdering::Frequency;
pub const MAX_SCORE: TokenOrdering = TokenOrdering::MaxScore;
pub const NOT_SET: TokenOrdering = TokenOrdering::NotSet;
pub const off: Enable = Enable::Off;
pub const fallback: Enable = Enable::Fallback;
pub const always: Enable = Enable::Always;
pub const max_score: TextMatchType = TextMatchType::MaxScore;
pub const max_weight: TextMatchType = TextMatchType::MaxWeight;
pub const sum_score: TextMatchType = TextMatchType::SumScore;

/// `Index::*` constants the tests pass.
pub mod Index {
    pub const DROP_TOKENS_THRESHOLD: usize = 1;
    pub const TYPO_TOKENS_THRESHOLD: usize = 1;
    pub const DEFAULT_TOPSTER_SIZE: usize = 250;
}

/// `Config::get_instance()`: the server defaults the tests read (each test's manager keeps its own limits).
pub struct Config;

impl Config {
    pub fn get_instance() -> ConfigView {
        ConfigView(ts_engine::limits::Limits::default())
    }
}

pub struct ConfigView(ts_engine::limits::Limits);

impl ConfigView {
    pub fn get_max_group_limit(&self) -> usize {
        self.0.max_group_limit
    }
    pub fn get_max_per_page(&self) -> usize {
        self.0.max_per_page
    }
    /// Search analytics (query suggestions) are not part of the search results the tests read.
    pub fn set_enable_search_analytics(&self, _on: bool) {}
}

pub const UINT32_MAX: u32 = u32::MAX;
pub const UINT_MAX: u32 = u32::MAX;

pub const INT16_MAX: i16 = i16::MAX;

/// `field_types::*`.
pub mod field_types {
    pub use ts_schema::types::*;
}

/// `sort_field_const::*`.
pub mod sort_field_const {
    pub const text_match: &str = "_text_match";
    pub const seq_id: &str = "_seq_id";
    pub const eval: &str = "_eval";
    pub const vector_distance: &str = "_vector_distance";
    pub const group_found: &str = "_group_found";
    pub const asc: &str = "ASC";
    pub const desc: &str = "DESC";
}

/// `token_ordering::*`.
pub mod token_ordering {
    pub use super::{FREQUENCY, MAX_SCORE, NOT_SET};
}

/// `DIRTY_VALUES::*` as `parse_dirty_values_option` names them.
pub mod DIRTY_VALUES {
    pub const REJECT: &str = "REJECT";
    pub const DROP: &str = "DROP";
    pub const COERCE_OR_REJECT: &str = "COERCE_OR_REJECT";
    pub const COERCE_OR_DROP: &str = "COERCE_OR_DROP";
}

/// `index_operation_t`.
/// `index_operation_t`.
pub mod index_operation_t {
    pub const CREATE: &str = "create";
    pub const UPSERT: &str = "upsert";
    pub const UPDATE: &str = "update";
    pub const EMPLACE: &str = "emplace";
}

pub const CREATE: &str = "create";
pub const UPSERT: &str = "upsert";
pub const UPDATE: &str = "update";
pub const EMPLACE: &str = "emplace";

/// `DIRTY_VALUES::*`.
pub mod dirty_values {
    pub const REJECT: &str = "reject";
    pub const DROP: &str = "drop";
    pub const COERCE_OR_REJECT: &str = "coerce_or_reject";
    pub const COERCE_OR_DROP: &str = "coerce_or_drop";
}

// ---------------------------------------------------------------------------------------------------
// Fixtures.

/// A file of v31's test tree (`test/documents.jsonl`, `test/resources/…`).
pub fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures").join(rel)
}

/// The lines of a fixture (`std::getline` over the file).
/// `test_models_dir()`: models shared by every test run, kept across runs (the first embedding test
/// downloads a public `ts/` model, as v31's tests do). `TS_V31_TEST_MODELS` overrides the place.
pub fn test_models_dir() -> String {
    std::env::var("TS_V31_TEST_MODELS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/v31-test-models").to_string())
}

/// `test_tmp_path(sub)`: this test process's scratch directory, plus `sub`.
pub fn test_tmp_path(sub: &str) -> String {
    let root = std::env::temp_dir().join("ts-v31-tests").join(format!("{}-tmp", std::process::id()));
    format!("{}{sub}", root.display())
}

/// `system(cmd)`: the tests' `mkdir -p` / `rm -rf`.
pub fn system(cmd: impl AsRef<str>) -> i32 {
    std::process::Command::new("sh").arg("-c").arg(cmd.as_ref()).status().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1)
}

/// A number as gtest's float assertions take it: a Rust number or a json number.
pub trait AsF64 {
    fn as_f64(&self) -> f64;
}

macro_rules! as_f64_num {
    ($($t:ty),*) => {$(
        impl AsF64 for $t {
            fn as_f64(&self) -> f64 {
                *self as f64
            }
        }
    )*};
}
as_f64_num!(f32, f64, i32, i64, u32, u64, usize);

impl AsF64 for Value {
    fn as_f64(&self) -> f64 {
        self.as_f64().unwrap_or_else(|| panic!("not a number: {self}"))
    }
}

impl<T: AsF64> AsF64 for &T {
    fn as_f64(&self) -> f64 {
        AsF64::as_f64(*self)
    }
}

/// `DEFAULT_FILTER_BY_CANDIDATES` (include/filter.h).
pub const DEFAULT_FILTER_BY_CANDIDATES: usize = 4;

/// `sort_by(eval_expressions, scores, order)`: an `_eval` sort.
pub fn sort_by_eval(expressions: &[&str], scores: &[i64], order: &str) -> SortBy {
    SortBy {
        name: "_eval".to_string(),
        order: order.to_string(),
        eval_expressions: expressions.iter().map(|e| e.to_string()).collect(),
        eval_scores: scores.to_vec(),
        ..Default::default()
    }
}

/// gtest `ASSERT_FLOAT_EQ(expected, actual)`: equal as `float`s within 4 units in the last place.
pub fn assert_float_eq(expected: impl AsF64, actual: impl AsF64) {
    let (a, b) = (expected.as_f64() as f32, actual.as_f64() as f32);
    let ulps = |x: f32| {
        let i = x.to_bits() as i32;
        if i < 0 { i32::MIN.wrapping_sub(i) } else { i }
    };
    let close = a == b || (!a.is_nan() && !b.is_nan() && (ulps(a) as i64 - ulps(b) as i64).abs() <= 4);
    assert!(close, "ASSERT_FLOAT_EQ: expected {a}, actual {b}");
}

/// gtest `ASSERT_NEAR(expected, actual, abs_error)`.
pub fn assert_near(expected: impl AsF64, actual: impl AsF64, abs_error: impl AsF64) {
    let (a, b, e) = (expected.as_f64(), actual.as_f64(), abs_error.as_f64());
    assert!((a - b).abs() <= e, "ASSERT_NEAR: expected {a}, actual {b}, abs_error {e}");
}

/// nlohmann `j[i]` on the left of an assignment: a null becomes an array, which grows with nulls up to `i`.
pub fn cxx_at(v: &mut Value, i: usize) -> &mut Value {
    if v.is_null() {
        *v = json!([]);
    }
    let a = v.as_array_mut().unwrap_or_else(|| panic!("json index {i} on a non-array"));
    if a.len() <= i {
        a.resize(i + 1, Value::Null);
    }
    &mut a[i]
}

/// `std::filesystem::exists(path)`.
pub fn path_exists(path: impl AsRef<str>) -> bool {
    std::path::Path::new(path.as_ref()).exists()
}

/// `validator_t::validate_embed_fields(document, embedding_fields, search_schema, is_update)`.
pub fn validate_embed_fields(
    doc: &Value,
    embedding_fields: &[ts_schema::Field],
    schema: &[ts_schema::Field],
    is_update: bool,
) -> Op<bool> {
    let empty = Map::new();
    let refs: Vec<&ts_schema::Field> = embedding_fields.iter().collect();
    ts_engine::validator::validate_embed_fields(doc.as_object().unwrap_or(&empty), &refs, schema, is_update)
        .map(|()| true)
        .into()
}

/// `std::ifstream` of a path outside the fixtures, read with `getline`: no lines when it cannot be opened.
pub fn file_lines(path: &str) -> Vec<String> {
    std::fs::read_to_string(path).map(|s| s.lines().map(str::to_string).collect()).unwrap_or_default()
}

pub fn fixture_lines(rel: &str) -> Vec<String> {
    std::fs::read_to_string(fixture(rel))
        .unwrap_or_else(|e| panic!("fixture {rel}: {e}"))
        .lines()
        .map(str::to_string)
        .collect()
}

// ---------------------------------------------------------------------------------------------------
// v31 `Option<T>`.

/// What `Op::get` gives on an error: C++ `Option<T>::get()` returns the default-constructed value.
pub trait OpValue: Clone {
    fn on_error(code: u32, message: &str) -> Self {
        panic!("Op::get on an error (a C++ test would dereference a null pointer): {code} {message}")
    }
}

impl OpValue for Value {
    fn on_error(_: u32, _: &str) -> Self {
        Value::Null
    }
}

impl OpValue for bool {
    fn on_error(_: u32, _: &str) -> Self {
        false
    }
}

impl OpValue for String {
    fn on_error(_: u32, _: &str) -> Self {
        String::new()
    }
}

impl OpValue for Map<String, Value> {
    fn on_error(_: u32, _: &str) -> Self {
        Map::new()
    }
}

macro_rules! op_value_num {
    ($($t:ty),*) => {$(
        impl OpValue for $t {
            fn on_error(_: u32, _: &str) -> Self {
                0
            }
        }
    )*};
}
op_value_num!(u32, u64, usize, i32, i64);

impl OpValue for Arc<Collection> {}
impl OpValue for Coll<'_> {}
impl OpValue for ts_query::filter::FilterNode {}
impl OpValue for ts_engine::nl_search::SchemaPromptParams {}

#[derive(Debug, Clone)]
pub struct Op<T> {
    r: Result<T, (u32, String)>,
}

impl<T> Op<T> {
    pub fn ok_with(v: T) -> Self {
        Self { r: Ok(v) }
    }
    pub fn err(code: u32, msg: impl Into<String>) -> Self {
        Self { r: Err((code, msg.into())) }
    }
    pub fn ok(&self) -> bool {
        self.r.is_ok()
    }
    /// The value (a copy, as C++ `Option<T>::get()` returns one). On an error C++ returns the value's default
    /// (a null json, `false`, ""); a pointer would crash, and so does this (`OpValue::on_error`).
    pub fn get(&self) -> T
    where
        T: OpValue,
    {
        match &self.r {
            Ok(v) => v.clone(),
            Err((c, m)) => T::on_error(*c, m),
        }
    }
    pub fn code(&self) -> u32 {
        match &self.r {
            Ok(_) => 200,
            Err((c, _)) => *c,
        }
    }
    pub fn error(&self) -> String {
        match &self.r {
            Ok(_) => String::new(),
            Err((_, m)) => m.clone(),
        }
    }
}

impl<T> From<ts_schema::ApiResult<T>> for Op<T> {
    fn from(r: ts_schema::ApiResult<T>) -> Self {
        Self { r: r.map_err(|e| (u32::from(e.code), e.message)) }
    }
}

// ---------------------------------------------------------------------------------------------------
// nlohmann accessors on `serde_json::Value`.

pub trait J {
    /// `size()`: elements of an array or object, 1 for a scalar, 0 for null.
    /// `get<std::vector<float>>()`.
    fn fv(&self) -> Vec<f32>;
    fn size(&self) -> usize;
    /// `count(key)`.
    fn count(&self, key: &str) -> usize;
    fn contains(&self, key: &str) -> bool;
    /// `get<std::string>()`.
    fn s(&self) -> String;
    /// `get<std::vector<std::string>>()`.
    fn sv(&self) -> Vec<String> {
        self.iter().into_iter().map(|v| v.s()).collect()
    }
    /// `get<int>()` / `get<int64_t>()` / `get<size_t>()`.
    fn i(&self) -> i64;
    /// `get<float>()` / `get<double>()`.
    fn f(&self) -> f64;
    /// `get<bool>()`.
    fn b(&self) -> bool;
    /// `dump()` (nlohmann's compact form, keys sorted).
    fn dump(&self) -> String;
    /// `clear()`: null.
    fn clear(&mut self);
    /// `push_back(v)`: appends, turning null into an array first.
    fn push_back(&mut self, v: impl ToJson);
    /// `emplace_back(v)`: as `push_back`.
    fn emplace_back(&mut self, v: impl ToJson) {
        self.push_back(v);
    }
    /// `empty()`.
    fn empty(&self) -> bool;
    /// Iterating a json: an array's elements, an object's values.
    fn iter(&self) -> Vec<&Value>;
    /// `items()`: key (an array's index as a string) and value of each element.
    fn items(&self) -> Vec<Item<'_>>;
    /// `erase(key)`.
    fn erase(&mut self, key: &str) -> usize;
}

/// A value nlohmann converts to json (`j.push_back(x)` with `x` a string, a number, a json…).
pub trait ToJson {
    fn to_json(self) -> Value;
}

macro_rules! to_json_into {
    ($($t:ty),*) => {$(
        impl ToJson for $t {
            fn to_json(self) -> Value {
                Value::from(self)
            }
        }
    )*};
}
to_json_into!(&str, String, i32, i64, u32, u64, usize, f32, f64, bool, Value);

impl ToJson for &String {
    fn to_json(self) -> Value {
        Value::from(self.as_str())
    }
}

impl ToJson for &Value {
    fn to_json(self) -> Value {
        self.clone()
    }
}

/// `std::mt19937`.
pub use ts_search::rank::Mt19937;

/// `std::uniform_int_distribution<>(a, b)` as libstdc++ (GCC 11+) draws from a 32-bit engine: Lemire's
/// nearly-divisionless method on 64-bit products.
pub struct UniformIntDistribution {
    a: i64,
    b: i64,
}

impl UniformIntDistribution {
    pub fn new(a: i64, b: i64) -> Self {
        Self { a, b }
    }

    pub fn sample(&self, g: &mut Mt19937) -> i64 {
        let range = (self.b - self.a) as u64 as u32;
        if range == u32::MAX {
            return self.a + i64::from(g.next_u32());
        }
        let erange = range + 1;
        let mut product = u64::from(g.next_u32()) * u64::from(erange);
        let mut low = product as u32;
        if low < erange {
            let threshold = erange.wrapping_neg() % erange;
            while low < threshold {
                product = u64::from(g.next_u32()) * u64::from(erange);
                low = product as u32;
            }
        }
        self.a + (product >> 32) as i64
    }
}

/// `std::uniform_real_distribution<>(a, b)` as libstdc++ draws a double from a 32-bit engine:
/// `generate_canonical<double, 53>` takes two draws (low word first).
pub struct UniformRealDistribution {
    a: f64,
    b: f64,
}

impl UniformRealDistribution {
    pub fn new(a: f64, b: f64) -> Self {
        Self { a, b }
    }

    pub fn sample(&self, g: &mut Mt19937) -> f64 {
        let r = 4_294_967_296.0f64;
        let lo = f64::from(g.next_u32());
        let hi = f64::from(g.next_u32());
        let mut x = (lo + hi * r) / (r * r);
        if x >= 1.0 {
            x = 1.0 - f64::EPSILON / 2.0;
        }
        x * (self.b - self.a) + self.a
    }
}

/// C's `static_cast<float>(rand()) / static_cast<float>(RAND_MAX)`: a float in [0, 1] (the C tests seed it
/// with the time, so any generator does).
pub fn c_rand_unit() -> f32 {
    use std::cell::Cell;
    thread_local!(static STATE: Cell<u64> = const { Cell::new(0x9E37_79B9_7F4A_7C15) });
    STATE.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        (x >> 40) as f32 / ((1u64 << 24) - 1) as f32
    })
}

/// gtest's `FAIL()`.
#[allow(non_snake_case)]
pub fn FAIL() -> ! {
    panic!("FAIL()")
}

impl J for Value {
    fn fv(&self) -> Vec<f32> {
        self.as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(f64::NAN) as f32).collect()).unwrap_or_default()
    }
    fn size(&self) -> usize {
        match self {
            Value::Null => 0,
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 1,
        }
    }
    fn count(&self, key: &str) -> usize {
        usize::from(self.get(key).is_some())
    }
    fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    fn s(&self) -> String {
        self.as_str().unwrap_or_else(|| panic!("not a string: {self}")).to_string()
    }
    fn i(&self) -> i64 {
        self.as_i64()
            .or_else(|| self.as_u64().map(|u| u as i64))
            .or_else(|| self.as_f64().map(|f| f as i64))
            .unwrap_or_else(|| panic!("not a number: {self}"))
    }
    fn f(&self) -> f64 {
        self.as_f64().unwrap_or_else(|| panic!("not a number: {self}"))
    }
    fn b(&self) -> bool {
        self.as_bool().unwrap_or_else(|| panic!("not a bool: {self}"))
    }
    fn dump(&self) -> String {
        ts_json::to_string(self)
    }
    fn clear(&mut self) {
        *self = match self {
            Value::Array(_) => json!([]),
            Value::Object(_) => json!({}),
            _ => Value::Null,
        };
    }
    fn push_back(&mut self, v: impl ToJson) {
        if self.is_null() {
            *self = json!([]);
        }
        if let Value::Array(a) = self {
            a.push(v.to_json());
        }
    }
    fn empty(&self) -> bool {
        self.size() == 0
    }
    fn iter(&self) -> Vec<&Value> {
        match self {
            Value::Array(a) => a.iter().collect(),
            Value::Object(o) => o.values().collect(),
            _ => Vec::new(),
        }
    }
    fn items(&self) -> Vec<Item<'_>> {
        match self {
            Value::Array(a) => a.iter().enumerate().map(|(i, v)| Item { k: i.to_string(), v }).collect(),
            Value::Object(o) => o.iter().map(|(k, v)| Item { k: k.clone(), v }).collect(),
            _ => Vec::new(),
        }
    }
    fn erase(&mut self, key: &str) -> usize {
        self.as_object_mut().and_then(|o| o.remove(key)).map_or(0, |_| 1)
    }
}

/// One element of nlohmann's `items()`.
pub struct Item<'a> {
    k: String,
    v: &'a Value,
}

impl Item<'_> {
    pub fn key(&self) -> String {
        self.k.clone()
    }
    pub fn value(&self) -> &Value {
        self.v
    }
}

/// `push_back` / `emplace_back` on vectors: C++ copies the element (a `&String` from a loop goes in as a
/// `String`).
pub trait PushBack<U> {
    fn push_back(&mut self, v: U);
    fn emplace_back(&mut self, v: U) {
        self.push_back(v)
    }
}

impl<T, U: Into<T>> PushBack<U> for Vec<T> {
    fn push_back(&mut self, v: U) {
        self.push(v.into());
    }
}

/// `std::string::erase(pos, len)`.
pub trait CxxString {
    fn erase(&mut self, pos: usize, len: usize);
}

impl CxxString for String {
    fn erase(&mut self, pos: usize, len: usize) {
        let end = pos.saturating_add(len).min(self.len());
        self.replace_range(pos.min(self.len())..end, "");
    }
}

/// `std::set::count(v)`.
pub trait SetCount<A> {
    fn count(&self, v: A) -> usize;
}

impl<A: AsRef<str>> SetCount<A> for BTreeSet<String> {
    fn count(&self, v: A) -> usize {
        usize::from(self.contains(v.as_ref()))
    }
}

impl<A: TryInto<i64>> SetCount<A> for BTreeSet<i64> {
    fn count(&self, v: A) -> usize {
        v.try_into().map_or(0, |v| usize::from(self.contains(&v)))
    }
}

/// `std::vector::empty()`.
pub trait Empty {
    fn empty(&self) -> bool;
}

impl<T> Empty for Vec<T> {
    fn empty(&self) -> bool {
        self.is_empty()
    }
}

impl<T> Empty for BTreeSet<T> {
    fn empty(&self) -> bool {
        self.is_empty()
    }
}

impl<K, V> Empty for BTreeMap<K, V> {
    fn empty(&self) -> bool {
        self.is_empty()
    }
}

impl SetCount<reference_pair_t> for BTreeSet<reference_pair_t> {
    fn count(&self, v: reference_pair_t) -> usize {
        usize::from(self.contains(&v))
    }
}

/// `std::map::emplace(key, value)`: inserted unless the key is there.
pub trait MapEmplace<V> {
    fn emplace(&mut self, key: impl Into<String>, value: impl std::borrow::Borrow<V>) -> bool;
}

impl<V: Clone> MapEmplace<V> for BTreeMap<String, V> {
    fn emplace(&mut self, key: impl Into<String>, value: impl std::borrow::Borrow<V>) -> bool {
        let key = key.into();
        if self.contains_key(&key) {
            return false;
        }
        self.insert(key, value.borrow().clone());
        true
    }
}

/// `std::map::at(key)` and `begin()` (the first entry, as `->first` / `->second`).
pub trait MapAt<V> {
    fn at(&self, key: &str) -> &V;
    fn begin(&self) -> MapEntry<'_, V>;
}

/// `map.begin()`: `first` and `second` of the first entry.
pub struct MapEntry<'a, V> {
    pub first: &'a String,
    pub second: &'a V,
}

impl<V> MapAt<V> for BTreeMap<String, V> {
    fn at(&self, key: &str) -> &V {
        self.get(key).unwrap_or_else(|| panic!("map::at: no key {key}"))
    }
    fn begin(&self) -> MapEntry<'_, V> {
        let (first, second) = self.iter().next().expect("map::begin on an empty map");
        MapEntry { first, second }
    }
}

/// `set.begin()`: the first element.
pub trait SetBegin<T> {
    fn begin(&self) -> &T;
}

impl<T> SetBegin<T> for BTreeSet<T> {
    fn begin(&self) -> &T {
        self.iter().next().expect("set::begin on an empty set")
    }
}

impl Empty for str {
    fn empty(&self) -> bool {
        self.is_empty()
    }
}

impl Empty for String {
    fn empty(&self) -> bool {
        self.is_empty()
    }
}

/// `std::map<std::string, …>::erase(key)` / `count(key)`.
pub trait MapOps {
    fn erase(&mut self, key: impl AsRef<str>) -> usize;
    fn count(&self, key: impl AsRef<str>) -> usize;
}

impl<V> MapOps for BTreeMap<String, V> {
    fn erase(&mut self, key: impl AsRef<str>) -> usize {
        usize::from(self.remove(key.as_ref()).is_some())
    }
    fn count(&self, key: impl AsRef<str>) -> usize {
        usize::from(self.contains_key(key.as_ref()))
    }
}

/// `StringUtils::split(s, out, delim)` (the default: trimmed parts, empty ones dropped).
pub fn split(s: &str, delim: &str) -> Vec<String> {
    s.split(delim).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// `nlohmann::json::parse`.
pub fn parse(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or_else(|e| panic!("bad JSON {e}: {s}"))
}

// ---------------------------------------------------------------------------------------------------
// Fields.

/// A schema field, as v31's `field` constructor builds it; `json()` is its create-request form.
#[derive(Debug, Clone)]
pub struct F(pub Map<String, Value>);

impl F {
    /// `field.name`.
    pub fn name(&self) -> String {
        self.0.get("name").and_then(Value::as_str).unwrap_or_default().to_string()
    }

    /// `field.type`.
    pub fn r#type(&self) -> String {
        self.0.get("type").and_then(Value::as_str).unwrap_or_default().to_string()
    }

    pub fn new(name: &str, type_: &str, facet: bool) -> Self {
        let mut m = Map::new();
        m.insert("name".into(), json!(name));
        m.insert("type".into(), json!(type_));
        m.insert("facet".into(), json!(facet));
        Self(m)
    }
    pub fn has(&self, k: &str) -> bool {
        self.0.get(k).is_some()
    }

    pub fn set(mut self, k: &str, v: Value) -> Self {
        self.0.insert(k.into(), v);
        self
    }
    pub fn json(&self) -> Value {
        Value::Object(self.0.clone())
    }

    /// The engine's field (v31's `field` object, as `field_from_json` reads a stored one).
    pub fn to_field(&self) -> ts_schema::Field {
        ts_schema::parse::field_from_json(&self.json())
    }
}

/// `get_nested_map(fields)`: a `tsl::htrie_map<char, field>` of the nested fields (by name).
pub fn get_nested_map(fields: &[F]) -> Vec<ts_schema::Field> {
    let mut m: Vec<ts_schema::Field> = Vec::new();
    for f in fields {
        let f = f.to_field();
        match m.iter_mut().find(|x| x.name == f.name) {
            Some(x) => *x = f,
            None => m.push(f),
        }
    }
    m
}

/// `field::` static functions.
pub mod field {
    use super::*;

    /// `field::field_from_json(json)`.
    pub fn field_from_json(v: impl std::borrow::Borrow<Value>) -> ts_schema::Field {
        ts_schema::parse::field_from_json(v.borrow())
    }

    /// `field::flatten_doc(doc, nested_fields, dyn_fields, is_update, flattened_fields)`.
    pub fn flatten_doc(
        doc: &mut Value,
        nested: &[ts_schema::Field],
        _dyn_fields: EmptyList,
        is_update: bool,
        out: &mut Vec<ts_schema::Field>,
    ) -> Op<bool> {
        let Value::Object(m) = doc else { return Op::err(400, "not an object") };
        match ts_engine::flatten::flatten_doc(m, nested, &[], is_update) {
            Ok(fields) => {
                out.extend(fields);
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `field::compact_nested_fields(nested_fields)`: drops the children of every field (`erase_prefix(name + ".")`).
    pub fn compact_nested_fields(nested: &mut Vec<ts_schema::Field>) {
        let names: Vec<String> = nested.iter().map(|f| f.name.clone()).collect();
        for n in names {
            let prefix = format!("{n}.");
            nested.retain(|f| !f.name.starts_with(&prefix));
        }
    }
}

/// v31's `field(name, type, facet, optional, index, locale, sort, infix, nested, nested_array, num_dim,
/// vec_dist, reference, embed, range_index, store, stem, stem_dictionary, hnsw_params, async_reference,
/// token_separators, symbols_to_index, cascade_delete, truncate_len, track_missing_values)`.
/// `sort`/`infix` take -1 (the type's default), 0 or 1 as in C++.
#[macro_export]
macro_rules! field {
    ($name:expr, $ty:expr, $facet:expr $(, $rest:expr)* $(,)?) => {{
        let mut f = $crate::F::new($name, $ty, $facet);
        let mut _i = 0usize;
        $( f = $crate::field_positional(f, _i, $crate::Arg::from(($rest).clone())); _i += 1; )*
        f
    }};
}

pub fn field_positional(f: F, i: usize, a: Arg) -> F {
    match i {
        0 => f.set("optional", json!(a.bool())),
        1 => f.set("index", json!(a.bool())),
        2 => match a.string() {
            s if s.is_empty() => f,
            s => f.set("locale", json!(s)),
        },
        3 => match a.int() {
            -1 => f,
            v => f.set("sort", json!(v != 0)),
        },
        4 => match a.int() {
            -1 => f,
            v => f.set("infix", json!(v != 0)),
        },
        // `nested` / `nested_array` are derived from the schema in v31's create path.
        5 | 6 => f,
        7 => match a.int() {
            0 => f,
            v => f.set("num_dim", json!(v)),
        },
        8 => f.set("vec_dist", json!(a.string())),
        9 => match a.string() {
            s if s.is_empty() => f,
            s => f.set("reference", json!(s)),
        },
        10 => match a.value() {
            Value::Null => f,
            v => f.set("embed", v),
        },
        11 => f.set("range_index", json!(a.bool())),
        12 => f.set("store", json!(a.bool())),
        13 => f.set("stem", json!(a.bool())),
        14 => match a.string() {
            s if s.is_empty() => f,
            s => f.set("stem_dictionary", json!(s)),
        },
        15 => match a.value() {
            Value::Null => f,
            v => f.set("hnsw_params", v),
        },
        16 => f.set("async_reference", json!(a.bool())),
        17 => match a.value() {
            Value::Array(v) if v.is_empty() => f,
            v => f.set("token_separators", v),
        },
        18 => match a.value() {
            Value::Array(v) if v.is_empty() => f,
            v => f.set("symbols_to_index", v),
        },
        // C++ builds the field object directly: `cascade_delete` is only checked (and only matters) with a
        // `reference`, so without one it is left out of the schema.
        19 => match f.has("reference") {
            true => f.set("cascade_delete", json!(a.bool())),
            false => f,
        },
        20 => f.set("truncate_len", json!(a.int())),
        21 => f.set("track_missing_values", json!(a.bool())),
        _ => panic!("field: no argument {i}"),
    }
}

/// `vector_distance_type_t`.
pub const cosine: &str = "cosine";
pub const ip: &str = "ip";

// ---------------------------------------------------------------------------------------------------
// Positional arguments.

/// A C++ argument value: what a test passes to a positional macro.
#[derive(Debug, Clone)]
pub enum Arg {
    Int(i64),
    Bool(bool),
    Str(String),
    Strs(Vec<String>),
    Bools(Vec<bool>),
    Ints(Vec<i64>),
    Order(TokenOrdering),
    En(Enable),
    Ens(Vec<Enable>),
    Match(TextMatchType),
    Json(Value),
    Float(f64),
    /// `{}`: an empty list or set of any kind.
    Empty,
}

/// `{}` in a C++ argument list.
#[derive(Debug, Clone, Copy)]
pub struct EmptyList;

/// `{}` for a `std::vector<field>` parameter.
impl AsRef<[F]> for EmptyList {
    fn as_ref(&self) -> &[F] {
        &[]
    }
}
pub const EMPTY: EmptyList = EmptyList;

/// `{}` for a `std::string` parameter is the empty string.
impl std::ops::Deref for EmptyList {
    type Target = str;
    fn deref(&self) -> &str {
        ""
    }
}

impl EmptyList {
    /// `{}` as an empty sort list.
    pub fn to_vec(&self) -> Vec<SortBy> {
        Vec::new()
    }
}

impl Arg {
    pub fn int(&self) -> i64 {
        match self {
            Arg::Int(v) => *v,
            Arg::Bool(b) => i64::from(*b),
            // `{0}` for a scalar parameter: C++ brace-initializes it.
            Arg::Ints(v) if v.len() == 1 => v[0],
            other => panic!("expected an integer, got {other:?}"),
        }
    }
    pub fn usize(&self) -> usize {
        usize::try_from(self.int()).unwrap_or(usize::MAX)
    }
    pub fn float(&self) -> f64 {
        match self {
            Arg::Float(v) => *v,
            Arg::Int(v) => *v as f64,
            other => panic!("expected a number, got {other:?}"),
        }
    }
    pub fn bool(&self) -> bool {
        match self {
            Arg::Bool(b) => *b,
            Arg::Int(v) => *v != 0,
            other => panic!("expected a bool, got {other:?}"),
        }
    }
    pub fn string(&self) -> String {
        match self {
            Arg::Str(s) => s.clone(),
            Arg::Empty => String::new(),
            // `{"text"}`: a `std::string` brace-initialized from one literal.
            Arg::Strs(v) if v.len() == 1 => v[0].clone(),
            other => panic!("expected a string, got {other:?}"),
        }
    }
    pub fn strings(&self) -> Vec<String> {
        match self {
            Arg::Strs(v) => v.clone(),
            Arg::Empty => Vec::new(),
            Arg::Str(s) => vec![s.clone()],
            other => panic!("expected strings, got {other:?}"),
        }
    }
    pub fn bools(&self) -> Vec<bool> {
        match self {
            Arg::Bools(v) => v.clone(),
            Arg::Bool(b) => vec![*b],
            Arg::Empty => Vec::new(),
            other => panic!("expected bools, got {other:?}"),
        }
    }
    pub fn ints(&self) -> Vec<i64> {
        match self {
            Arg::Ints(v) => v.clone(),
            Arg::Int(v) => vec![*v],
            Arg::Empty => Vec::new(),
            other => panic!("expected integers, got {other:?}"),
        }
    }
    pub fn value(&self) -> Value {
        match self {
            Arg::Json(v) => v.clone(),
            Arg::Empty => json!([]),
            Arg::Strs(v) => json!(v),
            Arg::Str(s) => json!(s),
            other => panic!("expected JSON, got {other:?}"),
        }
    }
}

macro_rules! from_int {
    ($($t:ty),*) => { $( impl From<$t> for Arg { fn from(v: $t) -> Self { Arg::Int(v as i64) } } )* };
}
from_int!(i32, i64, u32, u64, usize, u16, i16);

impl From<f32> for Arg {
    fn from(v: f32) -> Self {
        Arg::Float(f64::from(v))
    }
}

impl From<f64> for Arg {
    fn from(v: f64) -> Self {
        Arg::Float(v)
    }
}

impl From<bool> for Arg {
    fn from(v: bool) -> Self {
        Arg::Bool(v)
    }
}
impl From<&str> for Arg {
    fn from(v: &str) -> Self {
        Arg::Str(v.to_string())
    }
}
impl From<String> for Arg {
    fn from(v: String) -> Self {
        Arg::Str(v)
    }
}
impl From<&String> for Arg {
    fn from(v: &String) -> Self {
        Arg::Str(v.clone())
    }
}
impl<const N: usize> From<[&str; N]> for Arg {
    fn from(v: [&str; N]) -> Self {
        Arg::Strs(v.iter().map(|s| s.to_string()).collect())
    }
}
impl From<Vec<&str>> for Arg {
    fn from(v: Vec<&str>) -> Self {
        Arg::Strs(v.iter().map(|s| s.to_string()).collect())
    }
}
/// `{v}`: a vector brace-initialized from another (a copy).
impl From<[Vec<String>; 1]> for Arg {
    fn from([v]: [Vec<String>; 1]) -> Self {
        Arg::from(v)
    }
}

impl From<Vec<String>> for Arg {
    fn from(v: Vec<String>) -> Self {
        Arg::Strs(v)
    }
}
impl From<&Vec<String>> for Arg {
    fn from(v: &Vec<String>) -> Self {
        Arg::Strs(v.clone())
    }
}
impl From<BTreeSet<String>> for Arg {
    fn from(v: BTreeSet<String>) -> Self {
        Arg::Strs(v.into_iter().collect())
    }
}
impl<const N: usize> From<[char; N]> for Arg {
    fn from(v: [char; N]) -> Self {
        Arg::Strs(v.iter().map(|c| c.to_string()).collect())
    }
}

impl<const N: usize> From<[bool; N]> for Arg {
    fn from(v: [bool; N]) -> Self {
        Arg::Bools(v.to_vec())
    }
}
impl From<Vec<bool>> for Arg {
    fn from(v: Vec<bool>) -> Self {
        Arg::Bools(v)
    }
}
impl<const N: usize> From<[i32; N]> for Arg {
    fn from(v: [i32; N]) -> Self {
        Arg::Ints(v.iter().map(|x| i64::from(*x)).collect())
    }
}
impl From<Vec<i32>> for Arg {
    fn from(v: Vec<i32>) -> Self {
        Arg::Ints(v.iter().map(|x| i64::from(*x)).collect())
    }
}
impl From<Vec<u32>> for Arg {
    fn from(v: Vec<u32>) -> Self {
        Arg::Ints(v.iter().map(|x| i64::from(*x)).collect())
    }
}
impl From<TokenOrdering> for Arg {
    fn from(v: TokenOrdering) -> Self {
        Arg::Order(v)
    }
}
impl From<Enable> for Arg {
    fn from(v: Enable) -> Self {
        Arg::En(v)
    }
}
impl<const N: usize> From<[Enable; N]> for Arg {
    fn from(v: [Enable; N]) -> Self {
        Arg::Ens(v.to_vec())
    }
}
impl From<TextMatchType> for Arg {
    fn from(v: TextMatchType) -> Self {
        Arg::Match(v)
    }
}
impl From<Value> for Arg {
    fn from(v: Value) -> Self {
        Arg::Json(v)
    }
}
impl From<EmptyList> for Arg {
    fn from(_: EmptyList) -> Self {
        Arg::Empty
    }
}

/// `spp::sparse_hash_set<std::string>{…}`.
pub fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// A `tsl::htrie_set<char>` argument: `{"a", "b"}` (an array) or `tsl::htrie_set<char>()` / `{}` (EMPTY).
pub trait NameSet {
    fn names(&self) -> BTreeSet<String>;
}

impl<const N: usize> NameSet for [&str; N] {
    fn names(&self) -> BTreeSet<String> {
        set(self)
    }
}

impl NameSet for EmptyList {
    fn names(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// `Collection::prune_doc(doc, include_names, exclude_names, parent_name = "")`.
pub fn prune_doc_with(doc: &mut Value, include: &dyn NameSet, exclude: &dyn NameSet, parent: &str) {
    if let Value::Object(m) = doc {
        ts_engine::prune::prune_doc(m, &include.names(), &exclude.names(), parent);
    }
}

#[macro_export]
macro_rules! prune_doc {
    ($doc:expr, $inc:expr, $exc:expr) => {
        $crate::prune_doc_with(&mut $doc, &$inc, &$exc, "")
    };
    ($doc:expr, $inc:expr, $exc:expr, $parent:expr) => {
        $crate::prune_doc_with(&mut $doc, &$inc, &$exc, $parent)
    };
}

/// `std::vector<std::string>{…}`.
pub fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// `sort_by(name, order)`.
pub fn sort_by(name: &str, order: &str) -> SortBy {
    ts_query::params::parse_sort_by(&format!("{name}:{order}")).and_then(|v| v.into_iter().next()).unwrap_or(SortBy {
        name: name.to_string(),
        order: order.to_uppercase(),
        ..Default::default()
    })
}

// ---------------------------------------------------------------------------------------------------
// Search (the test-only `Collection::search` overload).

pub struct Search {
    pub args: SearchArgs,
}

fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0)
}

impl Search {
    /// The first six arguments and the overload's defaults for the others.
    pub fn new(q: &str, fields: Arg, filter: &str, facets: Arg, sort: Vec<SortBy>, num_typos: Arg) -> Self {
        let ctx = ts_query::params::InitContext {
            stopwords_set: String::new(),
            start_ts: now_us(),
            enable_lazy_filter: false,
        };
        let mut a = SearchArgs::defaults(q.to_string(), &ctx);
        a.search_fields = fields.strings();
        a.filter_query = filter.to_string();
        a.facet_fields = facets.strings();
        a.sort_fields = sort;
        a.num_typos = num_typos.ints().into_iter().map(|v| v as u32).collect();
        // The overload's defaults where they differ from `init`'s.
        a.page = 1;
        a.token_order = FREQUENCY;
        a.search_cutoff_ms = 6000 * 1000;
        a.max_candidates = 4;
        a.infixes = vec![off];
        a.facet_strategy = "exhaustive".to_string();
        a.remote_embedding_timeout_ms = 30000;
        Self { args: a }
    }

    /// The overload's argument `7 + i` (`per_page` is 0).
    pub fn positional(&mut self, i: usize, v: Arg) {
        let a = &mut self.args;
        match i {
            0 => a.per_page = v.usize(),
            1 => a.page = v.usize(),
            2 => {
                a.token_order = match v {
                    Arg::Order(o) => o,
                    other => panic!("token_order: {other:?}"),
                }
            }
            3 => a.prefixes = v.bools(),
            4 => a.drop_tokens_threshold = v.usize(),
            5 => a.include_fields = v.strings().into_iter().collect(),
            6 => a.exclude_fields = v.strings().into_iter().collect(),
            7 => a.max_facet_values = v.usize(),
            8 => a.simple_facet_query = v.string(),
            9 => a.snippet_threshold = v.usize(),
            10 => a.highlight_affix_num_tokens = v.usize(),
            11 => a.highlight_full_fields = v.string(),
            12 => a.typo_tokens_threshold = v.usize(),
            13 => a.pinned_hits_str = v.string(),
            14 => a.hidden_hits_str = v.string(),
            15 => a.group_by_fields = v.strings(),
            16 => a.group_limit = v.usize(),
            17 => a.highlight_start_tag = v.string(),
            18 => a.highlight_end_tag = v.string(),
            19 => a.query_by_weights = v.ints().into_iter().map(|x| x as u32).collect(),
            20 => a.limit_hits = v.usize(),
            21 => a.prioritize_exact_match = v.bool(),
            22 => a.pre_segmented_query = v.bool(),
            23 => a.enable_curations = v.bool(),
            24 => a.highlight_fields = v.string(),
            25 => a.exhaustive_search = v.bool(),
            26 => a.search_cutoff_ms = v.usize(),
            27 => a.min_len_1typo = v.usize(),
            28 => a.min_len_2typo = v.usize(),
            29 => {
                a.split_join_tokens = match v {
                    Arg::En(e) => e,
                    other => panic!("split_join_tokens: {other:?}"),
                }
            }
            30 => a.max_candidates = v.usize(),
            31 => {
                a.infixes = match v {
                    Arg::Ens(e) => e,
                    Arg::En(e) => vec![e],
                    Arg::Empty => Vec::new(),
                    other => panic!("infixes: {other:?}"),
                }
            }
            32 => a.max_extra_prefix = v.usize(),
            33 => a.max_extra_suffix = v.usize(),
            34 => a.facet_query_num_typos = v.usize(),
            35 => a.filter_curated_hits_option = v.bool(),
            36 => a.prioritize_token_position = v.bool(),
            37 => a.vector_query = v.string(),
            38 => a.enable_highlight_v1 = v.bool(),
            39 => a.start_ts = v.int() as u64,
            40 => {
                a.match_type = match v {
                    Arg::Match(m) => m,
                    other => panic!("match_type: {other:?}"),
                }
            }
            41 => a.facet_sample_percent = v.usize(),
            42 => a.facet_sample_threshold = v.usize(),
            43 => a.facet_sample_slope = v.usize(),
            44 => a.offset = v.usize(),
            45 => a.facet_strategy = v.string(),
            46 => a.remote_embedding_timeout_ms = v.usize(),
            47 => a.remote_embedding_num_tries = v.usize(),
            48 => a.stopwords_set = v.string(),
            49 => a.facet_return_parent = v.strings(),
            // 50: `ref_include_exclude_fields_vec` (built by the include parser here).
            50 => {}
            51 => a.drop_tokens_mode_str = v.string(),
            52 => a.prioritize_num_matching_fields = v.bool(),
            53 => a.group_missing_values = v.bool(),
            54 => a.conversation = v.bool(),
            55 => a.conversation_model_id = v.string(),
            56 => a.conversation_id = v.string(),
            57 => a.curation_tags = v.string(),
            58 => a.voice_query = v.string(),
            59 => a.enable_typos_for_numerical_tokens = v.bool(),
            60 => a.enable_synonyms = v.bool(),
            61 => a.demote_synonym_match = v.bool(),
            62 => a.synonym_prefix = v.bool(),
            63 => a.synonym_num_typos = v.usize(),
            64 => a.enable_lazy_filter = v.bool(),
            65 => a.enable_typos_for_alpha_numerical_tokens = v.bool(),
            66 => a.max_filter_by_candidates = v.usize(),
            67 => a.rerank_hybrid_matches = v.bool(),
            68 => a.validate_field_names = v.bool(),
            69 => a.enable_analytics = v.bool(),
            70 => a.analytics_tag = v.string(),
            71 => a.personalization_user_id = v.string(),
            72 => a.personalization_model_id = v.string(),
            73 => a.personalization_type = v.string(),
            74 => a.personalization_user_field = v.string(),
            75 => a.personalization_item_field = v.string(),
            76 => a.personalization_event_name = v.string(),
            77 => a.personalization_n_events = v.usize(),
            78 => a.synonym_sets = v.strings(),
            79 => a.diversity_lamda = v.float() as f32,
            80 => a.group_max_candidates = v.usize(),
            81 => a.diversity_limit = v.usize(),
            82 => a.facet_min_occurrence_ratio = v.float() as f32,
            _ => panic!("search: argument {} not mapped", i + 6),
        }
    }
}

/// `collection->search(q, fields, filter, facets, sort_fields, num_typos, …)` with the overload's positional
/// arguments after the sixth.
#[macro_export]
macro_rules! search {
    ($coll:expr, $q:expr, $fields:expr, $filter:expr, $facets:expr, $sort:expr, $typos:expr $(, $rest:expr)* $(,)?) => {{
        let mut s = $crate::Search::new(
            &$q,
            $crate::Arg::from(($fields).clone()),
            &$filter,
            $crate::Arg::from(($facets).clone()),
            ($sort).to_vec(),
            $crate::Arg::from(($typos).clone()),
        );
        let mut _i = 0usize;
        $( s.positional(_i, $crate::Arg::from(($rest).clone())); _i += 1; )*
        $coll.run(s)
    }};
}

// ---------------------------------------------------------------------------------------------------
// The collection manager over a fresh store.

static NEXT_ENV: AtomicU64 = AtomicU64::new(0);

pub struct Env {
    dir: PathBuf,
    pub mgr: Arc<CollectionManager>,
    /// The HTTP side (`ts_server`) over `mgr`, made on first use and again after a restart.
    server: std::sync::Mutex<Option<Arc<ts_server::state::AppState>>>,
}

impl Env {
    /// `collectionManager.dispose(); delete store; store = new Store(dir); init(…); load(…)`: a restart of the
    /// test's server on the same data dir. Every `Coll` of the old manager must be dropped first.
    pub fn restart(&mut self) {
        // The old manager (and its store) closes before the new one opens the same files.
        let placeholder = {
            let tmp = self.dir.join("db.empty");
            let st = Arc::new(ts_store::Store::open(&tmp, &ts_store::StoreOptions::default()).expect("store"));
            Arc::new(CollectionManager::open(st, None).expect("manager"))
        };
        *self.server.lock().expect("server") = None;
        drop(std::mem::replace(&mut self.mgr, placeholder));
        let model_dir = self.mgr.model_dir();
        let store =
            Arc::new(ts_store::Store::open(&self.dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let mgr = CollectionManager::new(store, Some(&self.dir)).expect("manager");
        // v31's `EmbedderManager::model_dir` is a static: a restart keeps it, and the collections load their
        // models from it.
        if let Some(d) = &model_dir {
            mgr.set_model_dir(d);
        }
        mgr.load_collections().expect("load");
        self.mgr = Arc::new(mgr);
        let _ = std::fs::remove_dir_all(self.dir.join("db.empty"));
    }
}

/// v31's `fields::*` names (include/field.h).
pub mod fields {
    pub const name: &str = "name";
    pub const r#type: &str = "type";
    pub const facet: &str = "facet";
    pub const optional: &str = "optional";
    pub const index: &str = "index";
    pub const sort: &str = "sort";
    pub const infix: &str = "infix";
    pub const locale: &str = "locale";
    pub const nested: &str = "nested";
    pub const nested_array: &str = "nested_array";
    pub const num_dim: &str = "num_dim";
    pub const vec_dist: &str = "vec_dist";
    pub const reference: &str = "reference";
    pub const async_reference: &str = "async_reference";
    pub const embed: &str = "embed";
    pub const from: &str = "from";
    pub const range_index: &str = "range_index";
    pub const stem: &str = "stem";
    pub const store: &str = "store";
    pub const truncate_len: &str = "truncate_len";
    pub const cascade_delete: &str = "cascade_delete";
    pub const mapping: &str = "mapping";
    pub const model_name: &str = "model_name";
    pub const stem_dictionary: &str = "stem_dictionary";
    pub const token_separators: &str = "token_separators";
    pub const symbols_to_index: &str = "symbols_to_index";
    pub const indexing_prefix: &str = "indexing_prefix";
    pub const query_prefix: &str = "query_prefix";
    pub const api_key: &str = "api_key";
    pub const model_config: &str = "model_config";
    pub const personalization_type: &str = "personalization_type";
    pub const reference_helper_fields: &str = ".ref";
    pub const hnsw_params: &str = "hnsw_params";
    pub const track_missing_values: &str = "track_missing_values";
}

/// A `tsl::htrie_map<char, field>` or `std::vector<field>` of a collection: by position or by name.
#[derive(Debug, Clone)]
pub struct FieldMap(pub Vec<ts_schema::Field>);

impl std::ops::Deref for FieldMap {
    type Target = Vec<ts_schema::Field>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for FieldMap {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl std::ops::Index<&str> for FieldMap {
    type Output = ts_schema::Field;
    fn index(&self, name: &str) -> &ts_schema::Field {
        self.0.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("no field `{name}`"))
    }
}

impl std::ops::Index<usize> for FieldMap {
    type Output = ts_schema::Field;
    fn index(&self, i: usize) -> &ts_schema::Field {
        &self.0[i]
    }
}

impl FieldMap {
    pub fn count(&self, name: &str) -> usize {
        usize::from(self.0.iter().any(|f| f.name == name))
    }
    pub fn at(&self, name: &str) -> ts_schema::Field {
        self[name].clone()
    }
    pub fn size(&self) -> usize {
        self.0.len()
    }
    pub fn find(&self, name: &str) -> Option<&ts_schema::Field> {
        self.0.iter().find(|f| f.name == name)
    }
    /// `end()`: what `find` gives for a missing name.
    pub fn end(&self) -> Option<&ts_schema::Field> {
        None
    }
}

/// `it.value()` on a map iterator `find` returned.
pub trait IterValue<'a, T> {
    fn value(&self) -> &'a T;
}

impl<'a, T> IterValue<'a, T> for Option<&'a T> {
    fn value(&self) -> &'a T {
        self.expect("iterator at end()")
    }
}

impl Default for Env {
    fn default() -> Self {
        Self::new()
    }
}

impl Env {
    pub fn new() -> Self {
        // v31's tests are a `TEST_BUILD`.
        ts_engine::remote_embed::set_test_build(true);
        let n = NEXT_ENV.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join("ts-v31-tests").join(format!("{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("test dir");
        let store =
            Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let mgr = Arc::new(CollectionManager::open(store, Some(&dir)).expect("manager"));
        // v31's `EmbedderManager::model_dir` is a static the suite's earlier tests set to `test_models_dir()`;
        // a test that wants another one sets it.
        mgr.set_model_dir(std::path::Path::new(&test_models_dir()));
        Self { dir, mgr, server: std::sync::Mutex::new(None) }
    }

    /// The server's state over this env's manager (bootstrap key `auth_key`, as v31's fixtures init it).
    pub fn server(&self) -> Arc<ts_server::state::AppState> {
        let mut s = self.server.lock().expect("server");
        s.get_or_insert_with(|| {
            Arc::new(ts_server::state::AppState::for_tests(self.mgr.clone(), "auth_key", &self.dir))
        })
        .clone()
    }

    /// `create_collection(name, num_memory_shards, fields, default_sorting_field)`: v31's engine overload, the
    /// fields as given (`CollectionManager::create_from_fields`).
    pub fn create_collection(
        &self,
        name: impl AsRef<str>,
        num_memory_shards: usize,
        fields: &(impl AsRef<[F]> + ?Sized),
        default_sorting_field: &str,
    ) -> Op<Coll<'_>> {
        self.create_collection_with(name, num_memory_shards, fields, default_sorting_field, Vec::new())
    }

    /// `create_collection(name, num_memory_shards, fields, default_sorting_field, created_at,
    /// fallback_field_type, symbols_to_index, token_separators, enable_nested_fields, model, metadata,
    /// synonym_sets, curation_sets)`: the arguments after the fourth, in order.
    pub fn create_collection_with(
        &self,
        name: impl AsRef<str>,
        num_memory_shards: usize,
        fields: &(impl AsRef<[F]> + ?Sized),
        default_sorting_field: &str,
        rest: Vec<Arg>,
    ) -> Op<Coll<'_>> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut schema = ts_schema::CollectionSchema {
            name: name.as_ref().to_string(),
            id: 0,
            fields: fields.as_ref().iter().map(F::to_field).collect(),
            default_sorting_field: default_sorting_field.to_string(),
            created_at: now,
            num_memory_shards: num_memory_shards as u64,
            fallback_field_type: String::new(),
            symbols_to_index: Vec::new(),
            token_separators: Vec::new(),
            enable_nested_fields: false,
            synonym_sets: Vec::new(),
            curation_sets: Vec::new(),
            metadata: Value::Null,
            voice_query_model: None,
        };
        for (i, a) in rest.into_iter().enumerate() {
            match i {
                0 => schema.created_at = u64::try_from(a.int()).unwrap_or(0),
                1 => schema.fallback_field_type = a.string(),
                2 => schema.symbols_to_index = a.strings(),
                3 => schema.token_separators = a.strings(),
                4 => schema.enable_nested_fields = a.bool(),
                5 => {}
                6 => match a.value() {
                    Value::Array(v) if v.is_empty() => {}
                    v => schema.metadata = v,
                },
                7 => schema.synonym_sets = a.strings(),
                8 => schema.curation_sets = a.strings(),
                _ => panic!("create_collection: argument {} not mapped", i + 5),
            }
        }
        match self.mgr.create_from_fields(schema) {
            Ok(c) => Op::ok_with(Coll { c, env: self }),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }

    /// `create_collection(req_json)`.
    pub fn create_collection_json(&self, req: Value) -> Op<Coll<'_>> {
        let r: Op<Arc<Collection>> = self.mgr.create(req).into();
        match r.ok() {
            true => Op::ok_with(Coll { c: r.get(), env: self }),
            false => Op::err(r.code(), r.error()),
        }
    }

    /// `--filter-by-max-ops` for this manager (C++ re-inits the manager with it).
    pub fn set_filter_by_max_ops(&self, n: usize) {
        let mut l = ts_engine::Peers::limits(&*self.mgr);
        l.filter_by_max_ops = n;
        self.mgr.set_limits(l);
    }

    /// The personalization fixtures' `SetUp`: `rm -rf <models> && mkdir -p <models>` (this test's own directory) set
    /// as the model directory.
    pub fn use_fresh_model_dir(&self) {
        let dir = self.dir.join("models");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("models dir");
        self.mgr.set_model_dir(&dir);
    }

    /// `EmbedderManager::set_model_dir(dir)` for this manager.
    pub fn set_model_dir(&self, dir: impl AsRef<str>) {
        self.mgr.set_model_dir(std::path::Path::new(dir.as_ref()));
    }

    /// `Config::set_max_query_len` for this manager.
    pub fn set_max_query_len(&self, n: usize) {
        let mut l = ts_engine::Peers::limits(&*self.mgr);
        l.max_query_len = n;
        self.mgr.set_limits(l);
    }

    /// `Config::set_enable_search_analytics` for this manager.
    pub fn set_search_analytics(&self, on: bool) {
        let mut l = ts_engine::Peers::limits(&*self.mgr);
        l.search_analytics = on;
        self.mgr.set_limits(l);
    }

    /// `AnalyticsManager::get_instance()`: this manager's.
    pub fn analytics(&self) -> &std::sync::Arc<ts_engine::analytics::Analytics> {
        self.mgr.analytics()
    }

    /// The fixture's analytics store (`new Store(analytics_dir, …, FOURWEEKS_SECS)`).
    pub fn analytics_events_store(&self) -> Arc<ts_store::Store> {
        Arc::new(
            ts_store::Store::open_with_ttl(
                &self.dir.join("analytics-db"),
                &ts_store::StoreOptions::default(),
                2_419_200,
            )
            .expect("analytics store"),
        )
    }

    /// The number of keys in the store (the C++ tests walk a RocksDB iterator).
    pub fn store_num_keys(&self) -> usize {
        self.mgr.store().scan_prefix(Vec::new()).count()
    }

    /// The store's keys (lossy UTF-8), for diagnosing a count.
    pub fn store_keys(&self) -> Vec<String> {
        self.mgr
            .store()
            .scan_prefix(Vec::new())
            .filter_map(|kv| kv.ok())
            .map(|(k, _)| String::from_utf8_lossy(&k).into_owned())
            .collect()
    }

    pub fn get_collection(&self, name: impl AsRef<str>) -> Option<Coll<'_>> {
        self.mgr.get(name.as_ref()).map(|c| Coll { c, env: self })
    }

    pub fn drop_collection(&self, name: impl AsRef<str>) -> Op<Value> {
        self.mgr.drop_collection(name.as_ref()).into()
    }

    /// `CollectionManager::do_search(req_params, embedded_params, json_res, now)` as C++ calls it: the response
    /// JSON goes into `json_res` when the search succeeds.
    /// `CollectionManager::do_search(req_params, embedded_params, json_res, now)`; a `&mut` map comes back as v31
    /// leaves `req_params` (embedded parameters and preset applied).
    pub fn do_search_into(
        &self,
        mut params: impl SearchParamsArg,
        embedded: &Value,
        json_res: &mut String,
    ) -> Op<bool> {
        let empty = Map::new();
        let embedded_map = embedded.as_object().unwrap_or(&empty);
        let mut prepared = params.get().clone();
        let r: Op<Value> = self.mgr.do_search_in_place(&mut prepared, embedded_map).into();
        params.put_back(&prepared);
        match r.ok() {
            true => {
                *json_res = ts_json::to_string(&r.get());
                Op::ok_with(true)
            }
            false => Op::err(r.code(), r.error()),
        }
    }

    /// `CollectionManager::do_search(req_params, embedded_params, json_res, now)`: the parsed result.
    pub fn do_search(&self, params: &BTreeMap<String, String>, embedded: &Value) -> Op<Value> {
        let empty = Map::new();
        self.mgr.do_search(params.clone(), embedded.as_object().unwrap_or(&empty)).into()
    }

    /// `CollectionManager::upsert_symlink(alias, collection)`: an alias.
    /// `store->get(key, value)`: the value into `out`.
    pub fn store_get(&self, key: impl AsRef<[u8]>, out: &mut String) -> StoreStatus {
        match self.mgr.store().get(key.as_ref()) {
            Ok(Some(v)) => {
                *out = String::from_utf8_lossy(&v).into_owned();
                StoreStatus::FOUND
            }
            Ok(None) => StoreStatus::NOT_FOUND,
            Err(_) => StoreStatus::ERROR,
        }
    }

    /// `store->insert(key, value)`.
    pub fn store_insert(&self, key: impl AsRef<[u8]>, value: impl AsRef<[u8]>) -> bool {
        self.mgr.store().insert(key.as_ref(), value.as_ref()).is_ok()
    }

    /// `store->remove(key)`.
    pub fn store_remove(&self, key: impl AsRef<str>) -> bool {
        self.mgr.store().remove(key.as_ref()).is_ok()
    }

    /// `store->contains(key)`.
    pub fn store_contains(&self, key: impl AsRef<str>) -> bool {
        self.mgr.store().contains(key.as_ref()).unwrap_or(false)
    }

    pub fn upsert_symlink(&self, name: impl AsRef<str>, collection: impl AsRef<str>) -> Op<bool> {
        match self.mgr.upsert_symlink(name.as_ref(), collection.as_ref()) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }

    /// v31 `StemmerManager::get_instance()`: the manager's stemming dictionaries.
    pub fn stemmer_manager(&self) -> StemmerManager<'_> {
        StemmerManager(self.mgr.stemming())
    }

    /// v31 `RateLimitManager::getInstance()` after `init(store)`: on its own store in the test's directory (the
    /// rules and bans of an earlier call load again, as after a restart).
    pub fn rate_limit_manager(&self) -> ts_engine::ratelimit::RateLimitManager {
        let store = Arc::new(
            ts_store::Store::open(&self.dir.join("ratelimit-db"), &ts_store::StoreOptions::default())
                .expect("rate limit store"),
        );
        ts_engine::ratelimit::RateLimitManager::open(store).expect("rate limit manager")
    }

    /// `collectionManager.getAuthManager()` (bootstrap key `auth_key`), on its own store in the test's directory:
    /// each call opens it again, keeping the keys created before.
    pub fn auth_manager(&self) -> ts_auth::AuthManager {
        let store = Arc::new(
            ts_store::Store::open(&self.dir.join("auth-db"), &ts_store::StoreOptions::default()).expect("auth store"),
        );
        ts_auth::AuthManager::open(store, "auth_key").expect("auth manager")
    }

    /// `CollectionManager::do_union(req_params, embedded_params_vec, searches, response, start_ts,
    /// remove_duplicates)`: the union's response (or its error) goes into `json_res`; only a timeout fails it.
    pub fn do_union(
        &self,
        req_params: &mut BTreeMap<String, String>,
        embedded: &[Value],
        searches: &Value,
        json_res: &mut Value,
        remove_duplicates: bool,
    ) -> Op<bool> {
        self.do_union_at(req_params, embedded, searches, json_res, 0i64, remove_duplicates)
    }

    /// `do_union` with v31's `start_ts` (microseconds since the epoch; 0: now): the searches' time budget runs from it.
    pub fn do_union_at<T: Into<i128>>(
        &self,
        req_params: &mut BTreeMap<String, String>,
        embedded: &[Value],
        searches: &Value,
        json_res: &mut Value,
        start_us: T,
        remove_duplicates: bool,
    ) -> Op<bool> {
        let start_us: i128 = start_us.into();
        let now_us = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros() as i128)
            .unwrap_or(0);
        let begin = if start_us == 0 {
            std::time::Instant::now()
        } else {
            let ago = std::time::Duration::from_micros((now_us - start_us).max(0) as u64);
            std::time::Instant::now().checked_sub(ago).unwrap_or_else(std::time::Instant::now)
        };
        let embedded: Vec<Map<String, Value>> =
            embedded.iter().map(|e| e.as_object().cloned().unwrap_or_default()).collect();
        let searches = searches.as_array().cloned().unwrap_or_default();
        match ts_engine::union::do_union_at(&self.mgr, req_params, &embedded, &searches, remove_duplicates, begin) {
            Ok((v, _)) => {
                *json_res = v;
                Op::ok_with(true)
            }
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `std::map<std::string, std::string>{…}`.
pub fn params(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// An argument C++ takes as `const std::string&`: a string, or a json string (converted implicitly).
pub trait IdArg {
    fn id(&self) -> String;
}

impl IdArg for &str {
    fn id(&self) -> String {
        self.to_string()
    }
}

impl IdArg for String {
    fn id(&self) -> String {
        self.clone()
    }
}

impl IdArg for &String {
    fn id(&self) -> String {
        self.to_string()
    }
}

impl IdArg for Value {
    fn id(&self) -> String {
        self.as_str().unwrap_or_else(|| panic!("a json used as a string is not one: {self}")).to_string()
    }
}

impl IdArg for &Value {
    fn id(&self) -> String {
        (*self).id()
    }
}

/// A collection (`Collection*`).
#[derive(Clone)]
pub struct Coll<'a> {
    pub c: Arc<Collection>,
    env: &'a Env,
}

impl Coll<'_> {
    /// `truncate_after_top_k(field, k)`: only the `k` documents with the highest `field` are kept.
    pub fn truncate_after_top_k(&self, field: impl AsRef<str>, k: usize) -> Op<bool> {
        self.c.truncate_after_top_k(field.as_ref(), k, &*self.env.mgr).map(|()| true).into()
    }

    /// `add(json)`: CREATE with `COERCE_OR_REJECT`.
    pub fn add(&self, doc: impl AsRef<str>) -> Op<Value> {
        self.add_with(doc, CREATE, "", dirty_values::COERCE_OR_REJECT)
    }

    /// `add(json, operation, id, dirty_values)`.
    pub fn add_with(&self, doc: impl AsRef<str>, operation: &str, id: &str, dirty: &str) -> Op<Value> {
        let mut lines = vec![doc.as_ref().to_string()];
        let opts = ImportOptions {
            operation: IndexOperation::parse(operation),
            dirty_values: dirty.to_string(),
            return_doc: false,
            return_id: false,
            remote: Default::default(),
        };
        let (_, single) = self.c.add_many(&mut lines, id, &opts, &*self.env.mgr);
        let r: Value = serde_json::from_str(&lines[0]).unwrap_or(Value::Null);
        if r["success"] == json!(true) {
            Op::ok_with(single.map(Value::Object).unwrap_or(Value::Null))
        } else {
            Op::err(r["code"].as_u64().unwrap_or(400) as u32, r["error"].as_str().unwrap_or("").to_string())
        }
    }

    /// `alter(schema_changes)`: the payload comes back as v31 leaves it (drops first, credentials hidden).
    pub fn alter(&self, mut changes: impl std::borrow::BorrowMut<Value>) -> Op<bool> {
        self.env.mgr.alter_collection(&self.c.name(), changes.borrow_mut()).map(|()| true).into()
    }

    /// `filter::parse_filter_query(filter, get_schema(), store, doc_id_prefix, root)`: the tree's root.
    pub fn parse_filter_query(&self, filter: &str) -> Op<ts_query::filter::FilterNode> {
        match self.c.parse_filter(filter, &*self.env.mgr, true) {
            Ok(Some(node)) => Op::ok_with(node),
            Ok(None) => Op::err(400, "empty filter".to_string()),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }

    /// `parse_facet(facet_field, facets)`: adds the facets of one `facet_by` expression.
    pub fn parse_facet(&self, facet_field: impl AsRef<str>, facets: &mut Vec<Facet>) -> Op<bool> {
        match ts_engine::facets::parse_facet(&self.c.state(), facet_field.as_ref(), facets, &*self.env.mgr) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }

    /// The documents `filter` matches (a filter iterator run to the end), by id.
    pub fn filter_ids(&self, filter: &str) -> Vec<String> {
        let ids = self.c.filter_ids(filter, &*self.env.mgr, true).unwrap_or_else(|e| panic!("{}", e.message));
        let st = self.c.state();
        let mut out: Vec<String> = ids
            .iter()
            .filter_map(|s| self.c.search_document(&st, s))
            .filter_map(|d| d.get("id").and_then(Value::as_str).map(str::to_string))
            .collect();
        out.sort();
        out
    }

    /// `get_schema()`: the search schema's fields.
    pub fn get_schema(&self) -> FieldMap {
        FieldMap(self.c.state().search_fields.clone())
    }

    /// `get_fields()`: the schema's fields in order (`.*` and patterns included).
    pub fn get_fields(&self) -> FieldMap {
        FieldMap(self.c.schema().fields)
    }

    /// `get_nested_fields()`.
    pub fn get_nested_fields(&self) -> FieldMap {
        FieldMap(self.c.state().nested_fields.clone())
    }

    /// `get_document_from_store(seq_id, doc, raw_doc)`.
    pub fn get_document_from_store(&self, seq_id: u32, doc: &mut Value, raw: bool) -> Op<bool> {
        match self.c.document_from_store(&self.c.state(), seq_id, raw) {
            Ok(m) => {
                *doc = Value::Object(m);
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `get_embedding_fields()`: the fields with `embed`.
    /// `get_embedding_fields()`: the fields with `embed.from`, by name.
    pub fn get_embedding_fields(&self) -> FieldMap {
        let st = self.c.state();
        FieldMap(st.search_fields.iter().filter(|f| st.embedding_fields.contains(&f.name)).cloned().collect())
    }

    /// `get_alter_schema_status()`.
    pub fn get_alter_schema_status(&self) -> Op<Value> {
        self.c.get_alter_schema_status().into()
    }

    pub fn get_fallback_field_type(&self) -> String {
        self.c.state().schema.fallback_field_type.clone()
    }

    pub fn get_default_sorting_field(&self) -> String {
        self.c.state().schema.default_sorting_field.clone()
    }

    /// `get_sort_fields()`: the fields with a sort index.
    /// `get_sort_fields()`: the sortable fields in v31's `search_schema` (`tsl::htrie_map`) order.
    pub fn get_sort_fields(&self) -> FieldMap {
        let mut m = ts_engine::htrie::HtrieMap::new();
        for f in self.c.state().search_fields.iter().cloned() {
            m.insert_or_assign(&f.name.clone(), f);
        }
        FieldMap(m.iter().into_iter().map(|(_, f)| f.clone()).filter(|f| f.sort).collect())
    }

    /// `get_dynamic_fields()`: the dynamic (pattern) fields, by name.
    pub fn get_dynamic_fields(&self) -> FieldMap {
        FieldMap(self.c.state().dynamic_fields.iter().map(|(f, _)| f.clone()).collect())
    }

    /// `parse_search_query(query, q_include_tokens, q_unstemmed_tokens, q_exclude_tokens, q_phrases, locale,
    /// already_segmented, stopwords_set, stemmer, most_weighted_field_symbols_to_index, …_token_separators)`.
    /// Tokens are appended as v31's `process_tokens` does; `*` and an empty query replace them. The engine has
    /// no stemmer yet: `stemmer` is always `nullptr` (`None`) and `q_unstemmed_tokens` is left alone.
    #[allow(clippy::too_many_arguments)]
    pub fn parse_search_query(
        &self,
        query: &str,
        include: &mut Vec<String>,
        _unstemmed: &mut Vec<String>,
        exclude: &mut Vec<Vec<String>>,
        phrases: &mut Vec<Vec<String>>,
        locale: &str,
        already_segmented: bool,
        stopwords_set: &str,
        _stemmer: Option<()>,
        symbols: &[char],
        separators: &[char],
    ) {
        let p = self.c.parse_search_query(
            query,
            locale,
            already_segmented,
            stopwords_set,
            symbols,
            separators,
            &*self.env.mgr,
        );
        if query == "*" || query.is_empty() {
            *include = p.include;
            exclude.clear();
        } else {
            include.extend(p.include);
            exclude.extend(p.exclude);
            phrases.extend(p.phrases);
        }
    }

    /// `update_matching_filter(filter_query, json_str, req_dirty_values, validate_field_names, batch_size)`.
    pub fn update_matching_filter(
        &self,
        filter: impl AsRef<str>,
        json: impl AsRef<str>,
        dirty: impl AsRef<str>,
        validate_field_names: bool,
        batch_size: usize,
    ) -> Op<Value> {
        self.c
            .update_matching_filter(
                filter.as_ref(),
                json.as_ref(),
                dirty.as_ref(),
                validate_field_names,
                batch_size,
                &*self.env.mgr,
            )
            .into()
    }

    /// `add_many(json_lines, document, operation, id, dirty_values, return_doc, return_id)`: the result lines
    /// replace `json_lines`, `document` gets the single document of the last batch; returns the summary.
    pub fn add_many(&self, lines: &mut [String], document: &mut Value, rest: Vec<Arg>) -> Value {
        let arg = |i: usize| rest.get(i).cloned();
        let opts = ImportOptions {
            operation: IndexOperation::parse(&arg(0).map(|a| a.string()).unwrap_or_else(|| CREATE.to_string())),
            dirty_values: arg(2).map(|a| a.string()).unwrap_or_else(|| dirty_values::COERCE_OR_REJECT.to_string()),
            return_doc: arg(3).is_some_and(|a| a.bool()),
            return_id: arg(4).is_some_and(|a| a.bool()),
            remote: Default::default(),
        };
        let id = arg(1).map(|a| a.string()).unwrap_or_default();
        let (n, single) = self.c.add_many(lines, &id, &opts, &*self.env.mgr);
        if let Some(d) = single {
            *document = Value::Object(d);
        }
        json!({"success": n == lines.len(), "num_imported": n})
    }

    /// `get(id)`: `id` as C++ converts it to `std::string` (a json string too).
    pub fn get(&self, id: impl IdArg) -> Op<Value> {
        let id = id.id();
        let r: Op<Map<String, Value>> = self.c.get(&id).into();
        match r.ok() {
            true => Op::ok_with(Value::Object(r.get())),
            false => Op::err(r.code(), r.error()),
        }
    }

    pub fn remove(&self, id: impl AsRef<str>) -> Op<String> {
        self.c.remove(id.as_ref(), &*self.env.mgr).into()
    }

    /// `remove_if_found(seq_id)`: true when the document was there.
    pub fn remove_if_found<T: TryInto<u32>>(&self, seq_id: T) -> Op<bool> {
        let seq_id: u32 = seq_id.try_into().unwrap_or(u32::MAX);
        self.c.remove_if_found_many(&[seq_id], true, &*self.env.mgr).map(|r| !r.is_empty()).into()
    }

    pub fn get_num_documents(&self) -> u64 {
        self.c.num_documents()
    }

    pub fn get_name(&self) -> String {
        self.c.name()
    }

    pub fn get_summary_json(&self) -> Value {
        self.c.summary_json()
    }

    /// `parse_dirty_values_option(option)`: the name of the mode it resolves to.
    pub fn parse_dirty_values_option(&self, option: impl AsRef<str>) -> &'static str {
        let auto = self.c.state().has_auto_fields();
        match ts_engine::DirtyValues::parse(option.as_ref(), auto) {
            ts_engine::DirtyValues::Reject => DIRTY_VALUES::REJECT,
            ts_engine::DirtyValues::Drop => DIRTY_VALUES::DROP,
            ts_engine::DirtyValues::CoerceOrReject => DIRTY_VALUES::COERCE_OR_REJECT,
            ts_engine::DirtyValues::CoerceOrDrop => DIRTY_VALUES::COERCE_OR_DROP,
        }
    }

    /// `doc_id_to_seq_id(id)`: 404 "Not found." when there is no such document.
    pub fn doc_id_to_seq_id(&self, id: impl AsRef<str>) -> Op<u32> {
        match self.c.doc_id_to_seq_id(id.as_ref()) {
            Ok(Some(s)) => Op::ok_with(s),
            Ok(None) => Op::err(404, "Not found."),
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `remove_if_found_many(seq_ids, remove_from_store)`: how many documents were removed.
    pub fn remove_if_found_many<T: Copy + TryInto<u32>>(&self, seq_ids: &[T], remove_from_store: bool) -> Op<usize> {
        let ids: Vec<u32> = seq_ids.iter().map(|x| (*x).try_into().unwrap_or(u32::MAX)).collect();
        self.c.remove_if_found_many(&ids, remove_from_store, &*self.env.mgr).map(|r| r.len()).into()
    }

    /// `remove_if_found_many(seq_ids, remove_from_store, &removed_docs)`: also the removed documents.
    pub fn remove_if_found_many_into<T: Copy + TryInto<u32>>(
        &self,
        seq_ids: &[T],
        remove_from_store: bool,
        removed: &mut Vec<Value>,
    ) -> Op<usize> {
        let ids: Vec<u32> = seq_ids.iter().map(|x| (*x).try_into().unwrap_or(u32::MAX)).collect();
        removed.clear();
        match self.c.remove_if_found_many(&ids, remove_from_store, &*self.env.mgr) {
            Ok(r) => {
                let n = r.len();
                removed.extend(r.into_iter().map(Value::Object));
                Op::ok_with(n)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `get_filter_ids_with_lock(filter_query, filter_result, should_timeout, validate_field_names)`.
    pub fn get_filter_ids_with_lock_opts(
        &self,
        filter_query: impl AsRef<str>,
        out: &mut FilterResult,
        _should_timeout: bool,
        validate_field_names: bool,
    ) -> Op<bool> {
        match self.c.filter(filter_query.as_ref(), &*self.env.mgr, validate_field_names) {
            Ok(r) => {
                out.inner = r.unwrap_or_default();
                out.docs = out.inner.ids.iter().collect();
                out.count = out.docs.len();
                out.coll_to_references = RefsArray(None);
                if filter_query.as_ref().contains('$')
                    && let Ok(fo) = self.c.filter_out(filter_query.as_ref(), &*self.env.mgr, validate_field_names)
                {
                    out.coll_to_references = refs_array(&out.docs, &fo.refs);
                }
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `get_filter_ids_with_lock(filter_query, filter_result)`.
    pub fn get_filter_ids_with_lock(&self, filter_query: impl AsRef<str>, out: &mut FilterResult) -> Op<bool> {
        self.get_filter_ids_with_lock_opts(filter_query, out, false, true)
    }

    /// `remove_all_docs()`.
    pub fn remove_all_docs(&self) -> Op<u64> {
        Op::ok_with(self.c.remove_all_docs(&*self.env.mgr) as u64)
    }

    /// `_get_index()`: what the C++ tests read of the index.
    pub fn _get_index(&self) -> IndexView {
        IndexView { c: self.c.clone() }
    }

    /// `search(collection_search_args_t&)`.
    pub fn run(&self, s: Search) -> Op<Value> {
        ts_engine::search::search(&self.c, &s.args, &*self.env.mgr).map(Value::Object).into()
    }

    /// `collection_search_args_t::init(params, get_num_documents(), "", now, args)` then `search(args)`.
    pub fn search_params(&self, params: &BTreeMap<String, String>) -> Op<Value> {
        let ctx = ts_query::params::InitContext {
            stopwords_set: String::new(),
            start_ts: now_us(),
            enable_lazy_filter: false,
        };
        match ts_query::params::parse_search_params(params, self.c.num_documents() as u32, &ctx) {
            Ok(args) => ts_engine::search::search(&self.c, &args, &*self.env.mgr).map(Value::Object).into(),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }
}

/// The part of `Index` the C++ tests inspect.
pub struct IndexView {
    c: Arc<Collection>,
}

/// One field of `_get_search_index()`: `size` is the number of distinct terms (the ART's size).
#[derive(Debug, Clone, Copy)]
pub struct TermsInfo {
    pub size: usize,
}

/// `art_size(tree)`.
pub fn art_size(t: TermsInfo) -> usize {
    t.size
}

/// One field of `_get_numerical_index()`.
#[derive(Debug, Clone, Copy)]
pub struct NumInfo(usize);

impl NumInfo {
    pub fn size(&self) -> usize {
        self.0
    }
}

pub struct NumericalIndex(BTreeMap<String, NumInfo>);

static NO_NUMS: NumInfo = NumInfo(0);

impl NumericalIndex {
    /// `size()`: the numeric fields indexed.
    pub fn size(&self) -> usize {
        self.0.len()
    }
    /// `count(field)`.
    pub fn count(&self, field: &str) -> usize {
        usize::from(self.0.contains_key(field))
    }
}

impl std::ops::Index<&str> for NumericalIndex {
    type Output = NumInfo;
    fn index(&self, field: &str) -> &NumInfo {
        self.0.get(field).unwrap_or(&NO_NUMS)
    }
}

/// `size()` on vectors and strings.
pub trait Size {
    fn size(&self) -> usize;
}

impl<T> Size for Vec<T> {
    fn size(&self) -> usize {
        self.len()
    }
}

impl<T> Size for BTreeSet<T> {
    fn size(&self) -> usize {
        self.len()
    }
}

impl<K, V> Size for BTreeMap<K, V> {
    fn size(&self) -> usize {
        self.len()
    }
}

impl Size for String {
    fn size(&self) -> usize {
        self.len()
    }
}

impl Size for &str {
    fn size(&self) -> usize {
        self.len()
    }
}

/// v31 `facet`.
pub use ts_engine::facets::Facet;

pub struct SearchIndex(BTreeMap<String, TermsInfo>);

static NO_TERMS: TermsInfo = TermsInfo { size: 0 };

impl std::ops::Index<&str> for SearchIndex {
    type Output = TermsInfo;
    fn index(&self, field: &str) -> &TermsInfo {
        self.0.get(field).unwrap_or(&NO_TERMS)
    }
}

impl SearchIndex {
    pub fn count(&self, field: &str) -> usize {
        usize::from(self.0.contains_key(field))
    }
    /// The number of fields with a term dictionary.
    pub fn size(&self) -> usize {
        self.0.len()
    }
}

/// `tsl::htrie_map<char, field>` of `get_schema()`: lookups by name.
pub trait SchemaOps {
    fn count(&self, name: &str) -> usize;
    fn at(&self, name: &str) -> ts_schema::Field;
}

impl SchemaOps for Vec<ts_schema::Field> {
    fn count(&self, name: &str) -> usize {
        usize::from(self.iter().any(|f| f.name == name))
    }
    fn at(&self, name: &str) -> ts_schema::Field {
        self.iter().find(|f| f.name == name).cloned().unwrap_or_else(|| panic!("no field `{name}`"))
    }
}

/// `_get_facet_index()`: what a facet value's entry holds.
pub struct FacetIndexView {
    c: Arc<Collection>,
}

impl FacetIndexView {
    /// `facet_val_num_ids(field, value)`: the documents holding the value.
    pub fn facet_val_num_ids(&self, field: &str, value: &str) -> usize {
        let ix = self.c.index();
        let Some(ff) = ix.facets.get(field) else { return 0 };
        ix.seq_ids.iter().filter(|s| ff.doc_values(*s).iter().any(|v| ff.value(*v) == value)).count()
    }

    /// `facet_node_count(field, value)`: the value's node in the count list (1 while a document holds it).
    pub fn facet_node_count(&self, field: &str, value: &str) -> usize {
        usize::from(self.facet_val_num_ids(field, value) > 0)
    }
}

impl IndexView {
    /// `num_seq_ids()`: the documents indexed.
    pub fn num_seq_ids(&self) -> usize {
        self.c.index().seq_ids.len() as usize
    }

    /// `_get_vector_index()`: the vector fields' indexes, by name.
    pub fn _get_vector_index(&self) -> std::collections::BTreeMap<String, usize> {
        self.c.index().vectors.iter().map(|(k, v)| (k.clone(), v.len())).collect()
    }

    /// `_get_facet_index()`.
    pub fn _get_facet_index(&self) -> FacetIndexView {
        FacetIndexView { c: self.c.clone() }
    }

    /// `_get_search_index()`: the string fields' term dictionaries.
    /// `_get_numerical_index()`: the numeric fields' value maps (`size()` = distinct values).
    pub fn _get_numerical_index(&self) -> NumericalIndex {
        let ix = self.c.index();
        // v31 keeps the geopoints' cells in `geo_range_index`, apart.
        NumericalIndex(
            ix.num
                .iter()
                .filter(|(k, _)| !k.ends_with(ts_index::geo::CELLS_SUFFIX))
                .map(|(k, n)| (k.clone(), NumInfo(n.len())))
                .collect(),
        )
    }

    pub fn _get_search_index(&self) -> SearchIndex {
        let ix = self.c.index();
        SearchIndex(ix.text.iter().map(|(k, t)| (k.clone(), TermsInfo { size: t.num_terms() })).collect())
    }
}

/// The ids of the hits, in order.
pub fn hit_ids(results: &Value) -> Vec<String> {
    results["hits"]
        .as_array()
        .map(|a| a.iter().map(|h| h["document"]["id"].as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------
// Synonym sets.

pub use ts_engine::synonyms::SynonymIndex;

impl OpValue for Arc<SynonymIndex> {}

/// v31 `synonym_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct synonym_t {
    pub id: String,
    pub raw_root: String,
    pub root: Vec<String>,
    pub raw_synonyms: Vec<String>,
    pub synonyms: Vec<Vec<String>>,
    pub locale: String,
    pub symbols: Vec<u8>,
}

impl From<ts_engine::synonyms::Synonym> for synonym_t {
    fn from(s: ts_engine::synonyms::Synonym) -> Self {
        Self {
            id: s.id,
            raw_root: s.raw_root,
            root: s.root,
            raw_synonyms: s.raw_synonyms,
            synonyms: s.synonyms,
            locale: s.locale,
            symbols: s.symbols,
        }
    }
}

impl synonym_t {
    fn engine(&self) -> ts_engine::synonyms::Synonym {
        ts_engine::synonyms::Synonym {
            id: self.id.clone(),
            raw_root: self.raw_root.clone(),
            root: self.root.clone(),
            raw_synonyms: self.raw_synonyms.clone(),
            synonyms: self.synonyms.clone(),
            locale: self.locale.clone(),
            symbols: self.symbols.clone(),
        }
    }

    /// `synonym_t::parse(json, syn)`.
    pub fn parse(j: &Value, syn: &mut synonym_t) -> Op<bool> {
        match ts_engine::synonyms::Synonym::parse(j) {
            Ok(s) => {
                *syn = s.into();
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    pub fn to_view_json(&self) -> Value {
        self.engine().to_view_json()
    }
}

/// `SynonymIndex`'s methods under v31's names.
pub trait SynonymIndexOps {
    fn add_synonym(&self, syn: impl std::borrow::Borrow<synonym_t>, write_to_store: bool) -> Op<bool>;
    fn remove_synonym(&self, id: &str) -> Op<bool>;
    fn get_synonym(&self, id: &str, syn: &mut synonym_t) -> bool;
    /// `synonym_reduction(tokens, locale, results, synonym_prefix, synonym_num_typos)`.
    fn synonym_reduction(
        &self,
        tokens: impl Into<Arg>,
        locale: &str,
        results: &mut Vec<Vec<String>>,
        prefix: bool,
        num_typos: u32,
    );
}

impl SynonymIndexOps for SynonymIndex {
    fn add_synonym(&self, syn: impl std::borrow::Borrow<synonym_t>, write_to_store: bool) -> Op<bool> {
        self.add(syn.borrow().engine(), write_to_store).map(|()| true).into()
    }
    fn remove_synonym(&self, id: &str) -> Op<bool> {
        self.remove(id).map(|()| true).into()
    }
    fn get_synonym(&self, id: &str, syn: &mut synonym_t) -> bool {
        match self.get(id) {
            Some(s) => {
                *syn = s.into();
                true
            }
            None => false,
        }
    }
    fn synonym_reduction(
        &self,
        tokens: impl Into<Arg>,
        locale: &str,
        results: &mut Vec<Vec<String>>,
        prefix: bool,
        num_typos: u32,
    ) {
        self.reduction(&tokens.into().strings(), locale, prefix, num_typos, results);
    }
}

impl SynonymIndexOps for Arc<SynonymIndex> {
    fn add_synonym(&self, syn: impl std::borrow::Borrow<synonym_t>, write_to_store: bool) -> Op<bool> {
        (**self).add_synonym(syn, write_to_store)
    }
    fn remove_synonym(&self, id: &str) -> Op<bool> {
        (**self).remove_synonym(id)
    }
    fn get_synonym(&self, id: &str, syn: &mut synonym_t) -> bool {
        (**self).get_synonym(id, syn)
    }
    fn synonym_reduction(
        &self,
        tokens: impl Into<Arg>,
        locale: &str,
        results: &mut Vec<Vec<String>>,
        prefix: bool,
        num_typos: u32,
    ) {
        (**self).synonym_reduction(tokens, locale, results, prefix, num_typos)
    }
}

/// `SynonymIndexManager::get_instance()` of a test's manager.
pub struct SynonymIndexManager<'a> {
    env: &'a Env,
}

impl Env {
    /// The synonym sets of this test's server.
    pub fn synonym_manager(&self) -> SynonymIndexManager<'_> {
        SynonymIndexManager { env: self }
    }

    /// `SynonymIndex(store, name)`: a set over this test's store.
    pub fn synonym_index(&self, name: &str) -> SynonymIndex {
        SynonymIndex::new(name, Some(self.mgr.store().clone()))
    }
}

impl SynonymIndexManager<'_> {
    fn sets(&self) -> &ts_engine::synonyms::SynonymSets {
        self.env.mgr.synonym_sets()
    }
    pub fn init_store<T>(&self, _store: T) {}
    pub fn dispose(&self) {}
    pub fn add_synonym_index(&self, name: &str, index: SynonymIndex) -> Op<Arc<SynonymIndex>> {
        self.sets().add_index(name, index, true).into()
    }
    pub fn add_empty_synonym_index(&self, name: &str) -> Op<Arc<SynonymIndex>> {
        self.sets().add_index(name, self.env.synonym_index(name), true).into()
    }
    pub fn get_synonym_index(&self, name: &str) -> Op<Arc<SynonymIndex>> {
        self.sets().get(name).into()
    }
    pub fn remove_synonym_index(&self, name: &str) -> Op<bool> {
        self.sets().remove_index(name).map(|()| true).into()
    }
    pub fn get_all_synonym_indices_json(&self) -> Value {
        self.sets().all_json()
    }
    pub fn validate_synonym_index(&self, payload: impl std::borrow::Borrow<Value>) -> Op<bool> {
        ts_engine::synonyms::SynonymSets::validate(payload.borrow()).map(|()| true).into()
    }
    pub fn upsert_synonym_set(&self, name: &str, items: impl std::borrow::Borrow<Value>) -> Op<Value> {
        self.sets().upsert_set(name, items.borrow()).into()
    }
    pub fn list_synonym_items(&self, name: &str, limit: u32, offset: u32) -> Op<Value> {
        self.sets().list_items(name, limit, offset).into()
    }
    pub fn get_synonym_item(&self, name: &str, id: &str) -> Op<Value> {
        self.sets().get_item(name, id).into()
    }
    pub fn upsert_synonym_item(&self, name: &str, rule: impl std::borrow::Borrow<Value>) -> Op<bool> {
        self.sets().upsert_item(name, rule.borrow()).map(|()| true).into()
    }
    pub fn delete_synonym_item(&self, name: &str, id: &str) -> Op<bool> {
        self.sets().delete_item(name, id).map(|()| true).into()
    }
}

impl Coll<'_> {
    /// `set_synonym_sets(names)` (collection.cpp:10174).
    pub fn set_synonym_sets(&self, names: impl Into<Arg>) -> Op<bool> {
        let names = names.into().strings();
        for n in &names {
            if n.is_empty() {
                return Op::err(400, "Synonym set name cannot be empty.");
            }
            if !self.env.mgr.synonym_sets().exists(n) {
                return Op::err(400, format!("Synonym set not found: {n}"));
            }
        }
        self.c.set_synonym_sets(names);
        Op::ok_with(true)
    }

    /// `synonym_reduction(tokens, locale, results, synonym_prefix = false, synonym_num_typos = 0, synonym_sets = {})`.
    pub fn synonym_reduction(&self, tokens: impl Into<Arg>, locale: &str, results: &mut Vec<Vec<String>>) {
        self.synonym_reduction_with(tokens, locale, results, false, 0, EMPTY);
    }

    pub fn synonym_reduction_with(
        &self,
        tokens: impl Into<Arg>,
        locale: &str,
        results: &mut Vec<Vec<String>>,
        prefix: bool,
        num_typos: u32,
        sets: impl Into<Arg>,
    ) {
        let tokens = tokens.into().strings();
        let params = sets.into().strings();
        for name in ts_engine::search::merged_synonym_sets(&self.c.schema().synonym_sets, &params) {
            if let Ok(set) = self.env.mgr.synonym_sets().get(&name) {
                set.reduction(&tokens, locale, prefix, num_typos, results);
            }
        }
    }
}

/// v31 `synonym_node_t`.
#[derive(Debug, Default)]
pub struct synonym_node_t(ts_engine::synonyms::SynonymNode);

/// A node `get_matching_children` returns (its `token`).
pub struct SynonymNodeView {
    pub token: String,
}

impl synonym_node_t {
    pub fn add(&mut self, syn: &synonym_t) -> Op<bool> {
        self.0.add(&syn.engine());
        Op::ok_with(true)
    }
    pub fn get_matching_children(&self, token: &str, num_typos: u32, prefix: bool) -> Vec<SynonymNodeView> {
        self.0.matching_children(token, num_typos, prefix).into_iter().map(|token| SynonymNodeView { token }).collect()
    }
}

/// `ASSERT_FLOAT_EQ` on a float a model computed: within 1e-6, as the last float bits of ONNX Runtime's kernels
/// differ between CPUs (v31's own test pins its x86 build's floats).
pub fn assert_model_float(expected: impl AsF64, actual: impl AsF64) {
    assert_near(expected, actual, 1e-6);
}

/// `EmbedderManager::get_instance()` of a test's server.
pub struct EmbedderManagerView<'a> {
    env: &'a Env,
}

/// `TextEmbedder` of `get_text_embedder`.
pub struct TextEmbedderView(ts_engine::embedders::Embedder);

impl OpValue for TextEmbedderView {}

impl Clone for TextEmbedderView {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// `embedding_res_t`: the vector of `embed_query`.
#[derive(Debug, Clone, Default)]
pub struct EmbeddingRes {
    pub embedding: Vec<f32>,
    pub success: bool,
}

impl Env {
    pub fn embedder_manager(&self) -> EmbedderManagerView<'_> {
        EmbedderManagerView { env: self }
    }
}

impl EmbedderManagerView<'_> {
    /// `get_text_embedder(model_config)`.
    pub fn get_text_embedder(&self, model_config: impl std::borrow::Borrow<Value>) -> Op<TextEmbedderView> {
        self.get_text_embedder_dims(model_config, 0)
    }

    /// `get_text_embedder(model_config, num_dims)`.
    pub fn get_text_embedder_dims(
        &self,
        model_config: impl std::borrow::Borrow<Value>,
        num_dims: usize,
    ) -> Op<TextEmbedderView> {
        match self.env.mgr.embedders().text_embedder(model_config.borrow(), num_dims, &self.env.mgr.proxy()) {
            Ok(e) => Op::ok_with(TextEmbedderView(e)),
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `validate_and_init_remote_model(model_config, num_dims)`.
    pub fn validate_and_init_remote_model(
        &self,
        model_config: impl std::borrow::Borrow<Value>,
        num_dims: usize,
    ) -> Op<bool> {
        api_op(
            self.env.mgr.embedders().init_model(model_config.borrow(), num_dims, &self.env.mgr.proxy()).map(|_| true),
        )
    }
}

/// v31 `OpenAIEmbedder`, `AzureEmbedder`, `GoogleEmbedder`, `GCPEmbedder`, `RemoteEmbedder`: their model keys.
pub struct OpenAIEmbedder;
pub type AzureEmbedder = OpenAIEmbedder;
pub type GoogleEmbedder = OpenAIEmbedder;
pub type GCPEmbedder = OpenAIEmbedder;
pub type RemoteEmbedder = OpenAIEmbedder;

impl OpenAIEmbedder {
    /// `OpenAIEmbedder(openai_model_path, api_key, num_dims, has_custom_dims, model_config)`.
    pub fn new(
        _model_path: &str,
        _api_key: &str,
        _num_dims: usize,
        _has_custom_dims: bool,
        _model_config: &str,
    ) -> Self {
        OpenAIEmbedder
    }

    /// `get_error_json(req_body, res_code, res_body)` (a config without `url`: OpenAI's own endpoint).
    pub fn get_error_json(&self, req_body: impl std::borrow::Borrow<Value>, res_code: u16, res_body: &str) -> Value {
        ts_engine::remote_embed::RemoteEmbedder::openai_error(
            "https://api.openai.com/v1/embeddings",
            req_body.borrow(),
            res_code,
            res_body,
        )
    }

    pub fn get_model_key(model_config: impl std::borrow::Borrow<Value>, num_dims: usize) -> String {
        ts_engine::remote_embed::model_key(model_config.borrow(), num_dims)
    }
}

impl TextEmbedderView {
    pub fn is_remote(&self) -> bool {
        self.0.is_remote()
    }

    pub fn get_num_dim(&self) -> usize {
        self.0.num_dim()
    }

    /// `embed_query(text)`.
    pub fn embed_query(&self, text: &str) -> EmbeddingRes {
        match self.0.embed_query(text, 5000, 2) {
            Ok(v) => EmbeddingRes { embedding: v, success: true },
            Err(_) => EmbeddingRes::default(),
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// Curation sets.

pub use ts_engine::curation::CurationIndex;

impl OpValue for Arc<CurationIndex> {}

/// v31 `curation_t`: the engine's curation under v31's names (`curation.rule.tags`, `curation.to_json()`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct curation_t(pub ts_engine::curation::Curation);

impl std::ops::Deref for curation_t {
    type Target = ts_engine::curation::Curation;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for curation_t {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl curation_t {
    pub const MATCH_EXACT: &'static str = ts_engine::curation::MATCH_EXACT;
    pub const MATCH_CONTAINS: &'static str = ts_engine::curation::MATCH_CONTAINS;

    /// `curation_t::parse(json, id, curation, locale, symbols_to_index, token_separators)`.
    pub fn parse_with(
        j: impl std::borrow::Borrow<Value>,
        id: &str,
        curation: &mut curation_t,
        locale: &str,
        symbols: impl Into<Arg>,
        separators: impl Into<Arg>,
    ) -> Op<bool> {
        let bytes = |a: Arg| -> Vec<u8> { a.strings().iter().flat_map(|s| s.bytes().take(1)).collect() };
        match ts_engine::curation::Curation::parse(
            j.borrow(),
            id,
            locale,
            &bytes(symbols.into()),
            &bytes(separators.into()),
        ) {
            Ok(c) => {
                curation.0 = c;
                Op::ok_with(true)
            }
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }

    /// `curation_t::parse(json, id, curation)`.
    pub fn parse(j: impl std::borrow::Borrow<Value>, id: &str, curation: &mut curation_t) -> Op<bool> {
        match ts_engine::curation::Curation::parse(j.borrow(), id, "", &[], &[]) {
            Ok(c) => {
                curation.0 = c;
                Op::ok_with(true)
            }
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }
}

/// `CurationIndexManager::get_instance()` of a test's server.
pub struct CurationIndexManager<'a> {
    env: &'a Env,
}

impl Env {
    /// The curation sets of this test's server.
    pub fn curation_manager(&self) -> CurationIndexManager<'_> {
        CurationIndexManager { env: self }
    }

    /// `CurationIndex(store, name)`: a set over this test's store.
    pub fn curation_index(&self, name: &str) -> CurationIndex {
        CurationIndex::new(name, Some(self.mgr.store().clone()))
    }
}

impl CurationIndexManager<'_> {
    fn sets(&self) -> &ts_engine::curation::CurationSets {
        self.env.mgr.curation_sets()
    }
    pub fn init_store<T>(&self, _store: T) {}
    pub fn dispose(&self) {}
    pub fn add_curation_index(&self, name: &str, index: CurationIndex) -> Op<Arc<CurationIndex>> {
        self.sets().add_index(name, index, true).into()
    }
    pub fn get_curation_index(&self, name: &str) -> Op<Arc<CurationIndex>> {
        self.sets().get(name).into()
    }
    pub fn remove_curation_index(&self, name: &str) -> Op<bool> {
        self.sets().remove_index(name).map(|()| true).into()
    }
    pub fn get_all_curation_indices_json(&self) -> Value {
        self.sets().all_json()
    }
    pub fn validate_curation_index(payload: impl std::borrow::Borrow<Value>) -> Op<bool> {
        ts_engine::curation::CurationSets::validate(payload.borrow()).map(|()| true).into()
    }
    pub fn upsert_curation_set(&self, name: &str, items: impl std::borrow::Borrow<Value>) -> Op<Value> {
        self.sets().upsert_set(name, items.borrow()).into()
    }
    pub fn list_curation_items(&self, name: &str, limit: u32, offset: u32) -> Op<Value> {
        self.sets().list_items(name, limit, offset).into()
    }
    pub fn get_curation_item(&self, name: &str, id: &str) -> Op<Value> {
        self.sets().get_item(name, id).into()
    }
    pub fn upsert_curation_item(&self, name: &str, rule: impl std::borrow::Borrow<Value>) -> Op<bool> {
        self.sets().upsert_item(name, rule.borrow()).map(|()| true).into()
    }
    pub fn delete_curation_item(&self, name: &str, id: &str) -> Op<bool> {
        self.sets().delete_item(name, id).map(|()| true).into()
    }
}

impl Coll<'_> {
    /// `set_curation_sets(names)` (collection.cpp:10207).
    pub fn set_curation_sets(&self, names: impl Into<Arg>) -> Op<bool> {
        let names = names.into().strings();
        for n in &names {
            if n.is_empty() {
                return Op::err(400, "Curation set name cannot be empty.");
            }
            if !self.env.mgr.curation_sets().exists(n) {
                return Op::err(400, format!("Curation set not found: {n}"));
            }
        }
        self.c.set_curation_sets(names);
        Op::ok_with(true)
    }
}

/// `StopwordsManager::get_instance()` of a test's server.
pub struct StopwordsManager<'a> {
    env: &'a Env,
}

impl Env {
    pub fn stopwords_manager(&self) -> StopwordsManager<'_> {
        StopwordsManager { env: self }
    }
}

impl StopwordsManager<'_> {
    pub fn init<T>(&self, _store: T) {}
    /// `upsert_stopword(name, json)`.
    pub fn upsert_stopword(&self, name: &str, body: impl std::borrow::Borrow<Value>) -> Op<bool> {
        self.env.mgr.upsert_stopword_set(name, body.borrow()).map(|()| true).into()
    }
    pub fn delete_stopword(&self, name: &str) -> Op<bool> {
        self.env.mgr.delete_stopword_set(name).map(|()| true).into()
    }
    pub fn dispose(&self) {}
    /// `get_stopwords()`: every set by name.
    pub fn get_stopwords(&self) -> BTreeMap<String, ts_engine::stopwords::StopwordSet> {
        self.env.mgr.stopword_sets().into_iter().map(|s| (s.id.clone(), s)).collect()
    }
    /// `get_stopword(name, stopword_struct)`.
    pub fn get_stopword(&self, name: &str, out: &mut ts_engine::stopwords::StopwordSet) -> Op<bool> {
        match self.env.mgr.stopword_set(name) {
            Ok(s) => {
                *out = s;
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }
}

impl Env {
    /// `store->scan_fill(prefix_start, prefix_end, values)` with `prefix_end` = `prefix_start + "`"`: the values
    /// of the keys starting with `prefix`.
    pub fn store_scan_fill(&self, prefix: &str, values: &mut Vec<String>) {
        for kv in self.mgr.store().scan_prefix(prefix.as_bytes().to_vec()).flatten() {
            values.push(String::from_utf8_lossy(&kv.1).into_owned());
        }
    }
}

/// `art_leaf*` from `Index::get_token_leaf`: a token's posting list in a field.
pub struct TokenLeaf {
    ids: usize,
}

impl TokenLeaf {
    /// `posting_t::num_ids(leaf->values)`.
    pub fn num_ids(&self) -> usize {
        self.ids
    }
}

impl Coll<'_> {
    /// `_get_index()->get_token_leaf(field, token, len + 1)`: the token's posting list in `field`, if indexed.
    pub fn get_token_leaf(&self, field: &str, token: &str) -> Option<TokenLeaf> {
        let ix = self.c.index();
        ix.text.get(field)?.get(token).map(|p| TokenLeaf { ids: p.len() })
    }
}

/// `StringUtils::randstring(n)`: `n` random letters and digits.
pub fn randstring(n: usize) -> String {
    const CHRS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    static SEED: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut x = SEED.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed) ^ now_us();
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            CHRS[(x % CHRS.len() as u64) as usize] as char
        })
        .collect()
}

impl IndexView {
    /// How many distinct terms `field`'s postings hold (where v31 keeps a field's infix sets, the Rust index
    /// searches infixes over the field's term dictionary).
    pub fn num_terms(&self, field: &str) -> usize {
        self.c.index().text.get(field).map_or(0, |tf| tf.num_terms())
    }
}

impl IndexView {
    /// `_get_infix_index()`: the fields searched by infix (`infix: true`), each with its term count (v31 keeps
    /// separate infix sets per field; the Rust index searches the field's term dictionary).
    pub fn _get_infix_index(&self) -> std::collections::BTreeMap<String, usize> {
        let st = self.c.state();
        let ix = self.c.index();
        st.search_fields
            .iter()
            .filter(|f| f.infix && f.index)
            .map(|f| (f.name.clone(), ix.text.get(&f.name).map_or(0, |tf| tf.num_terms())))
            .collect()
    }
}

impl Env {
    /// `store->get(Collection::get_meta_key(name), json)`: the collection's meta record as stored.
    pub fn collection_meta(&self, name: &str) -> String {
        self.mgr
            .store()
            .get(ts_store::keys::meta_key(name))
            .ok()
            .flatten()
            .map(|v| String::from_utf8_lossy(&v).into_owned())
            .unwrap_or_default()
    }
}

impl Env {
    /// `field::json_fields_to_fields(enable_nested_fields, fields_json, fallback_field_type, fields)`.
    pub fn json_fields_to_fields(
        &self,
        enable_nested_fields: bool,
        fields_json: &mut Value,
        fallback_field_type: &mut String,
        fields: &mut Vec<ts_schema::Field>,
    ) -> Op<bool> {
        let Some(arr) = fields_json.as_array_mut() else { return Op::err(400, "Bad JSON.") };
        let ctx = self.mgr.schema_context();
        ts_schema::parse::json_fields_to_fields(enable_nested_fields, arr, fallback_field_type, fields, "", &ctx)
            .map(|()| true)
            .into()
    }
}

/// `StringUtils::hash_wy(s.c_str(), s.size())`.
pub fn hash_wy(s: &str) -> u64 {
    ts_engine::wyhash::hash_wy(s.as_bytes())
}

/// The `req_params` of `do_search`: a shared map is read, a `&mut` one also gets the prepared parameters back.
pub trait SearchParamsArg {
    fn get(&self) -> &BTreeMap<String, String>;
    fn put_back(&mut self, _prepared: &BTreeMap<String, String>) {}
}

impl SearchParamsArg for &BTreeMap<String, String> {
    fn get(&self) -> &BTreeMap<String, String> {
        self
    }
}

impl SearchParamsArg for &mut BTreeMap<String, String> {
    fn get(&self) -> &BTreeMap<String, String> {
        self
    }
    fn put_back(&mut self, prepared: &BTreeMap<String, String>) {
        **self = prepared.clone();
    }
}

/// v31 `StemmerManager` as the tests call it (its stemming dictionaries).
pub struct StemmerManager<'a>(&'a ts_engine::stemming::StemDictionaries);

impl StemmerManager<'_> {
    pub fn upsert_stemming_dictionary(&self, name: &str, lines: impl AsRef<[String]>) -> Op<bool> {
        match self.0.upsert(name, lines.as_ref()) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }
    pub fn get_stemming_dictionary(&self, name: &str, dictionary: &mut Value) -> bool {
        match self.0.get(name) {
            Some(d) => {
                *dictionary = serde_json::from_str(&d).expect("dictionary JSON");
                true
            }
            None => false,
        }
    }
    pub fn get_stemming_dictionaries(&self, dictionaries: &mut Value) {
        *dictionaries = self.0.list();
    }
    pub fn del_stemming_dictionary(&self, name: &str) -> Op<bool> {
        match self.0.delete(name) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(e.code as u32, e.message),
        }
    }
    pub fn delete_all_stemming_dictionaries(&self) {
        self.0.delete_all();
    }
}

/// v31 `filter_result_t`: the ids of a filter, and the references its joins matched.
#[derive(Debug, Clone, Default)]
pub struct FilterResult {
    pub count: usize,
    pub docs: Vec<u32>,
    pub inner: ts_engine::collection::FilterResult,
    /// Each document's references (a join filter), null without any.
    pub coll_to_references: RefsArray,
}

/// v31 `deletion_state_t`: the engine's deletion state and the collection it removes from.
#[derive(Default)]
pub struct DeletionShim {
    pub st: ts_engine::deletion::DeletionState,
    pub collection: Option<Arc<Collection>>,
}

impl DeletionShim {
    /// `deletion_state.collection = coll;`
    pub fn set_collection(&mut self, c: &Coll<'_>) {
        self.collection = Some(c.c.clone());
    }
}

impl std::ops::Deref for DeletionShim {
    type Target = ts_engine::deletion::DeletionState;
    fn deref(&self) -> &Self::Target {
        &self.st
    }
}

impl std::ops::DerefMut for DeletionShim {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.st
    }
}

/// v31 `stateful_remove_docs(&deletion_state, batch_size, done)`: true when a document was removed.
pub fn stateful_remove_docs(env: &Env, st: &mut DeletionShim, batch_size: usize, done: &mut bool) -> Op<bool> {
    let c = st.collection.clone().expect("deletion_state.collection");
    let before = st.st.num_removed;
    match ts_engine::deletion::stateful_remove_docs(&c, &mut st.st, batch_size, &*env.mgr) {
        Ok(d) => {
            *done = d;
            Op::ok_with(st.st.num_removed > before)
        }
        Err(e) => Op::err(u32::from(e.code), e.message),
    }
}

/// v31 `export_state_t`: the engine's export state, the filter it exports and the collection.
#[derive(Default)]
pub struct ExportShim {
    pub st: ts_engine::export::ExportState,
    pub filter_result: FilterResult,
    pub collection: Option<Arc<Collection>>,
    started: bool,
}

impl ExportShim {
    /// `export_state.collection = coll;`
    pub fn set_collection(&mut self, c: &Coll<'_>) {
        self.collection = Some(c.c.clone());
    }
}

impl std::ops::Deref for ExportShim {
    type Target = ts_engine::export::ExportState;
    fn deref(&self) -> &Self::Target {
        &self.st
    }
}

impl std::ops::DerefMut for ExportShim {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.st
    }
}

/// v31 `stateful_export_docs(&export_state, batch_size, done)`.
pub fn stateful_export_docs(env: &Env, st: &mut ExportShim, batch_size: usize, done: &mut bool) -> Op<bool> {
    if !st.started {
        st.started = true;
        st.st.ids = st.filter_result.docs.clone();
        st.st.refs = st.filter_result.inner.refs.clone();
    }
    let c = st.collection.clone().expect("export_state.collection");
    *done = ts_engine::export::stateful_export_docs(&*env.mgr, &c, &mut st.st, batch_size);
    Op::ok_with(true)
}

/// `std::string::back()`.
pub trait Back {
    fn back(&self) -> char;
}

impl Back for String {
    fn back(&self) -> char {
        self.chars().last().unwrap_or('\0')
    }
}

/// `api_key_t(value, description, actions, collections, expires_at[, autodelete, joins])`.
pub fn api_key_t<A: AsRef<[S]>, B: AsRef<[T]>, S: AsRef<str>, T: AsRef<str>>(
    value: impl AsRef<str>,
    description: impl AsRef<str>,
    actions: A,
    collections: B,
    expires_at: u64,
) -> ts_auth::ApiKey {
    let a = actions.as_ref().iter().map(|s| s.as_ref().to_string()).collect();
    let c = collections.as_ref().iter().map(|s| s.as_ref().to_string()).collect();
    ts_auth::ApiKey::new(value.as_ref(), description.as_ref(), a, c, expires_at)
}

/// `api_key_t(value, description, actions, collections, expires_at, autodelete, joins)`: a key with a join
/// policy.
pub fn api_key_t_joins<A: AsRef<[S]>, B: AsRef<[T]>, S: AsRef<str>, T: AsRef<str>>(
    value: impl AsRef<str>,
    description: impl AsRef<str>,
    actions: A,
    collections: B,
    expires_at: u64,
    _autodelete: bool,
    joins: impl std::borrow::Borrow<Value>,
) -> ts_auth::ApiKey {
    let mut k = api_key_t(value, description, actions, collections, expires_at);
    k.joins = joins.borrow().clone();
    k
}

/// `collection_key_t(collection, api_key)`.
pub fn collection_key_t(collection: impl AsRef<str>, api_key: impl AsRef<str>) -> ts_auth::CollectionKey {
    ts_auth::CollectionKey::new(collection.as_ref(), api_key.as_ref())
}

/// `collectionManager.getAuthManager()`: the test server's.
pub struct AuthShim(Arc<ts_server::state::AppState>);

impl AuthShim {
    pub fn create_key(&self, key: ts_auth::ApiKey) -> Op<Value> {
        self.0.auth.create_key(key).map(|k| k.to_json()).into()
    }

    /// `authenticate(action, collection_keys, params, embedded_params)`: the embedded parameters replaced
    /// by the authenticated ones.
    pub fn authenticate(
        &self,
        action: &str,
        keys: &[ts_auth::CollectionKey],
        _params: &mut BTreeMap<String, String>,
        embedded: &mut Vec<Value>,
    ) -> bool {
        let presets = self.0.manager.presets();
        match self.0.auth.authenticate(action, keys, &*presets) {
            Some(e) => {
                *embedded = e.into_iter().map(Value::Object).collect();
                true
            }
            None => false,
        }
    }
}

impl Env {
    pub fn getAuthManager(&self) -> AuthShim {
        AuthShim(self.server())
    }

    /// `collectionManager.upsert_preset(name, value)`.
    pub fn upsert_preset(&self, name: impl AsRef<str>, value: impl std::borrow::Borrow<Value>) -> Op<bool> {
        self.mgr.upsert_preset(name.as_ref(), value.borrow().clone()).map(|()| true).into()
    }
}

/// `x.find(k) != x.end()` on a map or a set of strings.
pub trait ContainsKeyOr {
    fn contains_key_or(&self, k: impl AsRef<str>) -> bool;
}

impl<V> ContainsKeyOr for BTreeMap<String, V> {
    fn contains_key_or(&self, k: impl AsRef<str>) -> bool {
        self.contains_key(k.as_ref())
    }
}

impl ContainsKeyOr for BTreeSet<String> {
    fn contains_key_or(&self, k: impl AsRef<str>) -> bool {
        self.contains(k.as_ref())
    }
}

impl AsRef<[char]> for EmptyList {
    fn as_ref(&self) -> &[char] {
        &[]
    }
}

/// `std::string::substr(pos, len)` (bytes).
pub trait Substr {
    fn substr(&self, pos: usize, len: usize) -> String;
}

impl Substr for String {
    fn substr(&self, pos: usize, len: usize) -> String {
        let b = self.as_bytes();
        let end = pos.saturating_add(len).min(b.len());
        String::from_utf8_lossy(&b[pos.min(b.len())..end]).into_owned()
    }
}

// ---------------------------------------------------------------------------------------------------
// Personalization models (v31 `PersonalizationModel`, `PersonalizationModelManager`).

/// v31's `test/resources/models.tar.gz` (the CI downloads `tyrec-1-models.tar.gz` there): `TS_V31_TYREC`,
/// else `tyrec-1-models.tar.gz` in `test_models_dir()`.
pub fn tyrec_archive_path() -> PathBuf {
    std::env::var("TS_V31_TYREC")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(test_models_dir()).join("tyrec-1-models.tar.gz"))
}

/// The fixtures' `get_onnx_model_archive()`: the bytes of the tyrec archive.
pub fn get_onnx_model_archive() -> Vec<u8> {
    let p = tyrec_archive_path();
    std::fs::read(&p)
        .unwrap_or_else(|e| panic!("the tyrec model archive is needed at {} (or TS_V31_TYREC): {e}", p.display()))
}

/// The personalization tests load ~180 MB of ONNX graphs each: one test at a time.
pub fn personalization_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

impl Env {
    /// `EmbedderManager::get_model_dir()`.
    pub fn get_model_dir(&self) -> String {
        self.mgr.model_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// v31 `PersonalizationModel`'s static functions, over a test's server.
pub struct PersonalizationModelStatics<'a>(pub &'a Env);

/// `PersonalizationModel::…` of `env`.
pub fn personalization_model(env: &Env) -> PersonalizationModelStatics<'_> {
    PersonalizationModelStatics(env)
}

fn api_op<T>(r: ts_schema::ApiResult<T>) -> Op<T> {
    match r {
        Ok(v) => Op::ok_with(v),
        Err(e) => Op::err(u32::from(e.code), e.message),
    }
}

impl PersonalizationModelStatics<'_> {
    fn models_dir(&self) -> PathBuf {
        self.0.mgr.model_dir().expect("models dir")
    }
    pub fn validate_model(&self, model: impl std::borrow::Borrow<Value>) -> Op<bool> {
        match ts_embed::personalization::validate_model(model.borrow()) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(400, e),
        }
    }
    pub fn get_model_subdir(&self, id: impl AsRef<str>) -> String {
        ts_engine::personalization::model_subdir(&self.models_dir(), id.as_ref()).to_string_lossy().into_owned()
    }
    pub fn delete_model(&self, id: impl AsRef<str>) -> Op<bool> {
        api_op(ts_engine::personalization::delete_model(&self.models_dir(), id.as_ref()).map(|()| true))
    }
    pub fn create_model(
        &self,
        id: impl AsRef<str>,
        model: impl std::borrow::Borrow<Value>,
        data: impl AsRef<[u8]>,
    ) -> Op<Value> {
        api_op(ts_engine::personalization::create_model(&self.models_dir(), id.as_ref(), model.borrow(), data.as_ref()))
    }
    pub fn update_model(
        &self,
        id: impl AsRef<str>,
        model: impl std::borrow::Borrow<Value>,
        data: impl AsRef<[u8]>,
    ) -> Op<Value> {
        api_op(
            ts_engine::personalization::update_model(&self.models_dir(), id.as_ref(), model.borrow(), data.as_ref())
                .map(|(v, _)| v),
        )
    }
    /// `PersonalizationModel model(model_id)`.
    pub fn load(&self, id: impl AsRef<str>) -> PersonalizationModel {
        let dir = self.models_dir().join(format!("per_{}", id.as_ref()));
        PersonalizationModel(Arc::new(
            ts_embed::personalization::PersonalizationModel::load(&dir).expect("personalization model"),
        ))
    }
}

/// A loaded v31 `PersonalizationModel`.
pub struct PersonalizationModel(pub Arc<ts_embed::personalization::PersonalizationModel>);

fn embedding_res(r: Result<Vec<f32>, String>) -> EmbeddingRes {
    match r {
        Ok(v) => EmbeddingRes { embedding: v, success: true },
        Err(_) => EmbeddingRes::default(),
    }
}

impl PersonalizationModel {
    pub fn get_num_dim(&self) -> usize {
        self.0.num_dim()
    }
    pub fn embed_recommendations(&self, events: &[Vec<f32>], mask: &[i64]) -> EmbeddingRes {
        embedding_res(self.0.embed_recommendations(events, mask))
    }
    pub fn batch_embed_recommendations(&self, users: &[Vec<Vec<f32>>], masks: &[Vec<i64>]) -> Vec<EmbeddingRes> {
        match self.0.batch_embed_recommendations(users, masks) {
            Ok(vs) => vs.into_iter().map(|v| embedding_res(Ok(v))).collect(),
            Err(_) => vec![EmbeddingRes::default(); users.len()],
        }
    }
    pub fn embed_user(&self, features: &[String]) -> EmbeddingRes {
        embedding_res(self.0.embed_user(features))
    }
    pub fn embed_item(&self, features: &[String]) -> EmbeddingRes {
        embedding_res(self.0.embed_item(features))
    }
    pub fn batch_embed_users(&self, docs: &[Vec<String>]) -> Vec<EmbeddingRes> {
        self.0.batch_embed_users(docs).into_iter().map(embedding_res).collect()
    }
    pub fn batch_embed_items(&self, docs: &[Vec<String>]) -> Vec<EmbeddingRes> {
        self.0.batch_embed_items(docs).into_iter().map(embedding_res).collect()
    }
}

/// v31 `PersonalizationModelManager` of a test's server.
pub struct PersonalizationModelManager<'a>(pub &'a Env);

impl Env {
    pub fn personalization_manager(&self) -> PersonalizationModelManager<'_> {
        PersonalizationModelManager(self)
    }
}

impl PersonalizationModelManager<'_> {
    pub fn init<T>(&self, _store: T) {}
    pub fn dispose(&self) {}
    pub fn add_model(
        &self,
        model: &mut Value,
        id: impl AsRef<str>,
        write_to_disk: bool,
        data: impl AsRef<[u8]>,
    ) -> Op<Value> {
        api_op(self.0.mgr.add_personalization_model(model, id.as_ref(), write_to_disk, data.as_ref()))
    }
    pub fn get_model(&self, id: impl AsRef<str>) -> Op<Value> {
        api_op(self.0.mgr.personalization().get_model(id.as_ref()))
    }
    pub fn get_all_models(&self) -> Op<Value> {
        Op::ok_with(self.0.mgr.personalization().get_all_models())
    }
    pub fn delete_model(&self, id: impl AsRef<str>) -> Op<Value> {
        api_op(self.0.mgr.delete_personalization_model(id.as_ref()))
    }
    pub fn update_model(
        &self,
        id: impl AsRef<str>,
        patch: impl std::borrow::Borrow<Value>,
        data: impl AsRef<[u8]>,
    ) -> Op<Value> {
        api_op(self.0.mgr.update_personalization_model(id.as_ref(), patch.borrow(), data.as_ref()))
    }
}

/// v31 `vector_query_t`: what a recommendation searches with.
#[derive(Debug, Clone, Default)]
pub struct vector_query_t {
    pub values: Vec<f32>,
    pub field_name: String,
    pub queries: Vec<String>,
    pub k: usize,
}

impl Coll<'_> {
    /// v31 `Collection::parse_and_validate_personalization_query`.
    #[allow(clippy::too_many_arguments)]
    pub fn parse_and_validate_personalization_query(
        &self,
        user_id: impl AsRef<str>,
        model_id: impl AsRef<str>,
        type_: impl AsRef<str>,
        user_field: impl AsRef<str>,
        item_field: impl AsRef<str>,
        n_events: usize,
        event_name: impl AsRef<str>,
        vector_query: &mut vector_query_t,
        filter_query: &mut String,
        is_wildcard_query: &mut bool,
    ) -> Op<bool> {
        let ctx =
            ts_query::params::InitContext { stopwords_set: String::new(), start_ts: 0, enable_lazy_filter: false };
        let mut a =
            ts_query::params::SearchArgs::defaults(if *is_wildcard_query { "*".into() } else { "q".into() }, &ctx);
        a.personalization_user_id = user_id.as_ref().into();
        a.personalization_model_id = model_id.as_ref().into();
        a.personalization_type = type_.as_ref().into();
        a.personalization_user_field = user_field.as_ref().into();
        a.personalization_item_field = item_field.as_ref().into();
        a.personalization_n_events = n_events;
        a.personalization_event_name = event_name.as_ref().into();
        a.filter_query = filter_query.clone();
        let state = self.c.state();
        match ts_engine::personalization::recommendation_query(&self.c, &state, &a, &*self.env.mgr) {
            Ok((values, filter)) => {
                vector_query.values = values;
                vector_query.field_name = a.personalization_item_field.clone();
                *filter_query = filter;
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// Join internals (v31 `reference_info_t`, `reference_pair_t`, `Join::…`, the reference maps).

/// v31 `reference_pair_t`: a referencing collection and its field.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct reference_pair_t {
    pub collection: String,
    pub field: String,
}

pub fn reference_pair_t(collection: impl AsRef<str>, field: impl AsRef<str>) -> reference_pair_t {
    reference_pair_t { collection: collection.as_ref().to_string(), field: field.as_ref().to_string() }
}

/// The referenced field of a `reference_info_t` (v31 `struct field`, its name).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RefField {
    pub name: String,
    pub r#type: String,
    pub index: bool,
    pub optional: bool,
}

/// v31 `reference_info_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct reference_info_t {
    pub collection: String,
    pub field: String,
    pub is_async: bool,
    pub is_array: bool,
    pub referenced_field_name: String,
    pub referenced_field: RefField,
}

impl OpValue for reference_info_t {}

/// v31 `ref_include_collection_names_t*` (null until `Join::get_reference_collection_names` fills it).
#[derive(Debug, Clone, Default)]
pub struct RefIncludes(pub Option<Box<ref_include_collection_names_t>>);

#[derive(Debug, Clone, Default)]
pub struct ref_include_collection_names_t {
    pub collection_names: std::collections::BTreeSet<String>,
    pub nested_include: RefIncludes,
}

impl RefIncludes {
    pub fn null() -> Self {
        RefIncludes(None)
    }
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }
}

impl std::ops::Deref for RefIncludes {
    type Target = ref_include_collection_names_t;
    fn deref(&self) -> &Self::Target {
        self.0.as_deref().expect("null ref_include_collection_names_t")
    }
}

/// v31 `ref_include::strategy_enum`.
pub mod ref_include {
    pub use ts_query::params::IncludeStrategy as strategy_enum;
    pub const merge: strategy_enum = strategy_enum::Merge;
    pub const nest: strategy_enum = strategy_enum::Nest;
    pub const nest_array: strategy_enum = strategy_enum::NestArray;
}

pub use ts_query::params::RefIncludeExcludeFields as ref_include_exclude_fields;

/// v31 `Join`'s static functions.
pub struct Join;

impl Join {
    pub const reference_helper_sentinel_value: u64 = ts_engine::references::SENTINEL;

    /// `get_reference_collection_names(filter_query, ref_include)`.
    pub fn get_reference_collection_names(filter_query: impl AsRef<str>, out: &mut RefIncludes) {
        let levels = ts_query::params::reference_collection_levels(filter_query.as_ref());
        let mut node = RefIncludes::null();
        for level in levels.into_iter().rev() {
            if level.is_empty() && node.is_none() {
                // An empty innermost level is no level.
                continue;
            }
            node = RefIncludes(Some(Box::new(ref_include_collection_names_t {
                collection_names: level,
                nested_include: node,
            })));
        }
        if node.is_none() {
            node = RefIncludes(Some(Box::default()));
        }
        *out = node;
    }

    /// `initialize_ref_include_exclude_fields_vec(filter_query, include_fields_vec, exclude_fields_vec, out)`.
    pub fn initialize_ref_include_exclude_fields_vec(
        filter_query: impl AsRef<str>,
        include_fields_vec: &mut Vec<String>,
        exclude_fields_vec: &mut Vec<String>,
        out: &mut Vec<ref_include_exclude_fields>,
    ) -> Op<bool> {
        match ts_query::params::initialize_ref_include_exclude_fields_vec(
            filter_query.as_ref(),
            include_fields_vec,
            exclude_fields_vec,
        ) {
            Ok(v) => {
                *out = v;
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }
}

fn ref_info(peers: &dyn ts_engine::Peers, f: &ts_schema::Field) -> Option<reference_info_t> {
    let (coll, field) = f.reference.split_once('.')?;
    // v31 names the collection once it exists, the reference as written until then.
    let target = peers.collection(coll).map_or_else(|| coll.to_string(), |c| c.name());
    let target_exists = peers.collection(&target).is_some();
    let referenced = peers.collection(&target).and_then(|c| c.state().search_field(field).cloned());
    Some(reference_info_t {
        collection: target,
        field: field.to_string(),
        is_async: f.is_async_reference,
        is_array: f.is_array(),
        referenced_field_name: field.to_string(),
        referenced_field: RefField {
            r#type: referenced.as_ref().map(|r| r.type_.clone()).unwrap_or_default(),
            index: referenced.as_ref().is_none_or(|r| r.index),
            optional: referenced.as_ref().is_some_and(|r| r.optional),
            name: referenced
                .map(|r| r.name)
                .or_else(|| (field == "id" && target_exists).then(|| "id".to_string()))
                .unwrap_or_default(),
        },
    })
}

impl Coll<'_> {
    /// `get_reference_fields()`: each reference field and what it references.
    pub fn get_reference_fields(&self) -> BTreeMap<String, reference_info_t> {
        let state = self.c.state();
        state
            .reference_fields
            .iter()
            .filter_map(|n| state.search_field(n))
            .filter_map(|f| ref_info(&*self.env.mgr, f).map(|i| (f.name.clone(), i)))
            .collect()
    }

    /// `get_object_reference_fields()`: the reference fields inside objects.
    pub fn get_object_reference_fields(&self) -> BTreeSet<String> {
        let state = self.c.state();
        state
            .reference_fields
            .iter()
            .filter_map(|n| state.search_field(n))
            .filter(|f| f.nested)
            .map(|f| f.name.clone())
            .collect()
    }

    /// `get_async_referenced_ins()`: this collection's fields that async references point at, with the
    /// referencing collection and field.
    pub fn get_async_referenced_ins(&self) -> BTreeMap<String, BTreeSet<reference_pair_t>> {
        let mut out: BTreeMap<String, BTreeSet<reference_pair_t>> = BTreeMap::new();
        for l in ts_engine::references::referencing_fields(&self.c.name(), &*self.env.mgr) {
            if l.field.is_async_reference {
                out.entry(l.ref_field.clone()).or_default().insert(reference_pair_t(l.coll.name(), &l.field.name));
            }
        }
        out
    }

    /// `is_referenced_in(collection_name)`.
    pub fn is_referenced_in(&self, collection_name: impl AsRef<str>) -> bool {
        let want = collection_name.as_ref();
        ts_engine::references::referencing_fields(&self.c.name(), &*self.env.mgr).iter().any(|l| l.coll.name() == want)
    }
}

impl Env {
    /// `_get_referenced_ins()`: referenced collection → referencing collection → the reference.
    pub fn _get_referenced_ins(&self) -> BTreeMap<String, BTreeMap<String, reference_info_t>> {
        ref_infos_from_json(self.mgr.referenced_ins())
    }

    /// `is_referenced_in_with_lock(referenced_coll_name, referring_coll_name)`.
    pub fn is_referenced_in_with_lock(
        &self,
        referenced: impl AsRef<str>,
        referring: impl AsRef<str>,
    ) -> Op<reference_info_t> {
        let (referenced, referring) = (referenced.as_ref(), referring.as_ref());
        let all = self._get_referenced_ins();
        let Some(inner) = all.get(referenced) else {
            return Op::err(400, format!("referenced_coll_name: `{referenced}` not found."));
        };
        match inner.get(referring) {
            Some(i) => Op::ok_with(i.clone()),
            None => Op::err(
                400,
                format!("referring_coll_name: `{referring}` in referenced_coll_name: `{referenced}` not found."),
            ),
        }
    }

    /// `resolve_symlink(name)`.
    pub fn resolve_symlink(&self, name: impl AsRef<str>) -> Op<String> {
        match self.mgr.resolve_symlink(name.as_ref()) {
            Some(c) => Op::ok_with(c),
            None => Op::err(404, "Not found."),
        }
    }

    /// `get_next_collection_id()`.
    pub fn get_next_collection_id(&self) -> u32 {
        self.mgr.next_collection_id()
    }
}

// ---------------------------------------------------------------------------------------------------
// v31 `filter_result_t` / `reference_filter_result_t` over the engine's `FilterOut` / `RefResult`.

/// v31's `std::map<std::string, reference_filter_result_t>*` array: null, or one map per document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RefsArray(pub Option<Vec<BTreeMap<String, reference_filter_result_t>>>);

impl RefsArray {
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }
    pub fn is_some(&self) -> bool {
        self.0.is_some()
    }
    pub fn as_ref(&self) -> Option<&Vec<BTreeMap<String, reference_filter_result_t>>> {
        self.0.as_ref()
    }
}

impl std::ops::Index<usize> for RefsArray {
    type Output = BTreeMap<String, reference_filter_result_t>;
    fn index(&self, i: usize) -> &Self::Output {
        &self.0.as_ref().expect("null coll_to_references")[i]
    }
}

/// v31 `reference_filter_result_t`: a result's related documents of one collection, each with its own
/// references (a nested join) when `coll_to_references` is set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct reference_filter_result_t {
    pub count: usize,
    pub docs: Vec<u32>,
    pub is_reference_array_field: bool,
    pub coll_to_references: RefsArray,
}

/// v31 `reference_filter_result_t(count, docs[, is_reference_array_field[, delete_docs, coll_to_references]])`.
pub fn rfr(docs: &[u32]) -> reference_filter_result_t {
    reference_filter_result_t { count: docs.len(), docs: docs.to_vec(), ..Default::default() }
}

/// `rfr` with each document's own references.
pub fn rfr_nested(docs: &[u32], nested: Vec<BTreeMap<String, reference_filter_result_t>>) -> reference_filter_result_t {
    reference_filter_result_t {
        count: docs.len(),
        docs: docs.to_vec(),
        coll_to_references: RefsArray(Some(nested)),
        ..Default::default()
    }
}

/// A `std::map<std::string, reference_filter_result_t>` from pairs.
pub fn refmap(pairs: Vec<(&str, reference_filter_result_t)>) -> BTreeMap<String, reference_filter_result_t> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// v31 `filter_result_t`: the matching documents, ascending, and each one's references when set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct filter_result_t {
    pub count: usize,
    pub docs: Vec<u32>,
    pub coll_to_references: RefsArray,
}

fn to_refs(m: &BTreeMap<String, reference_filter_result_t>) -> ts_search::refs::Refs {
    m.iter().map(|(k, r)| (k.clone(), to_ref_result(r))).collect()
}

fn to_ref_result(r: &reference_filter_result_t) -> ts_search::refs::RefResult {
    let docs = r.docs[..r.count].to_vec();
    let nested = match r.coll_to_references.as_ref() {
        Some(v) => v[..r.count].iter().map(to_refs).collect(),
        None => Vec::new(),
    };
    ts_search::refs::RefResult { docs, is_reference_array_field: r.is_reference_array_field, nested }
}

fn from_refs(m: &ts_search::refs::Refs) -> BTreeMap<String, reference_filter_result_t> {
    m.iter().map(|(k, r)| (k.clone(), from_ref_result(r))).collect()
}

fn from_ref_result(r: &ts_search::refs::RefResult) -> reference_filter_result_t {
    let nested = r.nested.iter().any(|n| !n.is_empty()).then(|| r.nested.iter().map(from_refs).collect());
    reference_filter_result_t {
        count: r.docs.len(),
        docs: r.docs.clone(),
        is_reference_array_field: r.is_reference_array_field,
        coll_to_references: RefsArray(nested),
    }
}

/// Each document's references, null when no document has any.
fn refs_array(docs: &[u32], refs: &std::collections::HashMap<u32, ts_search::refs::Refs>) -> RefsArray {
    RefsArray((!refs.is_empty()).then(|| docs.iter().map(|d| refs.get(d).map(from_refs).unwrap_or_default()).collect()))
}

impl filter_result_t {
    /// `filter_result_t(count, docs, coll_to_references)`.
    pub fn new(docs: &[u32], refs: Option<Vec<BTreeMap<String, reference_filter_result_t>>>) -> Self {
        Self { count: docs.len(), docs: docs.to_vec(), coll_to_references: RefsArray(refs) }
    }

    fn to_out(&self) -> ts_search::FilterOut {
        let docs = &self.docs[..self.count.min(self.docs.len())];
        let mut out = ts_search::FilterOut::from_ids(docs.iter().copied().collect());
        if let Some(refs) = self.coll_to_references.as_ref() {
            for (i, d) in docs.iter().enumerate() {
                let r = to_refs(&refs[i]);
                if !r.is_empty() {
                    out.refs.insert(*d, r);
                }
            }
        }
        out
    }

    fn from_out(out: ts_search::FilterOut) -> Self {
        let docs: Vec<u32> = out.ids.iter().collect();
        let refs = refs_array(&docs, &out.refs);
        Self { count: docs.len(), docs, coll_to_references: refs }
    }

    /// `filter_result_t::and_filter_results(a, b, result)`.
    pub fn and_filter_results(a: &filter_result_t, b: &filter_result_t, result: &mut filter_result_t) {
        *result = Self::from_out(a.to_out().and(b.to_out()));
    }

    /// `filter_result_t::or_filter_results(a, b, result)`.
    pub fn or_filter_results(a: &filter_result_t, b: &filter_result_t, result: &mut filter_result_t) {
        *result = Self::from_out(a.to_out().or(b.to_out()));
    }
}

impl Coll<'_> {
    /// The documents in the store under this collection's sequence-id prefix (the C++ scans
    /// `get_seq_id_collection_prefix()` with a RocksDB iterator).
    pub fn stored_doc_count(&self) -> u32 {
        let prefix = ts_store::keys::seq_id_prefix(self.c.id);
        self.env.mgr.store().scan_prefix(prefix).filter(|kv| kv.is_ok()).count() as u32
    }
}

impl Coll<'_> {
    /// `get_related_parent_ids_with_lock(field_name, seq_ids, related)`: the documents the given documents
    /// reference through `field_name`, sorted, once each.
    pub fn get_related_parent_ids_with_lock(
        &self,
        field_name: impl AsRef<str>,
        seq_ids: impl AsRef<[u32]>,
        related: &mut Vec<u32>,
    ) -> Op<bool> {
        let state = self.c.state();
        let Some(f) = state.search_field(field_name.as_ref()).filter(|f| !f.reference.is_empty()).cloned() else {
            return Op::err(400, format!("Could not find a reference field named `{}`.", field_name.as_ref()));
        };
        let ix = self.c.index();
        let mut out: Vec<u32> = seq_ids
            .as_ref()
            .iter()
            .flat_map(|s| ts_engine::references::doc_refs(&ix, &f, *s).unwrap_or_default())
            .collect();
        out.sort_unstable();
        out.dedup();
        *related = out;
        Op::ok_with(true)
    }
}

/// `CollectionManager::parse_sort_by_str(sort_by_str, sort_fields)`: appends the parsed sorts; false when it does
/// not parse.
pub fn parse_sort_by_str(sort_by_str: impl AsRef<str>, sort_fields: &mut Vec<SortBy>) -> bool {
    match ts_query::params::parse_sort_by(sort_by_str.as_ref()) {
        Some(v) => {
            sort_fields.extend(v);
            true
        }
        None => false,
    }
}

impl EmbedderManagerView<'_> {
    /// `_get_text_embedders()`: the models in memory, by name.
    pub fn _get_text_embedders(&self) -> BTreeMap<String, ()> {
        self.env.mgr.loaded_embedders().into_iter().map(|n| (n, ())).collect()
    }
}

/// `std::set<std::string>{…}`.
pub fn str_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

// ---------------------------------------------------------------------------------------------------
// v31 `ConversationModelManager`'s static functions over a test's server, and `CFConversationModel`.

pub struct ConversationModelManager<'a>(pub &'a Env);

/// `ConversationModelManager::…` of `env`.
pub fn conversation_models(env: &Env) -> ConversationModelManager<'_> {
    ConversationModelManager(env)
}

impl ConversationModelManager<'_> {
    pub fn init<T>(&self, _store: T) {}
    /// `add_model(model, model_id, write_to_disk)`: the model gets its id.
    pub fn add_model(&self, model: &mut Value, id: impl AsRef<str>, write_to_disk: bool) -> Op<bool> {
        api_op(self.0.mgr.conversations().add_model(&self.0.mgr, model, id.as_ref(), write_to_disk).map(|()| true))
    }
    pub fn update_model(&self, id: impl AsRef<str>, patch: impl std::borrow::Borrow<Value>) -> Op<Value> {
        api_op(self.0.mgr.conversations().update_model(&self.0.mgr, id.as_ref(), patch.borrow()))
    }
    pub fn get_model(&self, id: impl AsRef<str>) -> Op<Value> {
        api_op(self.0.mgr.conversations().get_model(id.as_ref()))
    }
    pub fn delete_model(&self, id: impl AsRef<str>) -> Op<Value> {
        api_op(self.0.mgr.conversations().delete_model(id.as_ref()))
    }
    /// `migrate_model(model)`: whether the model changed.
    pub fn migrate_model(&self, model: &mut Value) -> bool {
        ts_engine::conversation::Conversations::migrate_model(&self.0.mgr, model)
    }
}

/// v31 `CFConversationModel`.
pub struct CFConversationModel;

impl CFConversationModel {
    /// `parse_stream_response(res)`.
    pub fn parse_stream_response(res: impl AsRef<str>) -> Op<String> {
        api_op(ts_engine::conversation::model::cf_parse_stream_response(res.as_ref()))
    }
}

/// v31 `hnsw_index_t`'s static helper.
pub struct hnsw_index_t;

impl hnsw_index_t {
    /// `normalize_vector(src, norm_dest)` (include/index.h:384).
    pub fn normalize_vector(src: &[f32], norm_dest: &mut [f32]) {
        let mut norm = 0.0f32;
        for x in src {
            norm += x * x;
        }
        let norm = 1.0f32 / (norm.sqrt() + 1e-30f32);
        for (d, x) in norm_dest.iter_mut().zip(src) {
            *d = x * norm;
        }
    }
}

/// v31 `vector_query_t` fields the vector tests read, filled by `VectorQueryOps::parse_vector_query_str`.
pub struct VectorQueryOps;

impl VectorQueryOps {
    /// `parse_vector_query_str(vector_query_str, vector_query, is_wildcard_query, coll, allow_empty_query)`.
    pub fn parse_vector_query_str(
        s: impl AsRef<str>,
        q: &mut vector_query_t,
        _is_wildcard: bool,
        coll: impl VectorQueryColl,
        allow_empty_query: bool,
    ) -> Op<bool> {
        match ts_query::params::parse_vector_query_with(s.as_ref(), allow_empty_query, &mut |field, image| {
            coll.image_query(field, image)
        }) {
            Ok(v) => {
                q.field_name = v.field_name;
                q.values = v.values;
                q.queries = v.queries;
                q.k = v.k;
                Op::ok_with(true)
            }
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }
}

/// The `coll` of `parse_vector_query_str`: a collection embeds an `image` parameter with its field's model;
/// `nullptr` (`()`) leaves it out.
pub trait VectorQueryColl {
    fn image_query(&self, field: &str, image: &str) -> ts_schema::ApiResult<Option<Vec<f32>>>;
}

impl VectorQueryColl for () {
    fn image_query(&self, _field: &str, _image: &str) -> ts_schema::ApiResult<Option<Vec<f32>>> {
        Ok(None)
    }
}

impl VectorQueryColl for &Coll<'_> {
    fn image_query(&self, field: &str, image: &str) -> ts_schema::ApiResult<Option<Vec<f32>>> {
        ts_engine::search::image_query(&self.c.state(), field, image, &*self.env.mgr).map(Some)
    }
}

impl vector_query_t {
    /// `_reset()`.
    pub fn _reset(&mut self) {
        *self = Self::default();
    }
}

/// v31 `ConversationManager::get_instance()` over a test's server.
pub struct ConversationManagerView<'a>(pub &'a Env);

impl Env {
    pub fn conversation_manager(&self) -> ConversationManagerView<'_> {
        ConversationManagerView(self)
    }
}

impl ConversationManagerView<'_> {
    /// `get_conversation(conversation_id, model)`.
    pub fn get_conversation(&self, id: impl AsRef<str>, model: impl std::borrow::Borrow<Value>) -> Op<Value> {
        api_op(self.0.mgr.conversations().get_conversation(&self.0.mgr, id.as_ref(), model.borrow()))
    }
}

/// v31's `core_api` handlers in the tests: an `http_req` / `http_res` of the tests' own, run through the Rust
/// server's routes (`ts_server::routes::handle`). A test file names its handlers with `handlers! { name => H::… }`.
pub mod http_api {
    use super::{Env, Value};
    use std::collections::BTreeMap;
    use ts_server::routes::H;

    /// v31 `http_req` as the tests use it.
    #[derive(Debug, Clone, Default)]
    pub struct HttpReq {
        pub params: BTreeMap<String, String>,
        pub body: String,
        pub embedded_params_vec: Vec<Value>,
        pub metadata: String,
        pub api_auth_key: String,
        pub client_ip: String,
        /// The route the cache key is made for (`route_hash`): its method and path parts.
        pub route: Option<(String, Vec<String>)>,
    }

    impl HttpReq {
        pub fn new() -> Self {
            HttpReq { client_ip: "127.0.0.1".into(), ..Default::default() }
        }
        /// `req->params[k] = v`.
        pub fn set_param(&mut self, k: impl AsRef<str>, v: impl ToString) {
            self.params.insert(k.as_ref().to_string(), v.to_string());
        }
        /// `req->params[k]` read (inserting an empty value, as `operator[]` does).
        pub fn param(&mut self, k: impl AsRef<str>) -> String {
            self.params.entry(k.as_ref().to_string()).or_default().clone()
        }
    }

    /// v31 `http_res` as the tests use it.
    #[derive(Debug, Clone, Default)]
    pub struct HttpRes {
        pub status_code: u32,
        pub body: String,
        pub content_type_header: String,
        pub r#final: bool,
    }

    impl HttpRes {
        pub fn new() -> Self {
            Self::default()
        }
    }

    pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().build().expect("runtime").block_on(f)
    }

    /// A v31 handler: the route run with the request's params, body, embedded params; `res` gets the status and
    /// body; `req.params` gets what a search leaves; true when the status is 2xx.
    pub fn call(env: &Env, h: H, req: &mut HttpReq, res: &mut HttpRes) -> bool {
        let st = env.server();
        let embedded: Vec<serde_json::Map<String, Value>> =
            req.embedded_params_vec.iter().map(|e| e.as_object().cloned().unwrap_or_default()).collect();
        let r = ts_server::http::Req {
            params: req.params.clone(),
            body: req.body.clone().into_bytes(),
            api_key: req.api_auth_key.clone(),
            embedded_params: embedded,
            client_ip: req.client_ip.clone(),
            metadata: req.metadata.clone(),
        };
        ts_server::routes::PARAMS_OUT.with(|c| *c.borrow_mut() = Some(req.params.clone()));
        let response = ts_server::routes::handle(&st, h, r);
        if let Some(p) = ts_server::routes::PARAMS_OUT.with(|c| c.borrow_mut().take()) {
            req.params = p;
        }
        res.status_code = u32::from(response.status().as_u16());
        res.content_type_header =
            response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let bytes = block_on(axum::body::to_bytes(response.into_body(), usize::MAX)).unwrap_or_default();
        res.body = String::from_utf8_lossy(&bytes).into_owned();
        res.r#final = true;
        (200..300).contains(&res.status_code)
    }

    #[macro_export]
    macro_rules! handlers {
        ($($name:ident => $h:expr),* $(,)?) => {
            $(fn $name(env: &$crate::Env, req: &mut $crate::http_api::HttpReq, res: &mut $crate::http_api::HttpRes) -> bool { $crate::http_api::call(env, $h, req, res) })*

            /// The route a handler function serves (each function item has a type of its own).
            fn handler_route<F: 'static>(_f: &F) -> Option<H> {
                fn type_of<T: 'static>(_: &T) -> std::any::TypeId {
                    std::any::TypeId::of::<T>()
                }
                let id = std::any::TypeId::of::<F>();
                $(if id == type_of(&$name) {
                    return Some($h);
                })*
                None
            }
        };
    }
}

/// v31 `StoreStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum StoreStatus {
    FOUND,
    NOT_FOUND,
    ERROR,
}

/// `StringUtils::serialize_uint32_t(n)`: 4 bytes, big-endian (a key part; sequence ids below 128 per byte stay
/// one character each).
pub fn serialize_uint32_t(n: u32) -> String {
    n.to_be_bytes().iter().map(|&b| char::from(b)).collect()
}

/// v31 `Collection::async_reference_backfill_update_map_t`: the staged updates of a backfill.
#[derive(Default)]
pub struct StagedUpdates(pub Vec<ts_engine::async_backfill::Staged>);

impl StagedUpdates {
    /// The referencing documents it updates.
    pub fn size(&self) -> usize {
        self.0.iter().map(|s| s.len()).sum()
    }
}

impl Coll<'_> {
    /// `stage_async_reference_helper_backfill(referenced_field_name, referencing_coll, referencing_field_name, staged)`.
    pub fn stage_async_reference_helper_backfill(
        &self,
        referenced_field: &str,
        referencing: &Coll<'_>,
        referencing_field: &str,
        staged: &mut StagedUpdates,
    ) -> Op<bool> {
        let Some(f) = referencing.c.state().search_field(referencing_field).cloned() else {
            return Op::err(400, format!("Could not find field `{referencing_field}` in the schema."));
        };
        api_op(
            ts_engine::async_backfill::stage(
                &self.c,
                referenced_field,
                &referencing.c,
                &f,
                &*self.env.mgr,
                &mut staged.0,
            )
            .map(|_| true),
        )
    }

    /// `apply_staged_async_reference_updates(referencing_coll, referencing_collection_name, staged)`.
    pub fn apply_staged_async_reference_updates(
        &self,
        _referencing: &Coll<'_>,
        _name: &str,
        staged: &mut StagedUpdates,
    ) -> Op<bool> {
        for s in &staged.0 {
            if let Err(e) = s.apply(&*self.env.mgr) {
                return Op::err(u32::from(e.code), e.message);
            }
        }
        Op::ok_with(true)
    }
}

impl Coll<'_> {
    /// `get_seq_id_collection_prefix()`: `<collection id>_$SI`.
    pub fn get_seq_id_collection_prefix(&self) -> String {
        format!("{}_{}", self.c.id, Collection::SEQ_ID_PREFIX)
    }
}

/// v31's analytics singletons over a test's env (`AnalyticsManager::get_instance()`, `SearchAnalytics::get_instance()`).
pub mod analytics_api {
    #![allow(non_camel_case_types)]
    use super::{Env, Op, Value};
    use std::collections::HashMap;
    use ts_engine::analytics as an;

    /// `AnalyticsManager::get_instance()` as the fixture sets it up: the test's events store, a limit of 5 events a
    /// minute, the limit off (`resetToggleRateLimit(false)`).
    pub struct AnalyticsManager<'a>(pub &'a Env);

    impl AnalyticsManager<'_> {
        pub fn am(&self) -> &an::Analytics {
            self.0.analytics()
        }
        pub fn create_rule(
            &self,
            payload: &mut Value,
            upsert: bool,
            write_to_disk: bool,
            is_live_req: bool,
        ) -> Op<Value> {
            let exists = |n: &str| self.0.mgr.get(n).is_some();
            self.am().create_rule(payload, upsert, write_to_disk, if is_live_req { Some(&exists) } else { None }).into()
        }
        pub fn add_external_event(&self, client_ip: &str, event: Value) -> Op<bool> {
            match self.am().add_external_event(client_ip, &event) {
                Ok(()) => Op::ok_with(true),
                Err(e) => Op::err(e.code as u32, e.message),
            }
        }
        pub fn get_events(&self, user: &str, name: &str, n: u32) -> Op<Value> {
            self.am().get_events(user, name, n).into()
        }
        pub fn list_rules(&self, tag: &str) -> Op<Value> {
            Op::ok_with(self.am().list_rules(tag))
        }
        pub fn remove_all_rules(&self) {
            self.am().remove_all_rules();
        }
        pub fn get_rule(&self, name: &str) -> Op<Value> {
            self.am().get_rule(name).into()
        }
        pub fn remove_rule(&self, name: &str) -> Op<Value> {
            self.am().remove_rule(name).into()
        }
        pub fn create_old_rule(&self, payload: Value) -> Op<bool> {
            let exists = |n: &str| self.0.mgr.get(n).is_some();
            match self.am().create_old_rule(&payload, Some(&exists)) {
                Ok(()) => Op::ok_with(true),
                Err(e) => Op::err(e.code as u32, e.message),
            }
        }
    }

    /// v31 `search_event_t` with its C++ field names.
    #[derive(Debug, Clone)]
    pub struct search_event_t {
        pub query: String,
        pub timestamp: u64,
        pub user_id: String,
        pub filter_str: String,
        pub tag_str: String,
    }

    impl From<&an::SearchEvent> for search_event_t {
        fn from(e: &an::SearchEvent) -> Self {
            search_event_t {
                query: e.query.clone(),
                timestamp: e.timestamp,
                user_id: e.user_id.clone(),
                filter_str: e.filter_str.clone(),
                tag_str: e.tag_str.clone(),
            }
        }
    }

    /// v31 `search_counter_event_t`.
    #[derive(Debug, Clone, Default)]
    pub struct search_counter_event_t {
        pub query_counts: Vec<(search_event_t, u64)>,
        pub inner: an::SearchCounter,
    }

    impl search_counter_event_t {
        /// `serialize_as_docs(docs)`: the import lines, one per query.
        pub fn serialize_as_docs(&self, docs: &mut String) {
            *docs = self.inner.serialize_as_docs().join("\n");
        }
    }

    /// `std::getline` over a string.
    pub fn split_lines(s: impl AsRef<str>) -> Vec<String> {
        s.as_ref().split('\n').map(str::to_string).collect()
    }

    /// `SearchAnalytics::get_instance()`.
    pub struct SearchAnalytics<'a>(pub &'a Env);

    impl SearchAnalytics<'_> {
        pub fn compact_all_user_queries(&self, now_us: u64) {
            self.0.analytics().compact_all_user_queries(now_us);
        }
        pub fn get_search_counter_events(&self) -> HashMap<String, search_counter_event_t> {
            self.0
                .analytics()
                .search_counter_events()
                .into_iter()
                .map(|(k, c)| {
                    let counts = c.query_counts.iter().map(|(_, (e, n))| (search_event_t::from(e), *n)).collect();
                    (k, search_counter_event_t { query_counts: counts, inner: c })
                })
                .collect()
        }
        pub fn get_search_log_events(&self) -> HashMap<String, Vec<search_event_t>> {
            self.0
                .analytics()
                .search_log_events()
                .into_iter()
                .map(|(k, v)| (k, v.iter().map(search_event_t::from).collect()))
                .collect()
        }
        pub fn get_popular_prefix_queries_size(&self) -> usize {
            self.0.analytics().prefix_queue_sizes()[0].0
        }
        pub fn get_nohits_prefix_queries_size(&self) -> usize {
            self.0.analytics().prefix_queue_sizes()[1].0
        }
        pub fn get_log_prefix_queries_size(&self) -> usize {
            self.0.analytics().prefix_queue_sizes()[2].0
        }
        pub fn get_popular_prefix_queries_user_count(&self) -> usize {
            self.0.analytics().prefix_queue_sizes()[0].1
        }
        pub fn get_nohits_prefix_queries_user_count(&self) -> usize {
            self.0.analytics().prefix_queue_sizes()[1].1
        }
        pub fn get_log_prefix_queries_user_count(&self) -> usize {
            self.0.analytics().prefix_queue_sizes()[2].1
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// v31 `CollectionManager` and `Collection` internals the manager tests read.

impl Env {
    /// `get_collections()`: newest first.
    pub fn get_collections(&self) -> Op<Vec<Coll<'_>>> {
        self.get_collections_page(0, 0)
    }

    /// `get_collections(limit, offset)`.
    pub fn get_collections_page(&self, limit: usize, offset: usize) -> Op<Vec<Coll<'_>>> {
        match self.mgr.get_collections(limit, offset, &[]) {
            Ok(v) => Op::ok_with(v.into_iter().map(|c| Coll { c, env: self }).collect()),
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `get_collection_summaries(limit, offset, exclude_fields)`.
    pub fn get_collection_summaries(&self, limit: usize, offset: usize, exclude_fields: &[&str]) -> Op<Value> {
        let exclude: Vec<String> = exclude_fields.iter().map(|s| s.to_string()).collect();
        api_op(self.mgr.get_collection_summaries(limit, offset, &exclude, &[]))
    }

    /// `init_collection(meta, next_seq_id, …)`: a collection from its meta, not added to the manager.
    pub fn init_collection(&self, meta: impl std::borrow::Borrow<Value>, next_seq_id: u32) -> Op<Coll<'_>> {
        match self.mgr.init_collection(meta.borrow(), next_seq_id) {
            Ok(c) => Op::ok_with(Coll { c, env: self }),
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }

    /// `add_to_collections(collection)`.
    pub fn add_to_collections(&self, c: Coll<'_>) {
        self.mgr.add_to_collections(c.c);
    }

    /// `get_collection_with_id(id)`.
    pub fn get_collection_with_id(&self, id: u32) -> Option<Coll<'_>> {
        self.mgr.get_collection_with_id(id).map(|c| Coll { c, env: self })
    }

    /// `get_symlinks()`.
    pub fn get_symlinks(&self) -> BTreeMap<String, String> {
        self.mgr.symlinks().into_iter().collect()
    }

    /// `get_presets()`.
    pub fn get_presets(&self) -> BTreeMap<String, Value> {
        self.mgr.presets().clone()
    }

    /// `get_preset(name, preset)`.
    pub fn get_preset(&self, name: impl AsRef<str>, out: &mut Value) -> Op<bool> {
        match self.mgr.presets().get(name.as_ref()) {
            Some(v) => {
                *out = v.clone();
                Op::ok_with(true)
            }
            None => Op::err(404, "Not found."),
        }
    }

    /// `delete_preset(name)`.
    pub fn delete_preset(&self, name: impl AsRef<str>) -> Op<bool> {
        api_op(self.mgr.delete_preset(name.as_ref()).map(|_| true))
    }

    /// `clone_collection(existing_name, req, copy_documents)`.
    pub fn clone_collection(
        &self,
        existing: impl AsRef<str>,
        req: impl std::borrow::Borrow<Value>,
        copy_documents: bool,
    ) -> Op<Coll<'_>> {
        match self.mgr.clone_collection(existing.as_ref(), req.borrow(), copy_documents) {
            Ok(c) => Op::ok_with(Coll { c, env: self }),
            Err(e) => Op::err(u32::from(e.code), e.message),
        }
    }
}

impl Env {
    /// `CollectionManager::preprocess_union_hits_for_conversation(hits)` (v31's singleton: this env's manager).
    pub fn preprocess_union_hits_for_conversation(&self, hits: impl std::borrow::Borrow<Value>) -> Value {
        Value::Array(ts_engine::conversation::union_docs_for_conversation(&self.mgr, hits.borrow()))
    }
}

impl Coll<'_> {
    pub fn get_collection_id(&self) -> u32 {
        self.c.id
    }

    pub fn get_created_at(&self) -> u64 {
        self.c.state().schema.created_at
    }

    pub fn get_enable_nested_fields(&self) -> bool {
        self.c.state().schema.enable_nested_fields
    }

    /// `get_facet_fields()`: the faceted fields, in schema order.
    pub fn get_facet_fields(&self) -> Vec<String> {
        self.c
            .state()
            .schema
            .fields
            .iter()
            .filter(|f| f.facet && !f.name.contains(".*"))
            .map(|f| f.name.clone())
            .collect()
    }

    pub fn get_token_separators(&self) -> Vec<char> {
        self.c.state().schema.token_separators.iter().filter_map(|s| s.chars().next()).collect()
    }

    pub fn get_symbols_to_index(&self) -> Vec<char> {
        self.c.state().schema.symbols_to_index.iter().filter_map(|s| s.chars().next()).collect()
    }

    /// `get_next_seq_id()`: the next sequence id, taken (v31 bumps the counter).
    pub fn get_next_seq_id(&self) -> u32 {
        self.c.take_next_seq_id()
    }

    /// `get_referenced_in_field_with_lock(collection)`: the field of `collection` that references this one.
    pub fn get_referenced_in_field_with_lock(&self, collection: impl AsRef<str>) -> Op<String> {
        let want = collection.as_ref();
        match ts_engine::references::referencing_fields(&self.c.name(), &*self.env.mgr)
            .into_iter()
            .find(|l| l.coll.name() == want)
        {
            Some(l) => Op::ok_with(l.field.name),
            None => Op::err(
                400,
                format!("Could not find any field in `{}` referencing the collection `{want}`.", self.c.name()),
            ),
        }
    }

    /// `preprocess_result_docs_for_conversation(hits)`.
    pub fn preprocess_result_docs_for_conversation(&self, hits: impl std::borrow::Borrow<Value>) -> Value {
        Value::Array(ts_engine::conversation::result_docs_for_conversation(&self.c, hits.borrow()))
    }
}

impl OpValue for Vec<Coll<'_>> {}
impl OpValue for Vec<ts_engine::synonyms::Synonym> {}

impl Coll<'_> {
    /// `coll != nullptr`: a collection handed out exists.
    pub fn is_some(&self) -> bool {
        true
    }
}

/// `synonym_index->get_synonyms()`.
pub trait SynonymIndexGet {
    fn get_synonyms(&self) -> Op<Vec<ts_engine::synonyms::Synonym>>;
}

impl SynonymIndexGet for Arc<SynonymIndex> {
    fn get_synonyms(&self) -> Op<Vec<ts_engine::synonyms::Synonym>> {
        api_op(self.list(0, 0))
    }
}

impl PartialEq for TextEmbedderView {
    /// The same embedder (v31 compares `TextEmbedder*`).
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (ts_engine::embedders::Embedder::Local(a), ts_engine::embedders::Embedder::Local(b)) => Arc::ptr_eq(a, b),
            (ts_engine::embedders::Embedder::Remote(a, _), ts_engine::embedders::Embedder::Remote(b, _)) => {
                Arc::ptr_eq(a, b)
            }
            _ => false,
        }
    }
}

impl std::fmt::Debug for TextEmbedderView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_remote() { "TextEmbedder(remote)" } else { "TextEmbedder(local)" })
    }
}

impl Env {
    /// `CollectionManager::_populate_referenced_ins(collection_meta_jsons, referenced_ins)`.
    pub fn _populate_referenced_ins(metas: &[String]) -> BTreeMap<String, BTreeMap<String, reference_info_t>> {
        let metas: Vec<Value> = metas.iter().filter_map(|m| serde_json::from_str(m).ok()).collect();
        ref_infos_from_json(CollectionManager::populate_referenced_ins(&metas))
    }
}

/// The engine's `referenced_ins` (`reference_info_t::to_json` values) as v31's structs.
fn ref_infos_from_json(
    m: std::collections::BTreeMap<String, std::collections::BTreeMap<String, Value>>,
) -> BTreeMap<String, BTreeMap<String, reference_info_t>> {
    m.into_iter()
        .map(|(k, infos)| {
            let infos = infos
                .into_iter()
                .map(|(c, i)| {
                    let rf = &i["referenced_field"];
                    let info = reference_info_t {
                        collection: i["collection"].as_str().unwrap_or_default().to_string(),
                        field: i["field"].as_str().unwrap_or_default().to_string(),
                        is_async: i["is_async"].as_bool().unwrap_or(false),
                        is_array: i["is_array"].as_bool().unwrap_or(false),
                        referenced_field_name: i["referenced_field_name"].as_str().unwrap_or_default().to_string(),
                        referenced_field: RefField {
                            name: rf["name"].as_str().unwrap_or_default().to_string(),
                            r#type: rf["type"].as_str().unwrap_or_default().to_string(),
                            index: rf["index"].as_bool().unwrap_or(true),
                            optional: rf["optional"].as_bool().unwrap_or(false),
                        },
                    };
                    (c, info)
                })
                .collect();
            (k, infos)
        })
        .collect()
}

/// `StringUtils::deserialize_uint32_t(s)`: 4 bytes, big-endian.
pub fn deserialize_uint32_t(s: impl AsRef<[u8]>) -> u32 {
    ts_store::keys::deserialize_u32(s.as_ref())
}

impl Env {
    /// `CollectionManager::auth_key_matches(req_auth_key, action, collection_keys, params, embedded_params_vec)`:
    /// the bootstrap key, else the managed keys.
    pub fn auth_key_matches(
        &self,
        req_auth_key: &str,
        action: &str,
        collection_keys: &[ts_auth::CollectionKey],
    ) -> bool {
        let st = self.server();
        if req_auth_key == "auth_key" {
            return true;
        }
        let presets = st.manager.presets();
        st.auth.authenticate(action, collection_keys, &*presets).is_some()
    }
}
