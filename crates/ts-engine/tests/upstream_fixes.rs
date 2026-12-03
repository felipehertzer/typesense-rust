//! Bugs that typesense pull requests fix after v31 (or still open), each fixed here too and checked on the documents
//! the pull request reproduces it with.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use ts_engine::manager::CollectionManager;
use ts_engine::{ImportOptions, IndexOperation};
use ts_store::Store;

/// A data dir with a manager over it, removed at the end.
struct Fx {
    root: PathBuf,
    m: Option<CollectionManager>,
}

impl Drop for Fx {
    fn drop(&mut self) {
        self.m.take();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Fx {
    fn new(name: &str) -> Fx {
        let root = std::env::temp_dir().join(format!("ts-upstream-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(Store::open(&root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        let m = CollectionManager::open(store, Some(&root)).expect("open");
        Fx { root, m: Some(m) }
    }

    /// The manager closed and opened again over the same data (a restart).
    fn restart(&mut self) {
        self.m.take();
        let store = Arc::new(Store::open(&self.root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        self.m = Some(CollectionManager::open(store, Some(&self.root)).expect("open"));
    }

    /// A restart whose collections are rebuilt from the store (their index snapshots removed).
    fn restart_rebuilding(&mut self) {
        self.m.take();
        let _ = std::fs::remove_dir_all(self.root.join("index"));
        let store = Arc::new(Store::open(&self.root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        self.m = Some(CollectionManager::open(store, Some(&self.root)).expect("open"));
    }

    fn m(&self) -> &CollectionManager {
        self.m.as_ref().expect("open")
    }

    fn create(&self, schema: Value) {
        self.m().create(schema).expect("create");
    }

    /// Each line's result of an import of `docs` with `action`.
    fn write(&self, coll: &str, action: &str, docs: &[Value], dirty_values: &str) -> Vec<Value> {
        let mut lines: Vec<String> = docs.iter().map(Value::to_string).collect();
        let mut opts = ImportOptions::new(IndexOperation::parse(action));
        opts.dirty_values = dirty_values.to_string();
        self.m().get(coll).expect("collection").add_many(&mut lines, "", &opts, self.m());
        lines.iter().map(|l| serde_json::from_str(l).expect("result line")).collect()
    }

    fn search(&self, coll: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let mut p: BTreeMap<String, String> = std::iter::once(("collection", coll))
            .chain(params.iter().copied())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.m().do_search_in_place(&mut p, &Map::new()).map_err(|e| format!("{} {}", e.code, e.message))
    }

    /// A result's hit ids, sorted.
    fn ids_of(&self, r: &Value) -> Vec<String> {
        let mut v: Vec<String> = r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect();
        v.sort();
        v
    }

    fn ids(&self, coll: &str, params: &[(&str, &str)]) -> Vec<String> {
        let r = self
            .search(coll, &[params, &[("q", "*"), ("per_page", "250")]].concat())
            .unwrap_or_else(|e| panic!("{params:?}: {e}"));
        let mut v: Vec<String> = r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect();
        v.sort();
        v
    }
}

/// typesense#3196: one value between backticks is a prefix when it ends with `*`, as a list's are.
#[test]
fn a_prefix_between_backticks() {
    let fx = Fx::new("3196");
    fx.create(json!({"name": "b", "fields": [{"name": "brandName", "type": "string"}]}));
    let docs: Vec<Value> = ["KATA", "KATB", "KATC", "DOG"].iter().map(|b| json!({"id": b, "brandName": b})).collect();
    fx.write("b", "create", &docs, "");
    for f in ["brandName:KAT*", "brandName:`KAT*`", "brandName:[`KAT*`]"] {
        assert_eq!(fx.ids("b", &[("filter_by", f)]), ["KATA", "KATB", "KATC"], "{f}");
    }
}

/// typesense#3107: a backtick left open is refused, not taken as the rest of the filter.
#[test]
fn an_unclosed_backtick_is_refused() {
    let fx = Fx::new("3107");
    fx.create(json!({"name": "c", "fields": [{"name": "name", "type": "string"}, {"name": "age", "type": "int32"}]}));
    fx.write("c", "create", &[json!({"id": "1", "name": "foo age 1", "age": 1})], "");
    let e = fx.search("c", &[("q", "*"), ("filter_by", "name: `foo && age: 1")]).expect_err("refused");
    assert_eq!(e, "400 Could not parse the filter query: unbalanced backticks.");
}

/// typesense#2803: an integer outside int32's range is refused in an int32 field (and an int32[] one), or dropped
/// from an optional field under `coerce_or_drop`; v31 stored it, and its filters then refused it.
#[test]
fn int32_values_outside_its_range_are_refused() {
    let fx = Fx::new("2803");
    fx.create(json!({"name": "c", "fields": [
        {"name": "n", "type": "int32", "optional": true},
        {"name": "ns", "type": "int32[]", "optional": true}]}));
    let r = fx.write(
        "c",
        "create",
        &[
            json!({"id": "1", "n": 1_740_000_000_000u64}),
            json!({"id": "2", "n": -2_147_483_649i64}),
            json!({"id": "3", "ns": [1, 3_000_000_000u64]}),
        ],
        "",
    );
    for (i, line) in r.iter().enumerate() {
        assert_eq!(line["success"], json!(false), "{i}: {line}");
        assert!(line["error"].as_str().is_some_and(|e| e.contains("is outside the range of int32")), "{line}");
    }
    let r = fx.write(
        "c",
        "create",
        &[
            json!({"id": "4", "n": i64::from(i32::MAX), "ns": [i64::from(i32::MIN)]}),
            json!({"id": "5", "n": 1_740_000_000_000u64}),
        ],
        "coerce_or_drop",
    );
    assert!(r.iter().all(|l| l["success"] == json!(true)), "{r:?}");
    assert_eq!(fx.ids("c", &[("filter_by", "n:>0")]), ["4"]);
}

/// typesense#2852: a null in an optional reference inside an object array is a missing value, not an error.
#[test]
fn a_null_optional_nested_reference_is_missing() {
    let fx = Fx::new("2852");
    fx.create(json!({"name": "assets", "fields": [{"name": "name", "type": "string"}]}));
    fx.write("assets", "create", &[json!({"id": "a1", "name": "one"})], "");
    fx.create(json!({"name": "items", "enable_nested_fields": true, "fields": [
        {"name": "title", "type": "string"},
        {"name": "related", "type": "object[]", "optional": true},
        {"name": "related.kind", "type": "string[]", "optional": true},
        {"name": "related.child", "type": "string[]", "reference": "assets.id", "optional": true}]}));
    let r = fx.write(
        "items",
        "create",
        &[json!({"id": "1", "title": "x", "related": [{"kind": "a", "child": null}, {"kind": "b", "child": "a1"}]})],
        "",
    );
    assert_eq!(r[0]["success"], json!(true), "{r:?}");
    let r =
        fx.write("items", "update", &[json!({"id": "1", "title": "y", "related": [{"kind": "a", "child": null}]})], "");
    assert_eq!(r[0]["success"], json!(true), "{r:?}");
    let c = fx.m().get("items").expect("collection");
    let n = c
        .update_matching_filter(
            "id:=1",
            &json!({"related": [{"kind": "c", "child": null}]}).to_string(),
            "",
            true,
            40,
            fx.m(),
        )
        .expect("patch");
    assert_eq!(n["num_updated"], json!(1));
}

/// typesense#3193: excluding an object array's parent leaves it out of the hits, not `[{}, {}]`.
#[test]
fn excluding_an_object_arrays_parent_removes_it() {
    let fx = Fx::new("3193");
    fx.create(json!({"name": "p", "enable_nested_fields": true, "fields": [
        {"name": "title", "type": "string"}, {"name": "variants", "type": "object[]"}]}));
    fx.write(
        "p",
        "create",
        &[json!({"id": "1", "title": "shirt", "variants": [{"size": "S", "sku": "a"}, {"size": "M", "sku": "b"}]})],
        "",
    );
    let r = fx.search("p", &[("q", "*"), ("exclude_fields", "variants")]).expect("search");
    let doc = &r["hits"][0]["document"];
    assert!(doc.get("variants").is_none() && doc["title"] == json!("shirt"), "{doc}");
    let r = fx.search("p", &[("q", "*"), ("exclude_fields", "variants.size")]).expect("search");
    assert_eq!(r["hits"][0]["document"]["variants"], json!([{"sku": "a"}, {"sku": "b"}]));
}

/// typesense#2991: an object filter compares every token of a string value (v31 the first only: `New York` matched
/// `New Jersey`, `es-MX` matched `es-ES`); a trailing `*` makes the last token a prefix, `*…*` a run inside.
#[test]
fn object_filters_compare_every_token() {
    let fx = Fx::new("2991");
    fx.create(json!({"name": "l", "enable_nested_fields": true, "token_separators": ["-", "_", "/"], "fields": [
        {"name": "title", "type": "string"},
        {"name": "active", "type": "object[]"},
        {"name": "active.locale", "type": "string[]", "optional": true},
        {"name": "active.actived", "type": "string[]", "optional": true}]}));
    fx.write("l", "create", &[
        json!({"id": "both", "title": "Both Active", "active": [{"locale": "es-ES", "actived": "true"}, {"locale": "es-MX", "actived": "true"}]}),
        json!({"id": "mx-off", "title": "MX Inactive", "active": [{"locale": "es-ES", "actived": "true"}, {"locale": "es-MX", "actived": "false"}]}),
        json!({"id": "es", "title": "ES Only", "active": [{"locale": "es-ES", "actived": "true"}]}),
    ], "");
    assert_eq!(fx.ids("l", &[("filter_by", "active.{locale:=es-MX && actived:=true}")]), ["both"]);
    fx.create(json!({"name": "a", "enable_nested_fields": true, "fields": [
        {"name": "addr", "type": "object[]"}, {"name": "addr.city", "type": "string[]", "infix": true}, {"name": "addr.primary", "type": "bool[]"}]}));
    fx.write("a", "create", &[
        json!({"id": "1", "addr": [{"city": "New York", "primary": false}, {"city": "New Jersey", "primary": true}]}),
        json!({"id": "2", "addr": [{"city": "New York", "primary": true}]}),
    ], "");
    assert_eq!(fx.ids("a", &[("filter_by", "addr.{city:=`New York` && primary:=true}")]), ["2"]);
    assert_eq!(fx.ids("a", &[("filter_by", "addr.{city:`New York` && primary:=true}")]), ["2"]);
    assert_eq!(fx.ids("a", &[("filter_by", "addr.{city:`New Jer*` && primary:=true}")]), ["1"]);
    assert_eq!(fx.ids("a", &[("filter_by", "addr.{city:*ersey* && primary:=true}")]), ["1"]);
}

/// typesense#2947: dropping a dynamic field (`facetAttributes.*`) drops the fields it made, not the declared children
/// nor the objects whose names start alike (`facetAttributesList`), and it survives a restart (the schema keeps which
/// pattern made a field).
#[test]
fn dropping_a_wildcard_drops_the_fields_it_made_only() {
    let fx = Fx::new("2947");
    fx.create(json!({"name": "c", "enable_nested_fields": true, "fields": [
        {"name": "facetAttributes", "type": "object", "optional": true},
        {"name": "facetAttributes.*", "type": "string[]", "facet": true, "optional": true},
        {"name": "facetAttributes.menuBusca", "type": "string[]", "facet": true, "optional": true},
        {"name": "facetAttributesList", "type": "object", "optional": true},
        {"name": "facetAttributesList.key", "type": "string", "facet": true, "optional": true},
        {"name": "facetAttributesList.value", "type": "string", "facet": true, "optional": true},
        {"name": "name", "type": "string"}]}));
    let r = fx.write(
        "c",
        "create",
        &[json!({"id": "1", "name": "a",
        "facetAttributes": {"menuBusca": ["x"], "color": ["red"]},
        "facetAttributesList": {"key": "k", "value": "v"}})],
        "",
    );
    assert_eq!(r[0]["success"], json!(true), "{r:?}");
    let names = |fx: &Fx| -> Vec<String> {
        let s = fx.m().get("c").expect("collection").summary_json();
        s["fields"].as_array().expect("fields").iter().map(|f| f["name"].as_str().expect("name").to_string()).collect()
    };
    assert!(names(&fx).contains(&"facetAttributes.color".to_string()), "{:?}", names(&fx));
    let mut payload = json!({"fields": [{"name": "facetAttributes.*", "drop": true}]});
    fx.m().alter_collection("c", &mut payload).expect("alter");
    let left = names(&fx);
    for kept in [
        "facetAttributes",
        "facetAttributes.menuBusca",
        "facetAttributesList",
        "facetAttributesList.key",
        "facetAttributesList.value",
        "name",
    ] {
        assert!(left.contains(&kept.to_string()), "{kept} dropped: {left:?}");
    }
    assert!(!left.iter().any(|n| n == "facetAttributes.*" || n == "facetAttributes.color"), "{left:?}");
    assert!(
        !fx.m().get("c").expect("collection").summary_json().to_string().contains("from_dynamic"),
        "the API does not show it"
    );
}

/// typesense#3140 (still open): an alter the schema check refuses changes nothing, so the next alter goes through
/// and what it adds is still there after a restart.
#[test]
fn a_refused_alter_changes_nothing() {
    let mut fx = Fx::new("3140");
    fx.create(json!({"name": "probe", "enable_nested_fields": true, "default_sorting_field": "n", "fields": [
        {"name": "title", "type": "string"},
        {"name": "n", "type": "int64"},
        {"name": "tags", "type": "object[]", "optional": true},
        {"name": "tags.updated_at", "type": "int64[]", "optional": true}]}));
    let r = fx.write(
        "probe",
        "create",
        &[json!({"id": "1", "title": "x", "n": 1, "tags": [{"updated_at": 1700000000}]})],
        "",
    );
    assert_eq!(r[0]["success"], json!(true), "{r:?}");
    let field = |fx: &Fx, name: &str| -> Option<Value> {
        let s = fx.m().get("probe").expect("collection").summary_json();
        s["fields"].as_array().expect("fields").iter().find(|f| f["name"] == name).cloned()
    };

    let mut sortable = json!({"fields": [
        {"name": "tags.updated_at", "drop": true},
        {"name": "tags.updated_at", "type": "int64[]", "optional": true, "sort": true}]});
    let e = fx.m().alter_collection("probe", &mut sortable).expect_err("an int64[] field can't be sortable");
    assert_eq!((e.code, e.message.as_str()), (400, "Field `tags.updated_at` cannot be a sortable field."));
    assert_eq!(field(&fx, "tags.updated_at").expect("kept")["sort"], json!(false));

    let mut unrelated = json!({"fields": [{"name": "video_url", "type": "string", "optional": true}]});
    fx.m().alter_collection("probe", &mut unrelated).expect("the next alter");
    let r = fx.write("probe", "upsert", &[json!({"id": "2", "title": "y", "n": 2, "video_url": "abc"})], "");
    assert_eq!(r[0]["success"], json!(true), "{r:?}");
    // The default sorting field can still be dropped: the check sees the schema the drop leaves.
    let mut drop_default = json!({"fields": [{"name": "n", "drop": true}]});
    fx.m().alter_collection("probe", &mut drop_default).expect("drop the default sorting field");

    fx.restart();
    assert!(field(&fx, "video_url").is_some(), "the field added after the refused alter was lost on restart");
    assert_eq!(field(&fx, "tags.updated_at").expect("kept")["sort"], json!(false));
    assert!(field(&fx, "n").is_none());
    let r = fx.search("probe", &[("q", "abc"), ("query_by", "video_url")]).expect("search");
    assert_eq!(fx.ids_of(&r), vec!["2".to_string()]);
}

/// typesense#3129: a synonym's words far apart (outside the proximity window) do not count as the whole synonym,
/// so the exact match ranks first; adjacent, the synonym scores as the direct match.
#[test]
fn a_spread_out_synonym_match_does_not_outrank_an_exact_one() {
    for distance in [1usize, 9, 10, 11, 20] {
        let fx = Fx::new(&format!("3129-{distance}"));
        fx.create(json!({"name": "s", "fields": [{"name": "title", "type": "string"}]}));
        fx.m()
            .synonym_sets()
            .upsert_set("index", &json!([{"id": "potato", "synonyms": ["sweet potato", "sweet potatoes"]}]))
            .expect("set");
        fx.m().update_collection_synonym_sets("s", vec!["index".to_string()], true).expect("link");
        let far = format!("sweet{} potatoes", " filler".repeat(distance - 1));
        fx.write(
            "s",
            "create",
            &[json!({"id": "exact", "title": "sweet potato"}), json!({"id": "far", "title": far})],
            "",
        );
        for demote in ["false", "true"] {
            let r = fx
                .search(
                    "s",
                    &[
                        ("q", "sweet potato"),
                        ("query_by", "title"),
                        ("num_typos", "0"),
                        ("prefix", "false"),
                        ("drop_tokens_threshold", "0"),
                        ("split_join_tokens", "off"),
                        ("prioritize_exact_match", "true"),
                        ("prioritize_token_position", "false"),
                        ("demote_synonym_match", demote),
                    ],
                )
                .expect("search");
            let hits = r["hits"].as_array().expect("hits");
            assert_eq!(hits.len(), 2, "{r}");
            if distance == 1 && demote == "false" {
                assert_eq!(hits[0]["text_match"], hits[1]["text_match"], "distance {distance}: {r}");
            } else {
                assert_eq!(hits[0]["document"]["id"], json!("exact"), "distance {distance} demote {demote}: {r}");
            }
        }
    }
}

/// typesense#3210 (still open): the tokens a split or a join makes go through the search's stopwords as the typed ones
/// do. `zoeken`, split into `zoek en` with `en` a stopword, searches `zoek`: `en` is neither matched nor highlighted.
#[test]
fn a_split_query_word_leaves_out_its_stopwords() {
    let fx = Fx::new("3210");
    fx.m().upsert_stopword_set("stopwords_nl", &json!({"stopwords": ["en"], "locale": "nl"})).expect("stopwords");
    fx.create(json!({"name": "s", "fields": [{"name": "title", "type": "string"}]}));
    fx.write(
        "s",
        "create",
        &[json!({"id": "1", "title": "opleiding zoeken"}), json!({"id": "2", "title": "opleiding zoek en vind"})],
        "",
    );
    // Each hit's highlighted tokens, by id.
    let matched = |q: &str, stopwords: bool| -> BTreeMap<String, Vec<String>> {
        let mut params =
            vec![("q", q), ("query_by", "title"), ("split_join_tokens", "always"), ("highlight_fields", "title")];
        if stopwords {
            params.push(("stopwords", "stopwords_nl"));
        }
        let r = fx.search("s", &params).unwrap_or_else(|e| panic!("{q}: {e}"));
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| {
                let tokens = h["highlight"]["title"]["matched_tokens"].as_array().cloned().unwrap_or_default();
                let tokens = tokens.iter().map(|t| t.as_str().expect("token").to_string()).collect();
                (h["document"]["id"].as_str().expect("id").to_string(), tokens)
            })
            .collect()
    };
    let split = matched("opleiding zoeken", true);
    assert_eq!(split.get("1").map(Vec::as_slice), Some(&["opleiding".to_string(), "zoeken".to_string()][..]));
    assert_eq!(split.get("2").map(Vec::as_slice), Some(&["opleiding".to_string(), "zoek".to_string()][..]));
    // Typed, the stopword was already out of the query.
    let typed = matched("opleiding en zoek", true);
    assert!(typed.values().all(|t| !t.iter().any(|w| w == "en")), "{typed:?}");
    // Without a stopword set the split keeps both of its halves.
    let plain = matched("opleiding zoeken", false);
    assert!(plain.get("2").is_some_and(|t| t.iter().any(|w| w == "en")), "{plain:?}");
}

/// typesense#2672 (still open): a quoted phrase's words are stemmed as the field stems, so a phrase finds, excludes
/// and highlights its words in a `stem: true` field; a field that doesn't stem matches the words as typed.
#[test]
fn a_quoted_phrase_matches_a_stemmed_field() {
    let fx = Fx::new("2672");
    fx.create(json!({"name": "s", "fields": [
        {"name": "title", "type": "string", "stem": true},
        {"name": "plain", "type": "string"}]}));
    let docs: Vec<Value> = [
        ("1", "The Reserve Bank raised rates"),
        ("2", "reserve banks cut rates"),
        ("3", "the bank kept its reserve"),
        ("4", "rates held"),
    ]
    .iter()
    .map(|(id, t)| json!({"id": id, "title": t, "plain": t}))
    .collect();
    fx.write("s", "create", &docs, "");
    let found = |q: &str, field: &str| -> Vec<String> {
        let r = fx.search("s", &[("q", q), ("query_by", field)]).unwrap_or_else(|e| panic!("{q}: {e}"));
        fx.ids_of(&r)
    };
    assert_eq!(found("\"reserve bank\"", "title"), ["1", "2"]);
    assert_eq!(found("\"reserve banks\"", "title"), ["1", "2"]);
    assert_eq!(found("\"banks\"", "title"), ["1", "2", "3"]);
    assert_eq!(found("rates \"reserve bank\"", "title"), ["1", "2"]);
    assert_eq!(found("rates -\"reserve bank\"", "title"), ["4"]);
    assert_eq!(found("\"reserve bank\"", "plain"), ["1"]);
    assert_eq!(found("\"reserve banks\"", "plain"), ["2"]);
    assert_eq!(found("rates -\"reserve bank\"", "plain"), ["2", "4"]);
    let r =
        fx.search("s", &[("q", "\"reserve bank\""), ("query_by", "title"), ("filter_by", "id:=1")]).expect("highlight");
    assert_eq!(
        r["hits"][0]["highlight"]["title"]["snippet"],
        "The <mark>Reserve</mark> <mark>Bank</mark> raised rates"
    );
}

/// typesense#3118: a stemming dictionary's word with accents stems the token the tokenizer makes of it (lowercased,
/// transliterated), on the default locale, so both spellings reach the root; ambiguous normalized words keep neither.
#[test]
fn a_dictionary_word_with_accents_stems_its_normalized_token() {
    let fx = Fx::new("3118");
    fx.m().stemming().upsert("d", &[json!({"word": "mjólkina", "root": "mjólk"}).to_string()]).expect("dictionary");
    fx.create(json!({"name": "c", "fields": [{"name": "t", "type": "string", "stem_dictionary": "d"}]}));
    fx.write("c", "create", &[json!({"id": "1", "t": "mjólk"}), json!({"id": "2", "t": "mjólkina"})], "");
    let found = |q: &str| fx.search("c", &[("q", q), ("query_by", "t")]).expect("search")["found"].clone();
    assert_eq!(found("mjólk"), json!(2));
    assert_eq!(found("mjólkina"), json!(2));
    // Two words that normalize alike with different roots: neither is taken from the normalized form.
    fx.m()
        .stemming()
        .upsert(
            "e",
            &[
                json!({"word": "Résumé", "root": "cv"}).to_string(),
                json!({"word": "résumé", "root": "continue"}).to_string(),
                json!({"word": "Café", "root": "coffee"}).to_string(),
            ],
        )
        .expect("dictionary");
    assert_eq!(fx.m().stemming().root("e", "résumé").as_deref(), Some("continue"));
    assert_eq!(fx.m().stemming().root("e", "resume"), None);
    assert_eq!(fx.m().stemming().root("e", "cafe").as_deref(), Some("coffee"));
}

/// Variants grouped by product, each with stock and price rows that reference the variant (typesense#2877).
fn variants_with_stock_and_prices(fx: &Fx) {
    fx.create(json!({"name": "Variants", "fields": [
        {"name": "product_id", "type": "string", "facet": true},
        {"name": "color", "type": "string", "facet": true}]}));
    let variants =
        [("v1", "p1", "Red"), ("v2", "p1", "Green"), ("v3", "p2", "Pink"), ("v4", "p2", "Gold"), ("v5", "p3", "Black")];
    let docs: Vec<Value> = variants.iter().map(|(id, p, c)| json!({"id": id, "product_id": p, "color": c})).collect();
    fx.write("Variants", "create", &docs, "");
    fx.create(json!({"name": "Price", "fields": [
        {"name": "variant_id", "type": "string", "reference": "Variants.id"},
        {"name": "salePrice", "type": "float", "facet": true, "sort": true},
        {"name": "priceListId", "type": "string"}]}));
    let prices = [
        ("v1-p1", "v1", 10),
        ("v2-p1", "v2", 15),
        ("v3-p1", "v3", 20),
        ("v4-p1", "v4", 200),
        ("v4-p2", "v4", 10),
        ("v5-p1", "v5", 75),
    ];
    let docs: Vec<Value> = prices
        .iter()
        .map(|(id, v, p)| json!({"id": id, "variant_id": v, "salePrice": p, "priceListId": "B2B-BE"}))
        .collect();
    fx.write("Price", "create", &docs, "");
    fx.create(json!({"name": "Stock", "fields": [
        {"name": "variant_id", "type": "string", "reference": "Variants.id"},
        {"name": "inStock", "type": "bool", "facet": true, "sort": true},
        {"name": "stockLocation", "type": "string", "facet": true, "sort": true}]}));
    let stock = [
        ("v1-s1", "v1", true, "BE"),
        ("v1-s2", "v1", false, "FR"),
        ("v2-s1", "v2", false, "BE"),
        ("v2-s2", "v2", false, "FR"),
        ("v3-s1", "v3", true, "BE"),
        ("v3-s2", "v3", true, "FR"),
        ("v4-s1", "v4", true, "BE"),
        ("v4-s2", "v4", true, "FR"),
        ("v5-s1", "v5", false, "BE"),
    ];
    let docs: Vec<Value> = stock
        .iter()
        .map(|(id, v, s, l)| json!({"id": id, "variant_id": v, "inStock": s, "stockLocation": l}))
        .collect();
    fx.write("Stock", "create", &docs, "");
}

/// A facet's counts as value → count.
fn facet_counts(r: &Value, field: &str) -> BTreeMap<String, u64> {
    let facet = r["facet_counts"].as_array().expect("facet_counts").iter().find(|f| f["field_name"] == field);
    let facet = facet.unwrap_or_else(|| panic!("no facet {field} in {}", r["facet_counts"]));
    facet["counts"]
        .as_array()
        .expect("counts")
        .iter()
        .map(|c| (c["value"].as_str().expect("value").to_string(), c["count"].as_u64().expect("count")))
        .collect()
}

/// typesense#2877: under group_by, a reference facet counts the groups of the documents that reference its values,
/// as a facet of the collection's own field does, not the referenced documents.
#[test]
fn a_reference_facet_under_group_by_counts_groups() {
    let fx = Fx::new("2877");
    variants_with_stock_and_prices(&fx);
    let grouped = |facet_by: &str| {
        fx.search(
            "Variants",
            &[
                ("q", "*"),
                ("filter_by", "id:* || $Price(priceListId:=B2B-BE) || $Stock(id:*)"),
                ("group_by", "product_id"),
                ("group_limit", "10"),
                ("per_page", "10"),
                ("facet_by", facet_by),
            ],
        )
        .expect("search")
    };
    let r = grouped("$Stock(inStock, stockLocation)");
    assert_eq!(r["found"], 3);
    assert_eq!(r["grouped_hits"].as_array().expect("groups").len(), 3);
    let want = |pairs: &[(&str, u64)]| pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>();
    assert_eq!(facet_counts(&r, "$Stock(inStock)"), want(&[("true", 2), ("false", 2)]));
    assert_eq!(facet_counts(&r, "$Stock(stockLocation)"), want(&[("BE", 3), ("FR", 2)]));
    let r = grouped("$Price(salePrice(lt18:[,18], from18to35:[18,35], gt35:[35,]))");
    assert_eq!(facet_counts(&r, "$Price(salePrice)"), want(&[("lt18", 2), ("from18to35", 1), ("gt35", 2)]));
}

/// typesense#2877: a facet query names a reference facet as `facet_by` does.
#[test]
fn a_facet_query_on_a_reference_facet() {
    let fx = Fx::new("2877q");
    variants_with_stock_and_prices(&fx);
    let r = fx
        .search(
            "Variants",
            &[
                ("q", "*"),
                ("filter_by", "id:* || $Stock(id:*)"),
                ("group_by", "product_id"),
                ("group_limit", "10"),
                ("per_page", "0"),
                ("facet_by", "$Stock(stockLocation)"),
                ("facet_query", "$Stock(stockLocation): B"),
            ],
        )
        .expect("search");
    let facets = r["facet_counts"].as_array().expect("facet_counts");
    assert_eq!(facets.len(), 1);
    assert_eq!(facets[0]["field_name"], "$Stock(stockLocation)");
    let counts = facets[0]["counts"].as_array().expect("counts");
    assert_eq!(counts.len(), 1, "{counts:?}");
    assert_eq!(counts[0]["value"], "BE");
    assert_eq!(counts[0]["count"], 3);
    assert_eq!(counts[0]["highlighted"], "<mark>B</mark>E");
}

/// Thai words with SARA AM (U+0E33) in several places, and one without.
const THAI_TERMS: [&str; 9] = ["น้ำหอม", "ทำงาน", "คำถาม", "กำลัง", "บำรุง", "สำหรับ", "น้ำ", "กำไล", "ชาแนล"];

/// typesense#3026: a Thai query word is matched as it was indexed; the query's tokens are not segmented a second time
/// (Thai normalization decomposes SARA AM, and the second segmentation splits the word there).
#[test]
fn a_thai_query_matches_its_indexed_words() {
    let fx = Fx::new("3026");
    fx.create(json!({"name": "th", "fields": [{"name": "t", "type": "string", "locale": "th"}]}));
    let docs: Vec<Value> = THAI_TERMS.iter().enumerate().map(|(i, t)| json!({"id": i.to_string(), "t": t})).collect();
    fx.write("th", "create", &docs, "");
    let exact = [
        ("query_by", "t"),
        ("num_typos", "0"),
        ("prefix", "false"),
        ("drop_tokens_threshold", "0"),
        ("split_join_tokens", "off"),
    ];
    for (i, t) in THAI_TERMS.iter().enumerate() {
        let r = fx.search("th", &[&[("q", *t)][..], &exact].concat()).expect("search");
        let ids: Vec<&Value> = r["hits"].as_array().expect("hits").iter().map(|h| &h["document"]["id"]).collect();
        assert!(ids.contains(&&json!(i.to_string())), "{t}: {r}");
    }
    fx.write("th", "create", &[json!({"id": "p0", "t": "น้ำหอม ชาแนล"}), json!({"id": "p1", "t": "น้ำหอม ลิปสติก"})], "");
    let r = fx.search("th", &[&[("q", "\"น้ำหอม ชาแนล\"")][..], &exact].concat()).expect("search");
    assert_eq!(fx.ids_of(&r), ["p0"], "{r}");
}

/// typesense#3026: a Thai synonym term is reached from a query of it.
#[test]
fn a_thai_synonym_term_is_reached() {
    let fx = Fx::new("3026s");
    fx.create(json!({"name": "th", "fields": [{"name": "t", "type": "string", "locale": "th"}]}));
    fx.m().update_collection_synonym_sets("th", vec!["index".to_string()], true).ok();
    fx.write("th", "create", &[json!({"id": "0", "t": "item zmk"})], "");
    for (i, t) in THAI_TERMS.iter().enumerate() {
        fx.m()
            .synonym_sets()
            .upsert_set("index", &json!([{"id": format!("syn-{i}"), "synonyms": [t, "zmk"], "locale": "th"}]))
            .expect("set");
        fx.m().update_collection_synonym_sets("th", vec!["index".to_string()], true).expect("link");
        let r = fx
            .search(
                "th",
                &[
                    ("q", *t),
                    ("query_by", "t"),
                    ("num_typos", "0"),
                    ("prefix", "false"),
                    ("drop_tokens_threshold", "0"),
                ],
            )
            .expect("search");
        assert_eq!(fx.ids_of(&r), ["0"], "{t}: {r}");
    }
}

/// An OpenAI-compatible embeddings service on a local port: 3-dimension vectors; the Azure deployment path, ada-002
/// and `fixed-size-embedder` refuse `dimensions` as OpenAI does. Every request's path and body is kept.
/// Every request an embeddings service was sent: its path and JSON body.
type Requests = Arc<std::sync::Mutex<Vec<(String, Value)>>>;

fn fixed_size_embedding_service() -> (String, Requests) {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut first = String::new();
            reader.read_line(&mut first).expect("request line");
            let path = first.split(' ').nth(1).unwrap_or("").split('?').next().unwrap_or("").to_string();
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).expect("header");
                let l = line.trim_end().to_ascii_lowercase();
                if l.is_empty() {
                    break;
                }
                if let Some(v) = l.strip_prefix("content-length:") {
                    len = v.trim().parse().expect("length");
                }
            }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).expect("body");
            let req: Value = serde_json::from_slice(&body).expect("json");
            let fixed = path.contains("/openai/deployments/")
                || req["model"] == "text-embedding-ada-002"
                || req["model"] == "fixed-size-embedder";
            let (status, res) = if fixed && req.get("dimensions").is_some() {
                (
                    400,
                    json!({"error": {"message": "This model does not support specifying dimensions.", "type": "invalid_request_error"}}),
                )
            } else {
                let n = req["input"].as_array().map_or(1, Vec::len);
                let data: Vec<Value> =
                    (0..n).map(|i| json!({"index": i, "embedding": [0.1 + i as f64, 0.2, 0.3]})).collect();
                (200, json!({"object": "list", "data": data}))
            };
            kept.lock().expect("lock").push((path, req));
            let out = res.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
                out.len()
            );
        }
    });
    (url, seen)
}

/// typesense#3123: after a restart, a remote model whose dimensions came from the model itself is not sent
/// `dimensions` (fixed-size models refuse it); one given `num_dim` still is.
#[test]
fn a_model_sized_embedding_field_sends_no_dimensions_after_a_restart() {
    let mut fx = Fx::new("3123");
    let (url, seen) = fixed_size_embedding_service();
    let azure = format!("{url}/openai/deployments/ada-002/embeddings?api-version=2024-06-01");
    let fields = [
        ("ada", json!({"model_name": "openai/text-embedding-ada-002", "api_key": "k", "url": url}), None),
        ("fixed", json!({"model_name": "openai/fixed-size-embedder", "api_key": "k", "url": url}), None),
        ("azure", json!({"model_name": "azure/ada-002-deployment", "api_key": "k", "url": azure}), None),
        ("small", json!({"model_name": "openai/text-embedding-3-small", "api_key": "k", "url": url}), Some(3)),
    ];
    for (name, model_config, num_dim) in &fields {
        let mut embedding =
            json!({"name": "embedding", "type": "float[]", "embed": {"from": ["title"], "model_config": model_config}});
        if let Some(n) = num_dim {
            embedding["num_dim"] = json!(n);
        }
        fx.create(json!({"name": name, "fields": [{"name": "title", "type": "string"}, embedding]}));
        let lines = fx.write(name, "create", &[json!({"id": "0", "title": format!("{name} before")})], "");
        assert_eq!(lines[0]["success"], true, "{name}: {lines:?}");
    }
    fx.restart();
    seen.lock().expect("lock").clear();
    // The mark is kept in the stored schema only.
    let summary = fx.m().get("fixed").expect("collection").summary_json();
    assert!(!summary.to_string().contains("num_dim_from_model"), "{summary}");
    for (name, _, _) in &fields {
        let lines = fx.write(name, "create", &[json!({"id": "1", "title": format!("{name} after")})], "");
        assert_eq!(lines[0]["success"], true, "{name}: {lines:?}");
        let r = fx
            .search(
                name,
                &[("q", &format!("{name} query after restart")), ("query_by", "embedding"), ("prefix", "false")],
            )
            .expect("search");
        assert_eq!(r["found"], 2, "{name}: {r}");
    }
    let seen = seen.lock().expect("lock");
    assert_eq!(seen.len(), 8, "one import and one query a collection: {seen:?}");
    for (path, req) in seen.iter() {
        let custom = req["model"] == "text-embedding-3-small";
        assert_eq!(req.get("dimensions").cloned(), custom.then(|| json!(3)), "{path} {req}");
    }
}

/// typesense#2653: a declared `auto` field takes its type from the first document, once (not a second field next to
/// the `auto` one), and a declared nested `auto` child keeps its own properties (its facet).
#[test]
fn a_declared_auto_field_resolves_in_place() {
    let fx = Fx::new("2653");
    fx.create(json!({"name": "t", "enable_nested_fields": true, "fields": [
        {"name": "product", "type": "auto"},
        {"name": "title", "type": "auto"},
        {"name": "description", "type": "string"},
        {"name": "nested.price", "type": "auto", "facet": true},
        {"name": ".*", "type": "auto"}]}));
    let fields =
        |fx: &Fx| fx.m().get("t").expect("collection").summary_json()["fields"].as_array().expect("fields").clone();
    assert_eq!(fields(&fx).len(), 5);
    let lines = fx.write(
        "t",
        "create",
        &[json!({"id": "0", "product": "Running Shoes", "title": "Nike Shoes", "description": "A nice pair of running shoes.", "nested": {"price": 100}})],
        "",
    );
    assert_eq!(lines[0]["success"], true, "{lines:?}");
    let f = fields(&fx);
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().expect("name")).collect();
    // The parent `nested` object is added; each declared field once.
    assert_eq!(f.len(), 6, "{names:?}");
    let price = f.iter().find(|x| x["name"] == "nested.price").expect("nested.price");
    assert_eq!((&price["type"], &price["facet"]), (&json!("int64"), &json!(true)), "{price}");
    for name in ["product", "title"] {
        let x: Vec<&Value> = f.iter().filter(|x| x["name"] == name).collect();
        assert_eq!(x.len(), 1, "{name}: {names:?}");
        assert_eq!(x[0]["type"], "string", "{name}");
    }
    assert_eq!(fx.ids("t", &[("filter_by", "nested.price: 100")]), ["0"]);
    let r = fx.search("t", &[("q", "*"), ("facet_by", "nested.price")]).expect("search");
    assert_eq!(facet_counts(&r, "nested.price"), BTreeMap::from([("100".to_string(), 1)]));
}

/// typesense#2653: when the document that resolved a declared `auto` field fails, the declaration comes back, so the
/// next document still resolves it.
#[test]
fn a_failed_document_puts_its_auto_declaration_back() {
    let fx = Fx::new("2653f");
    fx.create(json!({"name": "t", "fields": [
        {"name": "score", "type": "auto"},
        {"name": "must", "type": "string"}]}));
    let fields = |fx: &Fx| -> Vec<(String, String)> {
        fx.m().get("t").expect("collection").summary_json()["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .map(|f| (f["name"].as_str().expect("name").to_string(), f["type"].as_str().expect("type").to_string()))
            .collect()
    };
    let declared = vec![("score".to_string(), "auto".to_string()), ("must".to_string(), "string".to_string())];
    let lines = fx.write("t", "create", &[json!({"id": "0", "score": 5})], "");
    assert_eq!(lines[0]["success"], false, "{lines:?}");
    assert_eq!(fields(&fx), declared);
    let lines = fx.write("t", "create", &[json!({"id": "1", "score": "five", "must": "x"})], "");
    assert_eq!(lines[0]["success"], true, "{lines:?}");
    assert_eq!(
        fields(&fx),
        vec![("must".to_string(), "string".to_string()), ("score".to_string(), "string".to_string())]
    );
}

/// A search with `params`, answered (panics on an error).
fn found(fx: &Fx, coll: &str, params: &[(&str, &str)]) -> Value {
    fx.search(coll, params).unwrap_or_else(|e| panic!("{params:?}: {e}"))
}

fn hit_ids(r: &Value) -> Vec<String> {
    r["hits"].as_array().expect("hits").iter().map(|h| h["document"]["id"].as_str().expect("id").to_string()).collect()
}

/// A collection searched with the synonym set `index` holding `items`.
fn with_synonyms(fx: &Fx, schema: Value, items: Value) {
    let name = schema["name"].as_str().expect("name").to_string();
    fx.create(schema);
    fx.m().synonym_sets().upsert_set("index", &items).expect("set");
    fx.m().update_collection_synonym_sets(&name, vec!["index".to_string()], true).expect("link");
}

/// typesense#3195: with `demote_synonym_match`, the documents holding the query's own words rank above those found
/// through a synonym, also when the synonym's expansion repeats a word (`steel` → `metal` in `steel metal ...`).
#[test]
fn a_demoted_synonym_ranks_below_the_query_itself() {
    let titles = [
        "5 Tier Heavy Steel Metal Storage Shelf",
        "Easy Assembly 5 Tier Heavy Steel Metal Storage Shelf",
        "5 Tier Premium Heavy Metal Storage Shelf",
        "5 Tier Classic Value Metal Storage Shelf",
        "4 Tier Wide Premium Heavy Metal Storage Shelf",
        "5 Tier Super Value Heavy Metal Storage Shelf",
    ];
    for reverse in [false, true] {
        let fx = Fx::new(&format!("3195-{reverse}"));
        with_synonyms(
            &fx,
            json!({"name": "s", "fields": [{"name": "title", "type": "string"}]}),
            json!([{"id": "steel-metal", "root": "steel", "synonyms": ["metal"]}]),
        );
        let mut docs: Vec<Value> =
            titles.iter().enumerate().map(|(i, t)| json!({"id": i.to_string(), "title": t})).collect();
        if reverse {
            docs.reverse();
        }
        fx.write("s", "create", &docs, "");
        let run = |mode: &str, demote: &str, exhaustive: &str, q: &str| {
            found(
                &fx,
                "s",
                &[
                    ("q", q),
                    ("query_by", "title"),
                    ("text_match_type", mode),
                    ("demote_synonym_match", demote),
                    ("num_typos", "0"),
                    ("prefix", "false"),
                    ("drop_tokens_threshold", "0"),
                    ("split_join_tokens", "off"),
                    ("exhaustive_search", exhaustive),
                    ("per_page", "10"),
                ],
            )
        };
        let q = "steel metal storage shelf";
        let baseline = run("max_score", "false", "false", q);
        for h in baseline["hits"].as_array().expect("hits") {
            assert_eq!(h["text_match"], json!(2314894167727147129u64), "{baseline}");
        }
        let direct = |r: &Value| {
            let ids = hit_ids(r);
            assert_eq!(ids.len(), 6, "{r}");
            let n = |s: &String| s.parse::<u32>().expect("id");
            assert!(ids[..2].iter().all(|i| n(i) < 2) && ids[2..].iter().all(|i| n(i) >= 2), "{ids:?}: {r}");
        };
        direct(&run("max_score", "true", "false", "steel storage shelf"));
        for exhaustive in ["false", "true"] {
            for mode in ["max_score", "max_weight", "sum_score"] {
                let r = run(mode, "true", exhaustive, q);
                direct(&r);
                if mode == "max_score" && exhaustive == "false" {
                    let h = &r["hits"][0];
                    assert_eq!(h["text_match"], json!(2314894167592929401u64), "{r}");
                    assert_eq!(h["text_match_info"]["best_field_score"], "4419510927361", "{r}");
                    assert_eq!(h["text_match_info"]["tokens_matched"], 4);
                    assert_eq!(h["text_match_info"]["num_tokens_dropped"], 0);
                    assert_eq!(h["text_match_info"]["typo_prefix_score"], 0);
                }
            }
        }
    }
}

/// typesense#3195: a synonym that matches nothing changes no score of the query's own matches, under every
/// `text_match_type` with field weights.
#[test]
fn an_unmatched_synonym_leaves_weighted_scores_alone() {
    let fx = Fx::new("3195w");
    let fields: Vec<Value> = (1..=5).map(|i| json!({"name": format!("f{i}"), "type": "string"})).collect();
    with_synonyms(&fx, json!({"name": "w", "fields": fields}), json!([]));
    let spaced = |first: &str, last: &str, distance: usize| format!("{first}{} {last}", " filler".repeat(distance - 1));
    let a = json!({"id": "A", "f1": "", "f2": "b", "f3": spaced("a", "c", 11), "f4": "b c filler", "f5": "b c filler"});
    let b = json!({"id": "B", "f1": spaced("a", "b", 9) + &spaced(" filler", "c", 16), "f2": "", "f3": spaced("a", "c", 11), "f4": spaced("b", "c", 10), "f5": spaced("b", "c", 10)});
    fx.write("w", "create", &[a, b], "");
    let run = |mode: &str| {
        found(
            &fx,
            "w",
            &[
                ("q", "a b c"),
                ("query_by", "f4,f5,f3,f2,f1"),
                ("query_by_weights", "15,15,3,2,1"),
                ("text_match_type", mode),
                ("demote_synonym_match", "true"),
                ("num_typos", "0"),
                ("prefix", "false"),
                ("drop_tokens_threshold", "0"),
                ("split_join_tokens", "off"),
                ("prioritize_exact_match", "false"),
                ("prioritize_token_position", "false"),
            ],
        )
    };
    let modes = ["max_score", "max_weight", "sum_score"];
    let scores = |r: &Value| -> Vec<(String, Value)> {
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| (h["document"]["id"].as_str().expect("id").to_string(), h["text_match"].clone()))
            .collect()
    };
    let before: Vec<Vec<(String, Value)>> = modes.iter().map(|m| scores(&run(m))).collect();
    assert_eq!(
        before[2],
        vec![("A".to_string(), json!(575282221154588u64)), ("B".to_string(), json!(575282156667156u64))]
    );
    fx.m().synonym_sets().upsert_set("index", &json!([{"id": "a-d", "root": "a", "synonyms": ["d"]}])).expect("set");
    fx.m().update_collection_synonym_sets("w", vec!["index".to_string()], true).expect("link");
    for (i, m) in modes.iter().enumerate() {
        assert_eq!(scores(&run(m)), before[i], "{m}");
    }
}

/// typesense#3195: in an array, the element holding the query's words ranks above a synonym match and above words
/// split across elements.
#[test]
fn a_demoted_synonym_ranks_below_an_array_element_match() {
    let fx = Fx::new("3195a");
    with_synonyms(
        &fx,
        json!({"name": "a", "fields": [{"name": "title", "type": "string[]"}]}),
        json!([{"id": "steel-metal", "root": "steel", "synonyms": ["metal"]}]),
    );
    fx.write(
        "a",
        "create",
        &[
            json!({"id": "direct", "title": ["5 Tier Heavy Steel Metal Storage Shelf"]}),
            json!({"id": "synonym", "title": ["5 Tier Heavy Metal Storage Shelf"]}),
            json!({"id": "split", "title": ["Steel Metal", "Storage Shelf"]}),
        ],
        "",
    );
    let r = found(
        &fx,
        "a",
        &[
            ("q", "steel metal storage shelf"),
            ("query_by", "title"),
            ("demote_synonym_match", "true"),
            ("num_typos", "0"),
            ("prefix", "false"),
            ("drop_tokens_threshold", "0"),
            ("split_join_tokens", "off"),
        ],
    );
    let ids = hit_ids(&r);
    assert_eq!(ids.len(), 3, "{r}");
    assert_eq!(ids[0], "direct", "{r}");
}

/// typesense#3195: a synonym's dropped-token matches stay synonym matches (demoted), ranked below the query's own
/// matches with as many words.
#[test]
fn a_synonyms_dropped_token_match_stays_demoted() {
    let fx = Fx::new("3195d");
    with_synonyms(
        &fx,
        json!({"name": "d", "fields": [{"name": "title", "type": "string"}]}),
        json!([{"id": "steel-metal", "root": "steel", "synonyms": ["metal"]}]),
    );
    let docs = [
        ("direct-two", "steel storage"),
        ("synonym-two", "metal storage"),
        ("direct-one", "steel"),
        ("synonym-one", "metal"),
    ];
    fx.write("d", "create", &docs.iter().map(|(id, t)| json!({"id": id, "title": t})).collect::<Vec<_>>(), "");
    let run = |demote: &str| {
        found(
            &fx,
            "d",
            &[
                ("q", "steel storage shelf"),
                ("query_by", "title"),
                ("demote_synonym_match", demote),
                ("num_typos", "0"),
                ("prefix", "false"),
                ("drop_tokens_threshold", "0"),
                ("split_join_tokens", "off"),
                ("exhaustive_search", "true"),
            ],
        )
    };
    let r = run("true");
    assert_eq!(r["found"], 4, "{r}");
    let rank: BTreeMap<String, usize> = hit_ids(&r).into_iter().enumerate().map(|(i, id)| (id, i)).collect();
    for h in r["hits"].as_array().expect("hits") {
        let id = h["document"]["id"].as_str().expect("id");
        if id.starts_with("synonym") {
            let two = id == "synonym-two";
            assert_eq!(h["text_match_info"]["tokens_matched"], if two { 2 } else { 1 }, "{id}: {r}");
            assert_eq!(h["text_match_info"]["num_tokens_dropped"], if two { 1 } else { 2 }, "{id}: {r}");
            assert_eq!(h["text_match_info"]["typo_prefix_score"], 0, "{id}");
        }
    }
    assert!(rank["direct-two"] < rank["synonym-two"] && rank["direct-one"] < rank["synonym-one"], "{rank:?}");
    assert!(rank["synonym-two"] < rank["direct-one"], "{rank:?}");
    let r = run("false");
    assert_eq!(r["found"], 4, "{r}");
    for h in r["hits"].as_array().expect("hits") {
        let id = h["document"]["id"].as_str().expect("id");
        let want: u64 = if id.ends_with("two") { 1157451471449491577 } else { 578730123373578361 };
        assert_eq!(h["text_match"], json!(want), "{id}: {r}");
    }
}

/// typesense#3122: a search that finds nothing is counted and logged under its query whether or not the rule
/// expands queries (`expand_query` made the no-hit query empty: there is no expansion without hits), also next to a
/// rule with the other setting.
#[test]
fn a_no_hit_query_is_counted_as_typed_with_expansion() {
    use ts_engine::analytics::QUERY_FINALIZATION_INTERVAL_MICROS;
    let settings: [&[bool]; 4] = [&[false], &[true], &[false, true], &[true, false]];
    for (case, expansions) in settings.iter().enumerate() {
        let fx = Fx::new(&format!("3122-{case}"));
        let mut limits = ts_engine::Peers::limits(fx.m());
        limits.search_analytics = true;
        fx.m().set_limits(limits);
        fx.create(json!({"name": "source", "fields": [{"name": "name", "type": "string"}]}));
        fx.write("source", "create", &[json!({"name": "phone"})], "");
        fx.m().upsert_symlink("source_alias", "source").expect("alias");
        let exists = |n: &str| fx.m().get(n).is_some();
        let mut rules = Vec::new();
        for (i, expand) in expansions.iter().enumerate() {
            let rule = format!("rule_{i}");
            fx.create(
                json!({"name": rule, "fields": [{"name": "q", "type": "string"}, {"name": "count", "type": "int32"}]}),
            );
            let mut r = json!({"name": rule, "type": "nohits_queries", "collection": "source_alias", "event_type": "search", "params": {"destination_collection": rule, "expand_query": expand, "capture_search_requests": true, "limit": 100}});
            fx.m().analytics().create_rule(&mut r, false, true, Some(&exists)).expect("rule");
            rules.push(rule);
        }
        let mut log = json!({"name": "log", "type": "log", "collection": "source_alias", "event_type": "search", "params": {"expand_query": true, "capture_search_requests": true}});
        fx.m().analytics().create_rule(&mut log, false, true, Some(&exists)).expect("log rule");
        let queries = ["zxqv", "wxyz", "zxqv"];
        for (i, q) in queries.iter().enumerate() {
            let user = format!("user_{i}");
            let r =
                found(&fx, "source_alias", &[("q", q), ("query_by", "name"), ("x-typesense-user-id", user.as_str())]);
            assert_eq!(r["found"], 0, "{r}");
        }
        let now_us =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("time").as_micros() as u64;
        fx.m().analytics().compact_all_user_queries(now_us + QUERY_FINALIZATION_INTERVAL_MICROS * 2);
        let counters: BTreeMap<String, ts_engine::analytics::SearchCounter> =
            fx.m().analytics().search_counter_events().into_iter().collect();
        for rule in &rules {
            let counts: BTreeMap<String, u64> = counters[rule]
                .serialize_as_docs()
                .iter()
                .map(|l| serde_json::from_str::<Value>(l).expect("doc"))
                .map(|d| {
                    (
                        d["q"].as_str().expect("q").to_string(),
                        d["$operations"]["increment"]["count"].as_u64().expect("count"),
                    )
                })
                .collect();
            assert_eq!(
                counts,
                BTreeMap::from([("zxqv".to_string(), 2), ("wxyz".to_string(), 1)]),
                "case {case} {rule}"
            );
        }
        let logs: BTreeMap<String, Vec<ts_engine::analytics::SearchEvent>> =
            fx.m().analytics().search_log_events().into_iter().collect();
        let logged: BTreeMap<&str, &str> = logs["log"].iter().map(|e| (e.user_id.as_str(), e.query.as_str())).collect();
        let want: BTreeMap<&str, &str> =
            [("user_0", "zxqv"), ("user_1", "wxyz"), ("user_2", "zxqv")].into_iter().collect();
        assert_eq!(logged, want, "case {case}");
    }
}

/// typesense#2936: a name still loaded is taken (409) even when its stored meta is gone (a drop under way removes the
/// meta first), and the loaded collection stays.
#[test]
fn a_loaded_collection_without_its_meta_keeps_its_name() {
    let fx = Fx::new("2936");
    let schema = json!({"name": "c", "fields": [{"name": "title", "type": "string"}]});
    fx.create(schema.clone());
    fx.m().store().remove(ts_store::keys::meta_key("c")).expect("remove meta");
    let Err(e) = fx.m().create(schema) else { panic!("the name is taken") };
    assert_eq!(e.code, 409, "{}", e.message);
    assert!(fx.m().get("c").is_some());
}

/// typesense#2936: a create racing a drop of the same name never leaves a collection whose meta is stored but which
/// is not loaded (the drop took the new collection out of memory), nor the reverse.
#[test]
fn a_create_racing_a_drop_of_its_name_stays_consistent() {
    let fx = Fx::new("2936r");
    let schema = json!({"name": "c", "fields": [{"name": "title", "type": "string"}]});
    for round in 0..200 {
        let _ = fx.m().create(schema.clone());
        std::thread::scope(|s| {
            s.spawn(|| {
                let _ = fx.m().drop_collection("c");
            });
            s.spawn(|| {
                let _ = fx.m().create(schema.clone());
            });
        });
        let loaded = fx.m().get("c").is_some();
        let stored = fx.m().store().contains(ts_store::keys::meta_key("c")).expect("store");
        assert_eq!(loaded, stored, "round {round}: loaded {loaded}, meta stored {stored}");
    }
}

/// A collection referenced by `ref_key` and one referencing it through `target` asynchronously (typesense#2943).
fn parent_2943(name: &str) -> Value {
    json!({"name": name, "fields": [{"name": "ref_key", "type": "string"}, {"name": "name", "type": "string"}]})
}

fn child_2943(name: &str, target: &str) -> Value {
    json!({"name": name, "fields": [
        {"name": "name", "type": "string"},
        {"name": "ref_key", "type": "string", "reference": format!("{target}.ref_key"), "async_reference": true}]})
}

/// typesense#2943: an async reference to an alias binds when the alias is made after the referencing collection, when
/// the alias's target is made after the alias, and for every collection referencing the alias.
#[test]
fn an_async_reference_to_an_alias_binds_once_the_alias_resolves() {
    for order in ["alias last", "target last", "two referrers"] {
        let fx = Fx::new(&format!("2943-{}", order.replace(' ', "-")));
        fx.create(child_2943("child", "parent_alias"));
        if order == "two referrers" {
            fx.create(child_2943("child_b", "parent_alias"));
        }
        if order == "target last" {
            fx.m().upsert_symlink("parent_alias", "parent").expect("alias");
        }
        fx.create(parent_2943("parent"));
        fx.write("parent", "create", &[json!({"id": "p-11", "ref_key": "p-11", "name": "parent doc"})], "");
        if order != "target last" {
            fx.m().upsert_symlink("parent_alias", "parent").expect("alias");
        }
        let children: &[&str] = if order == "two referrers" { &["child", "child_b"] } else { &["child"] };
        for c in children {
            let lines = fx.write(c, "create", &[json!({"id": "c-1", "ref_key": "p-11", "name": "child doc"})], "");
            assert_eq!(lines[0]["success"], true, "{order} {c}: {lines:?}");
            let r = found(
                &fx,
                "parent",
                &[("q", "*"), ("query_by", "name"), ("filter_by", &format!("${c}(ref_key:=p-11)"))],
            );
            assert_eq!(r["found"], 1, "{order} {c}: {r}");
        }
    }
}

/// typesense#3082: dropping an async reference field leaves the referenced collection writable, and a second
/// reference to it keeps working, also after a restart.
#[test]
fn dropping_an_async_reference_leaves_the_referenced_collection_writable() {
    for dropped in ["customer_a", "customer_b"] {
        let mut fx = Fx::new(&format!("3082-{dropped}"));
        fx.create(json!({"name": "customers", "fields": [{"name": "name", "type": "string"}]}));
        fx.create(json!({"name": "invoices", "fields": [
            {"name": "customer_a", "type": "string", "reference": "customers.id", "async_reference": true, "optional": true},
            {"name": "customer_b", "type": "string", "reference": "customers.id", "async_reference": true, "optional": true}]}));
        fx.write("customers", "create", &[json!({"id": "c1", "name": "Before drop"})], "");
        let kept = if dropped == "customer_a" { "customer_b" } else { "customer_a" };
        fx.write("invoices", "create", &[json!({"id": "i1", kept: "c1"})], "");
        fx.m().alter_collection("invoices", &mut json!({"fields": [{"name": dropped, "drop": true}]})).expect("alter");
        let lines = fx.write("customers", "create", &[json!({"id": "c2", "name": "After drop"})], "");
        assert_eq!(lines[0]["success"], true, "{dropped}: {lines:?}");
        let join = |fx: &Fx| {
            let r = found(
                fx,
                "customers",
                &[("q", "*"), ("filter_by", "$invoices(id:*)"), ("include_fields", "id,$invoices(*)")],
            );
            assert_eq!(hit_ids(&r), ["c1"], "{dropped}: {r}");
        };
        join(&fx);
        fx.restart();
        let lines = fx.write("customers", "create", &[json!({"id": "c3", "name": "After restart"})], "");
        assert_eq!(lines[0]["success"], true, "{dropped}: {lines:?}");
        join(&fx);
    }
}

/// typesense#3082: an async reference dropped and replaced in one change (directly or through an alias) joins
/// through the new field, also after a restart.
#[test]
fn a_replaced_async_reference_joins_through_the_new_field() {
    for via in ["direct", "alias"] {
        let mut fx = Fx::new(&format!("3082r-{via}"));
        fx.create(json!({"name": "customers", "fields": [{"name": "name", "type": "string"}]}));
        fx.m().upsert_symlink("customers_alias", "customers").expect("alias");
        fx.create(json!({"name": "invoices", "fields": [
            {"name": "old", "type": "string", "reference": "customers.id", "async_reference": true, "optional": true}]}));
        let target = if via == "alias" { "customers_alias.id" } else { "customers.id" };
        fx.m()
            .alter_collection("invoices", &mut json!({"fields": [{"name": "old", "drop": true}, {"name": "new", "type": "string", "reference": target, "async_reference": true, "optional": true}]}))
            .expect("alter");
        fx.write("invoices", "create", &[json!({"id": "i1", "new": "c1"})], "");
        fx.write("customers", "create", &[json!({"id": "c1", "name": "Customer"})], "");
        let join = |fx: &Fx| {
            let r = found(
                fx,
                "customers",
                &[
                    ("q", "*"),
                    ("query_by", "name"),
                    ("filter_by", "$invoices(id:*)"),
                    ("include_fields", "id,$invoices(*)"),
                ],
            );
            assert_eq!(r["found"], 1, "{via}: {r}");
            assert_eq!(r["hits"][0]["document"]["invoices"]["id"], "i1", "{via}: {r}");
        };
        join(&fx);
        fx.restart();
        let lines = fx.write("customers", "create", &[json!({"id": "c2", "name": "After restart"})], "");
        assert_eq!(lines[0]["success"], true, "{via}: {lines:?}");
        join(&fx);
    }
}

/// typesense#3106: documents referencing a collection that is dropped and made again do not join the new
/// collection's documents that reuse the old sequence ids, before or after a restart.
#[test]
fn a_recreated_referenced_collection_does_not_join_reused_sequence_ids() {
    let mut fx = Fx::new("3106");
    let products = json!({"name": "products", "fields": [{"name": "product_id", "type": "int32"}]});
    fx.create(products.clone());
    fx.write(
        "products",
        "create",
        &[json!({"id": "p100", "product_id": 100}), json!({"id": "p200", "product_id": 200})],
        "",
    );
    fx.create(json!({"name": "children", "fields": [
        {"name": "product_id", "type": "int32", "reference": "products.product_id", "async_reference": true, "cascade_delete": false}]}));
    fx.create(json!({"name": "array_children", "fields": [
        {"name": "product_ids", "type": "int32[]", "reference": "products.product_id", "async_reference": true, "cascade_delete": false}]}));
    fx.write("children", "create", &[json!({"id": "c1", "product_id": 100})], "");
    fx.write("array_children", "create", &[json!({"id": "ac1", "product_ids": [100, 200]})], "");
    fx.m().drop_collection("products").expect("drop");
    fx.create(products);
    fx.write("products", "create", &[json!({"id": "p999", "product_id": 999})], "");
    let no_wrong_join = |fx: &Fx, stage: &str| {
        for c in ["children", "array_children"] {
            let r = found(
                fx,
                c,
                &[("q", "*"), ("filter_by", "$products(product_id:=999)"), ("include_fields", "$products(*)")],
            );
            assert_eq!(r["found"], 0, "{stage} {c}: {r}");
        }
    };
    no_wrong_join(&fx, "before restart");
    fx.restart();
    no_wrong_join(&fx, "after restart");
}

/// typesense#2881: facets and includes through two nested join paths in one search (exhaustive facets).
#[test]
fn facets_through_two_nested_join_paths() {
    let fx = Fx::new("2881");
    for (name, values) in [("Regions", ["Europe", "Asia"]), ("Categories", ["Electronics", "Books"])] {
        fx.create(json!({"name": name, "fields": [{"name": "name", "type": "string", "facet": true}]}));
        fx.write(name, "create", &values.iter().map(|v| json!({"name": v})).collect::<Vec<_>>(), "");
    }
    fx.create(json!({"name": "Customers", "fields": [{"name": "name", "type": "string", "facet": true}, {"name": "region_id", "type": "string", "reference": "Regions.id"}]}));
    fx.write(
        "Customers",
        "create",
        &[json!({"name": "Alice", "region_id": "0"}), json!({"name": "Bob", "region_id": "1"})],
        "",
    );
    fx.create(json!({"name": "Products", "fields": [{"name": "name", "type": "string", "facet": true}, {"name": "category_id", "type": "string", "reference": "Categories.id"}]}));
    fx.write(
        "Products",
        "create",
        &[json!({"name": "Laptop", "category_id": "0"}), json!({"name": "Novel", "category_id": "1"})],
        "",
    );
    fx.create(json!({"name": "Orders", "fields": [
        {"name": "total", "type": "int32"},
        {"name": "customer_id", "type": "string", "reference": "Customers.id"},
        {"name": "product_id", "type": "string", "reference": "Products.id"}]}));
    fx.write(
        "Orders",
        "create",
        &[
            json!({"total": 100, "customer_id": "0", "product_id": "0"}),
            json!({"total": 200, "customer_id": "1", "product_id": "1"}),
        ],
        "",
    );
    let filter = "$Customers($Regions(id:*)) && $Products($Categories(id:*))";
    let r = found(
        &fx,
        "Orders",
        &[
            ("q", "*"),
            ("filter_by", filter),
            ("include_fields", "$Customers(name, $Regions(name)),$Products(name, $Categories(name))"),
        ],
    );
    let joined: BTreeMap<String, (String, String)> = r["hits"]
        .as_array()
        .expect("hits")
        .iter()
        .map(|h| {
            let d = &h["document"];
            (
                d["Customers"]["name"].as_str().expect("customer").to_string(),
                (
                    d["Customers"]["Regions"]["name"].as_str().expect("region").to_string(),
                    d["Products"]["Categories"]["name"].as_str().expect("category").to_string(),
                ),
            )
        })
        .collect();
    let want = |r: &str, c: &str| (r.to_string(), c.to_string());
    assert_eq!(
        joined,
        BTreeMap::from([
            ("Alice".to_string(), want("Europe", "Electronics")),
            ("Bob".to_string(), want("Asia", "Books"))
        ]),
        "{r}"
    );
    for facet_by in ["$Regions(name),$Categories(name)", "$Categories(name),$Regions(name)"] {
        let r = found(
            &fx,
            "Orders",
            &[("q", "*"), ("filter_by", filter), ("facet_by", facet_by), ("facet_strategy", "exhaustive")],
        );
        let names: Vec<&str> = r["facet_counts"]
            .as_array()
            .expect("facets")
            .iter()
            .map(|f| f["field_name"].as_str().expect("name"))
            .collect();
        let want: Vec<String> =
            facet_by.split("),").map(|s| if s.ends_with(')') { s.to_string() } else { format!("{s})") }).collect();
        assert_eq!(names, want, "{r}");
        for f in r["facet_counts"].as_array().expect("facets") {
            assert_eq!(f["counts"].as_array().expect("counts").len(), 2, "{facet_by}: {r}");
        }
    }
}

/// typesense#3104: collections sharing a remote embedder keep it when one of them is dropped, and a field dropped and
/// added back in one change keeps a working embedder.
#[test]
fn a_shared_remote_embedder_outlives_one_of_its_collections() {
    let fx = Fx::new("3104");
    let (url, _seen) = fixed_size_embedding_service();
    let schema = |name: &str| json!({"name": name, "fields": [{"name": "title", "type": "string"}, {"name": "embedding", "type": "float[]", "embed": {"from": ["title"], "model_config": {"model_name": "openai/text-embedding-3-small", "api_key": "k", "url": url}}}]});
    for name in ["a", "b"] {
        fx.create(schema(name));
        fx.write(name, "create", &[json!({"id": "0", "title": format!("{name} shoes")})], "");
    }
    fx.m().drop_collection("a").expect("drop");
    let search = |q: &str| found(&fx, "b", &[("q", q), ("query_by", "embedding"), ("prefix", "false")]);
    assert_eq!(search("shoes after a drop")["found"], 1);
    let field = schema("b")["fields"][1].clone();
    fx.m().alter_collection("b", &mut json!({"fields": [{"name": "embedding", "drop": true}, field]})).expect("alter");
    assert_eq!(search("shoes after the field came back")["found"], 1);
    let lines = fx.write("b", "create", &[json!({"id": "1", "title": "b boots"})], "");
    assert_eq!(lines[0]["success"], true, "{lines:?}");
}

/// typesense#2594: importing a dictionary word again is an upsert: it takes its new root, keeps its place, and the
/// other words stay, also after a restart.
#[test]
fn a_reimported_dictionary_word_takes_its_new_root() {
    let mut fx = Fx::new("2594");
    let line = |w: &str, r: &str| json!({"word": w, "root": r}).to_string();
    fx.m().stemming().upsert("set2", &[line("qualities", "quality"), line("mangoes", "mango")]).expect("import");
    fx.m().stemming().upsert("set2", &[line("mangoes", "mangotree")]).expect("re-import");
    let words = |fx: &Fx| -> Vec<(String, String)> {
        let d: Value = serde_json::from_str(&fx.m().stemming().get("set2").expect("dictionary")).expect("json");
        d["words"]
            .as_array()
            .expect("words")
            .iter()
            .map(|w| (w["word"].as_str().expect("word").to_string(), w["root"].as_str().expect("root").to_string()))
            .collect()
    };
    let want = vec![("qualities".to_string(), "quality".to_string()), ("mangoes".to_string(), "mangotree".to_string())];
    assert_eq!(words(&fx), want);
    assert_eq!(fx.m().stemming().root("set2", "mangoes").as_deref(), Some("mangotree"));
    fx.restart();
    assert_eq!(words(&fx), want);
    assert_eq!(fx.m().stemming().root("set2", "mangoes").as_deref(), Some("mangotree"));
}

/// Collection `c` with documents 1 and 2, document 1's stored record made invalid (`title` null) and the index rebuilt
/// from the store (typesense#3066).
fn with_an_invalid_stored_document(name: &str) -> Fx {
    let mut fx = Fx::new(name);
    fx.create(json!({"name": "c", "fields": [{"name": "title", "type": "string"}]}));
    fx.write(
        "c",
        "create",
        &[json!({"id": "1", "title": "indexed before reload"}), json!({"id": "2", "title": "healthy control"})],
        "",
    );
    let id = fx.m().get("c").expect("c").id;
    let seq: u32 = fx
        .m()
        .store()
        .get_string(ts_store::keys::doc_id_key(id, "1"))
        .expect("read")
        .expect("mapped")
        .parse()
        .expect("seq");
    fx.m().store().insert(ts_store::keys::seq_id_key(id, seq), r#"{"id":"1","title":null}"#).expect("corrupt");
    fx.restart_rebuilding();
    fx
}

/// typesense#3066: a stored document that no longer validates is left out of the index at load and reported
/// (`num_unindexed_documents`), the rest of the collection loads; a full upsert of it indexes it again.
#[test]
fn an_unindexable_stored_document_is_reported_and_an_upsert_repairs_it() {
    let mut fx = with_an_invalid_stored_document("3066");
    let summary = |fx: &Fx| fx.m().get("c").expect("c").summary_json();
    assert_eq!(summary(&fx)["num_documents"], 1);
    assert_eq!(summary(&fx)["num_unindexed_documents"], 1, "{}", summary(&fx));
    assert_eq!(fx.ids("c", &[]), ["2"]);
    // A restart from the index snapshot still knows it.
    fx.m().snapshot_all();
    fx.restart();
    assert_eq!(summary(&fx)["num_unindexed_documents"], 1, "{}", summary(&fx));
    // A partial update cannot make it whole: refused, still reported.
    let lines = fx.write("c", "update", &[json!({"id": "1", "extra": 1})], "");
    assert_eq!(lines[0]["success"], false, "{lines:?}");
    assert_eq!(summary(&fx)["num_unindexed_documents"], 1);
    let lines = fx.write("c", "upsert", &[json!({"id": "1", "title": "repaired"})], "");
    assert_eq!(lines[0]["success"], true, "{lines:?}");
    assert_eq!(fx.ids("c", &[]), ["1", "2"]);
    assert_eq!(found(&fx, "c", &[("q", "repaired"), ("query_by", "title")])["found"], 1);
    assert_eq!(summary(&fx)["num_documents"], 2);
    assert!(summary(&fx).get("num_unindexed_documents").is_none(), "{}", summary(&fx));
    // From the snapshot taken while it was left out: the repair is replayed.
    fx.restart();
    assert_eq!(fx.ids("c", &[]), ["1", "2"]);
    assert!(summary(&fx).get("num_unindexed_documents").is_none(), "{}", summary(&fx));
    fx.restart_rebuilding();
    assert_eq!(fx.ids("c", &[]), ["1", "2"]);
    assert!(summary(&fx).get("num_unindexed_documents").is_none());
}

/// typesense#3066: deleting a document left out at load removes it and its report.
#[test]
fn an_unindexable_stored_document_can_be_deleted() {
    let fx = with_an_invalid_stored_document("3066d");
    fx.m().get("c").expect("c").remove("1", fx.m()).expect("delete");
    let summary = fx.m().get("c").expect("c").summary_json();
    assert_eq!(summary["num_documents"], 1);
    assert!(summary.get("num_unindexed_documents").is_none(), "{summary}");
    assert_eq!(fx.ids("c", &[]), ["2"]);
}

/// typesense#2434: documents deleted by a filter on a `store: false` field leave nothing behind (v31 kept counting
/// them in `found` and the facets).
#[test]
fn deleting_by_an_unstored_field_leaves_no_residue() {
    let fx = Fx::new("2434d");
    fx.create(json!({"name": "c", "fields": [{"name": "text", "type": "string", "facet": true, "store": false}]}));
    fx.write("c", "create", &[json!({"id": "1", "text": "facet1"}), json!({"id": "2", "text": "facet1"})], "");
    let c = fx.m().get("c").expect("c");
    let ids: Vec<u32> = c.filter_ids("text:=facet1", fx.m(), true).expect("filter").iter().collect();
    assert_eq!(c.remove_found(&ids, fx.m()).expect("delete"), 2);
    let r = found(&fx, "c", &[("q", "*"), ("facet_by", "text")]);
    assert_eq!(r["found"], 0, "{r}");
    assert_eq!(r["facet_counts"][0]["counts"], json!([]), "{r}");
    assert_eq!(found(&fx, "c", &[("q", "facet1"), ("query_by", "text")])["found"], 0);
}

/// typesense#2434: a `store: false` field's old value leaves the index on a full upsert, stays on a partial update
/// that does not give it, survives a rebuild and a snapshot restart, and is never shown.
#[test]
fn an_unstored_field_is_kept_exactly_and_never_shown() {
    let mut fx = Fx::new("2434u");
    fx.create(json!({"name": "c", "fields": [
        {"name": "title", "type": "string"},
        {"name": "tag", "type": "string", "facet": true, "store": false},
        {"name": "n", "type": "int32", "store": false}]}));
    fx.write(
        "c",
        "create",
        &[
            json!({"id": "1", "title": "first", "tag": "old", "n": 1}),
            json!({"id": "2", "title": "second", "tag": "other", "n": 2}),
        ],
        "",
    );
    let ids = |fx: &Fx, f: &str| fx.ids("c", &[("filter_by", f)]);
    fx.write("c", "upsert", &[json!({"id": "1", "title": "first", "tag": "new", "n": 5})], "");
    assert_eq!(ids(&fx, "tag:=old"), Vec::<String>::new());
    assert_eq!(ids(&fx, "n:=1"), Vec::<String>::new());
    assert_eq!(ids(&fx, "tag:=new && n:=5"), ["1"]);
    assert_eq!(found(&fx, "c", &[("q", "old"), ("query_by", "tag")])["found"], 0);
    // A partial update that does not give them keeps them.
    fx.write("c", "update", &[json!({"id": "1", "title": "first again"})], "");
    assert_eq!(ids(&fx, "tag:=new && n:=5"), ["1"]);
    // One that gives one replaces only that one.
    fx.write("c", "update", &[json!({"id": "1", "n": 6})], "");
    assert_eq!(ids(&fx, "tag:=new && n:=6"), ["1"]);
    assert_eq!(ids(&fx, "n:=5"), Vec::<String>::new());
    // Never shown: GET, hits, export.
    let get = fx.m().get("c").expect("c").get("1").expect("get");
    assert!(get.get("tag").is_none() && get.get("n").is_none(), "{get:?}");
    let r = found(&fx, "c", &[("q", "*"), ("filter_by", "id:1")]);
    assert!(r["hits"][0]["document"].get("tag").is_none(), "{r}");
    let exported: Vec<String> =
        fx.m().get("c").expect("c").scan_stored_raw().map(|r| String::from_utf8_lossy(&r).into_owned()).collect();
    assert!(exported.iter().all(|l| !l.contains("\"tag\"") && !l.contains("\"n\"")), "{exported:?}");
    // A rebuild from the store keeps them.
    fx.restart_rebuilding();
    assert_eq!(ids(&fx, "tag:=new && n:=6"), ["1"]);
    assert_eq!(ids(&fx, "tag:=other && n:=2"), ["2"]);
    // A change after the index snapshot is replayed with them.
    fx.m().snapshot_all();
    fx.write("c", "upsert", &[json!({"id": "1", "title": "first", "tag": "newer", "n": 7})], "");
    fx.restart();
    assert_eq!(ids(&fx, "tag:=newer && n:=7"), ["1"]);
    assert_eq!(ids(&fx, "tag:=new"), Vec::<String>::new());
    // A delete takes them out.
    fx.m().get("c").expect("c").remove("1", fx.m()).expect("delete");
    assert_eq!(ids(&fx, "tag:=newer"), Vec::<String>::new());
    let r = found(&fx, "c", &[("q", "*"), ("facet_by", "tag")]);
    assert_eq!(r["facet_counts"][0]["counts"].as_array().expect("counts").len(), 1, "{r}");
}

/// How many kept `store: false` records collection `name` has in the store.
fn unstored_records(fx: &Fx, name: &str) -> usize {
    let id = fx.m().get(name).expect("collection").id;
    fx.m().store().scan_prefix(ts_store::keys::unstored_prefix(id)).count()
}

/// typesense#2434: a `store: false` vector keeps no record (the index drops it by document id); a clone with
/// documents copies the kept values; a truncate removes the records.
#[test]
fn unstored_records_only_where_needed_copied_by_a_clone_gone_with_truncate() {
    let fx = Fx::new("2434c");
    fx.create(json!({"name": "v", "fields": [{"name": "t", "type": "string"}, {"name": "vec", "type": "float[]", "num_dim": 2, "store": false}]}));
    fx.write("v", "create", &[json!({"id": "1", "t": "a", "vec": [0.1, 0.2]})], "");
    assert_eq!(unstored_records(&fx, "v"), 0);
    fx.create(json!({"name": "c", "fields": [{"name": "t", "type": "string"}, {"name": "tag", "type": "string", "store": false}]}));
    fx.write("c", "create", &[json!({"id": "1", "t": "a", "tag": "x"}), json!({"id": "2", "t": "b", "tag": "y"})], "");
    assert_eq!(unstored_records(&fx, "c"), 2);
    fx.m().clone_collection("c", &json!({"name": "c2"}), true).expect("clone");
    assert_eq!(fx.ids("c2", &[("filter_by", "tag:=x")]), ["1"]);
    assert_eq!(unstored_records(&fx, "c2"), 2);
    fx.m().get("c").expect("c").remove_all_docs(fx.m());
    assert_eq!(unstored_records(&fx, "c"), 0);
    assert_eq!(fx.ids("c", &[]), Vec::<String>::new());
}

/// Books with an author and an editor, both referencing people (typesense#3034).
fn books_with_two_people_references() -> Fx {
    let fx = Fx::new("3034");
    fx.create(json!({"name": "people", "fields": [{"name": "name", "type": "string", "facet": true, "sort": true}]}));
    fx.write("people", "create", &[json!({"id": "p1", "name": "Ann"}), json!({"id": "p2", "name": "Bob"})], "");
    fx.create(json!({"name": "books", "fields": [
        {"name": "title", "type": "string"},
        {"name": "author_id", "type": "string", "reference": "people.id"},
        {"name": "editor_id", "type": "string", "reference": "people.id"}]}));
    fx.write(
        "books",
        "create",
        &[
            json!({"id": "b1", "title": "One", "author_id": "p1", "editor_id": "p2"}),
            json!({"id": "b2", "title": "Two", "author_id": "p2", "editor_id": "p2"}),
        ],
        "",
    );
    fx
}

/// typesense#3034: with two reference fields to one collection, a join may name the field
/// (`$people.editor_id(...)`) in filter_by, include_fields, sort_by and facet_by; without it the first in v31's
/// order is used, as v31 (here `editor_id`).
#[test]
fn a_join_names_the_reference_field_it_goes_through() {
    let fx = books_with_two_people_references();
    let ids = |coll: &str, f: &str| fx.ids(coll, &[("filter_by", f)]);
    // filter_by, both directions
    assert_eq!(ids("books", "$people(name:=Ann)"), Vec::<String>::new());
    assert_eq!(ids("books", "$people(name:=Bob)"), ["b1", "b2"]);
    assert_eq!(ids("books", "$people.author_id(name:=Ann)"), ["b1"]);
    assert_eq!(ids("books", "$people.author_id(name:=Bob)"), ["b2"]);
    assert_eq!(ids("books", "$people.editor_id(name:=Bob)"), ["b1", "b2"]);
    assert_eq!(ids("books", "$people.editor_id(name:=Ann)"), Vec::<String>::new());
    assert_eq!(ids("people", "$books(id:=b1)"), ["p2"]);
    assert_eq!(ids("people", "$books.author_id(id:=b1)"), ["p1"]);
    assert_eq!(ids("people", "$books.editor_id(id:=b1)"), ["p2"]);
    // include_fields
    let r = found(
        &fx,
        "books",
        &[
            ("q", "*"),
            ("filter_by", "id:=b1"),
            ("include_fields", "title,$people.author_id(name) as author,$people.editor_id(name) as editor"),
        ],
    );
    let d = &r["hits"][0]["document"];
    assert_eq!((&d["author"]["name"], &d["editor"]["name"]), (&json!("Ann"), &json!("Bob")), "{r}");
    // sort_by through the editor (both books Bob) then the author: b1 (Ann) first ascending
    let r = found(
        &fx,
        "books",
        &[("q", "*"), ("filter_by", "$people.editor_id(id:*)"), ("sort_by", "$people.editor_id(name:asc)")],
    );
    assert_eq!(r["found"], 2, "{r}");
    // Through the author: Ann's book first ascending (through the editor both tie on Bob: b2 then b1).
    let r = found(
        &fx,
        "books",
        &[("q", "*"), ("filter_by", "$people.author_id(id:*)"), ("sort_by", "$people.author_id(name:asc)")],
    );
    assert_eq!(hit_ids(&r), ["b1", "b2"], "{r}");
    let r = found(
        &fx,
        "books",
        &[("q", "*"), ("filter_by", "$people.editor_id(id:*)"), ("sort_by", "$people.editor_id(name:asc)")],
    );
    assert_eq!(hit_ids(&r), ["b2", "b1"], "{r}");
    // facet_by
    let r = found(&fx, "books", &[("q", "*"), ("facet_by", "$people.editor_id(name)")]);
    // A reference facet counts the people the books reference (v31): Bob once.
    assert_eq!(facet_counts(&r, "$people.editor_id(name)"), BTreeMap::from([("Bob".to_string(), 1)]), "{r}");
    let r = found(&fx, "books", &[("q", "*"), ("facet_by", "$people.author_id(name)")]);
    assert_eq!(
        facet_counts(&r, "$people.author_id(name)"),
        BTreeMap::from([("Ann".to_string(), 1), ("Bob".to_string(), 1)]),
        "{r}"
    );
    // a named field that does not reference the collection
    let e = fx.search("books", &[("q", "*"), ("filter_by", "$people.title(name:=Ann)")]).expect_err("not a reference");
    assert!(e.starts_with("400"), "{e}");
}

/// Collections shaped as news_articles references its dimensions: `publication` and `author` arrays of objects
/// whose `id` is an async reference (no cascade), `programme` one object; the referenced collections are
/// `{prefix}publications`, `{prefix}authors` and `programmes`.
fn articles_with_object_references(fx: &Fx, prefix: &str) {
    let refs = |field: &str, target: &str, key: &str, array: bool| {
        json!({"name": format!("{field}.id"), "type": if array { "int64[]" } else { "int64" }, "optional": true,
               "reference": format!("{target}.{key}"), "async_reference": true, "cascade_delete": false})
    };
    fx.create(json!({"name": "articles", "enable_nested_fields": true, "fields": [
        {"name": "title", "type": "string"},
        {"name": "publication", "type": "object[]", "optional": true},
        refs("publication", &format!("{prefix}publications"), "publication_id", true),
        {"name": "author", "type": "object[]", "optional": true},
        refs("author", &format!("{prefix}authors"), "author_id", true),
        {"name": "programme", "type": "object", "optional": true},
        refs("programme", "programmes", "programme_id", false)]}));
}

fn dimension(fx: &Fx, coll: &str, key: &str) {
    fx.create(json!({"name": coll, "fields": [{"name": key, "type": "int64"}, {"name": "name", "type": "string"}]}));
}

/// An article's joined dimension names, by field.
fn joined(fx: &Fx, id: &str) -> Value {
    let r = found(
        fx,
        "articles",
        &[
            ("q", "*"),
            ("filter_by", &format!("id:={id}")),
            ("include_fields", "id,$publications(name),$authors(name),$programmes(name)"),
        ],
    );
    r["hits"][0]["document"].clone()
}

/// A publication, author or programme created after an article that references it (a restore re-creates one, a
/// rebuild may import the articles first) is stored, and the article's pair for that object points at it; the
/// other objects' pairs stay. Removing it turns only its pairs into the sentinel, with their objects.
#[test]
fn object_array_references_bind_documents_created_after_the_article() {
    let mut fx = Fx::new("object-array-async");
    for (coll, key) in [("publications", "publication_id"), ("authors", "author_id"), ("programmes", "programme_id")] {
        dimension(&fx, coll, key);
    }
    articles_with_object_references(&fx, "");
    let write = |coll: &str, action: &str, doc: Value| {
        let lines = fx.write(coll, action, std::slice::from_ref(&doc), "");
        assert_eq!(lines[0]["success"], true, "{coll} {doc}: {lines:?}");
    };
    write("publications", "create", json!({"id": "1", "publication_id": 1, "name": "pub1"}));
    write("authors", "create", json!({"id": "1", "author_id": 1, "name": "au1"}));
    write(
        "articles",
        "create",
        json!({"id": "a2", "title": "y", "publication": [{"id": 9}], "author": [{"id": 1}, {"id": 7}], "programme": {"id": 5}}),
    );
    let articles = fx.m().get("articles").expect("articles");
    let helpers = |id: &str| {
        let d = articles.get(id).expect("article");
        (d["publication.id_sequence_id"].clone(), d["author.id_sequence_id"].clone(), d.get("programme.id").cloned())
    };
    let sentinel = u64::from(u32::MAX);
    assert_eq!(helpers("a2").1, json!([[0, 0], [1, sentinel]]));

    write("publications", "create", json!({"id": "9", "publication_id": 9, "name": "pub9"}));
    write("authors", "upsert", json!({"id": "7", "author_id": 7, "name": "au7"}));
    write("programmes", "create", json!({"id": "5", "programme_id": 5, "name": "prog5"}));
    let (publication, author, programme) = helpers("a2");
    assert_eq!(publication, json!([[0, 1]]));
    assert_eq!(author, json!([[0, 0], [1, 1]]));
    assert_eq!(programme, None, "the nested value stays inside its object");
    let doc = joined(&fx, "a2");
    assert_eq!(doc["publication"], json!([{"publications": {"name": "pub9"}}]), "{doc}");
    assert_eq!(doc["author"], json!([{"authors": {"name": "au1"}}, {"authors": {"name": "au7"}}]), "{doc}");
    assert_eq!(doc["programme"], json!({"programmes": {"name": "prog5"}}), "{doc}");
    for (filter, n) in [("$publications(publication_id:=9)", 1), ("$authors(author_id:=7)", 1), ("programme.id:=5", 1)]
    {
        assert_eq!(found(&fx, "articles", &[("q", "*"), ("filter_by", filter)])["found"], n, "{filter}");
    }

    // Removed, the author's pair keeps its object and points at nothing; created again, it points at it again.
    fx.m().get("authors").expect("authors").remove("7", fx.m()).expect("remove");
    assert_eq!(helpers("a2").1, json!([[0, 0], [1, sentinel]]));
    assert_eq!(joined(&fx, "a2")["author"], json!([{"authors": {"name": "au1"}}, {}]));
    write("authors", "create", json!({"id": "7", "author_id": 7, "name": "au7"}));
    assert_eq!(helpers("a2").1, json!([[0, 0], [1, 2]]));
    assert_eq!(joined(&fx, "a2")["author"], json!([{"authors": {"name": "au1"}}, {"authors": {"name": "au7"}}]));
    fx.m().get("publications").expect("publications").remove("9", fx.m()).expect("remove");
    assert_eq!(helpers("a2").0, json!([[0, sentinel]]));
    write("publications", "create", json!({"id": "9", "publication_id": 9, "name": "pub9"}));
    assert_eq!(helpers("a2").0, json!([[0, 2]]));
    drop(articles);
    fx.restart_rebuilding();
    let doc = joined(&fx, "a2");
    assert_eq!(doc["publication"], json!([{"publications": {"name": "pub9"}}]), "after a restart: {doc}");
    assert_eq!(
        doc["author"],
        json!([{"authors": {"name": "au1"}}, {"authors": {"name": "au7"}}]),
        "after a restart: {doc}"
    );
}

/// The backfill when the referenced collection appears behind an alias after the articles: each object's pair
/// points at its document, and a pair whose value has none becomes the sentinel with its object.
#[test]
fn object_array_references_backfill_through_an_alias() {
    let fx = Fx::new("object-array-backfill");
    articles_with_object_references(&fx, "alias_");
    dimension(&fx, "programmes", "programme_id");
    let lines = fx.write(
        "articles",
        "create",
        &[json!({"id": "a1", "title": "x", "author": [{"id": 3}, {"id": 4}, {"id": 8}], "publication": [{"id": 2}]})],
        "",
    );
    assert_eq!(lines[0]["success"], true, "{lines:?}");
    dimension(&fx, "authors_v2", "author_id");
    dimension(&fx, "publications_v2", "publication_id");
    fx.write(
        "authors_v2",
        "create",
        &[json!({"author_id": 4, "name": "au4"}), json!({"author_id": 3, "name": "au3"})],
        "",
    );
    fx.write("publications_v2", "create", &[json!({"publication_id": 2, "name": "pub2"})], "");
    fx.m().upsert_symlink("alias_authors", "authors_v2").expect("alias");
    fx.m().upsert_symlink("alias_publications", "publications_v2").expect("alias");
    let d = fx.m().get("articles").expect("articles").get("a1").expect("a1");
    let sentinel = u64::from(u32::MAX);
    assert_eq!(d["author.id_sequence_id"], json!([[0, 1], [1, 0], [2, sentinel]]));
    assert_eq!(d["publication.id_sequence_id"], json!([[0, 0]]));
    let r = found(&fx, "articles", &[("q", "*"), ("filter_by", "$authors_v2(author_id:=3)")]);
    assert_eq!(r["found"], 1, "{r}");
}
