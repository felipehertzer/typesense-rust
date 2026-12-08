//! Not in v31: boolean search (`boolean_query`; a field's text expression in `filter_by`,
//! `field:(…)`), words as written
//! (`case_sensitive` fields: `caseSensitive:`, `q` with `case_sensitive`) and the first paragraph (`ingress`).
//!
//! Each test checks one behaviour on a few documents written for it, so what it should find can be read off them.
//! Positions count words from 0; `NEAR/n` holds when the two are at most `n` positions apart.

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

fn opts(op: &str) -> ImportOptions {
    ImportOptions::new(IndexOperation::parse(op))
}

impl Fx {
    fn new(name: &str) -> Fx {
        let root = std::env::temp_dir().join(format!("ts-boolean-search-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut fx = Fx { root, m: None };
        fx.open();
        fx
    }

    fn open(&mut self) {
        self.m.take();
        let store = Arc::new(Store::open(&self.root.join("db"), &ts_store::StoreOptions::default()).expect("store"));
        self.m = Some(CollectionManager::open(store, Some(&self.root)).expect("open"));
    }

    fn m(&self) -> &CollectionManager {
        self.m.as_ref().expect("open")
    }

    /// A collection with `fields` and `docs`.
    fn collection(&self, name: &str, fields: Value, docs: &[Value]) {
        self.m().create(json!({"name": name, "fields": fields})).expect("create");
        self.write(name, "create", docs);
    }

    fn write(&self, name: &str, op: &str, docs: &[Value]) {
        let mut lines: Vec<String> = docs.iter().map(Value::to_string).collect();
        self.m().get(name).expect("collection").add_many(&mut lines, "", &opts(op), self.m());
        assert!(lines.iter().all(|l| l.contains("\"success\":true")), "{lines:?}");
    }

    fn search(&self, coll: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let mut p: BTreeMap<String, String> = std::iter::once(("collection", coll))
            .chain(params.iter().copied())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.m().do_search_in_place(&mut p, &Map::new()).map_err(|e| format!("{} {}", e.code, e.message))
    }

    /// The ids found, sorted.
    fn ids(&self, coll: &str, params: &[(&str, &str)]) -> Vec<String> {
        let r =
            self.search(coll, &[params, &[("per_page", "250")]].concat()).unwrap_or_else(|e| panic!("{params:?}: {e}"));
        let mut v: Vec<String> = r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect();
        v.sort();
        v
    }

    /// The ids `boolean_query` finds in `by` (`q=*`).
    fn bq(&self, coll: &str, by: &str, query: &str) -> Vec<String> {
        self.ids(coll, &[("q", "*"), ("query_by", by), ("boolean_query", query)])
    }

    /// The error a search answers.
    fn err(&self, coll: &str, params: &[(&str, &str)]) -> String {
        self.search(coll, params).err().unwrap_or_else(|| panic!("{params:?} should fail"))
    }

    /// `search` with a scoped key's embedded parameters.
    fn search_as(&self, coll: &str, params: &[(&str, &str)], embedded: &Value) -> Result<Value, String> {
        let mut p: BTreeMap<String, String> = std::iter::once(("collection", coll))
            .chain(params.iter().copied())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let e = embedded.as_object().cloned().unwrap_or_default();
        self.m().do_search_in_place(&mut p, &e).map_err(|e| format!("{} {}", e.code, e.message))
    }
}

fn v(ids: &[&str]) -> Vec<String> {
    ids.iter().map(std::string::ToString::to_string).collect()
}

const NONE: &[&str] = &[];

// ---------------------------------------------------------------------------------------------------------------
// The documents most tests use.

fn sample(name: &str) -> Fx {
    let fx = Fx::new(name);
    fx.collection(
        "docs",
        json!([
            {"name": "title", "type": "string"},
            {"name": "text", "type": "string"},
            {"name": "tags", "type": "string[]", "optional": true},
            {"name": "kind", "type": "string", "facet": true}
        ]),
        &[
            // contoso 0, outage 1                    | contoso 1, network 2, outage 3
            json!({"id": "1", "title": "Contoso outage hits customers", "text": "A Contoso network outage left customers offline.", "tags": ["telco"], "kind": "web"}),
            // outage 1                               | outage 3, contoso 6
            json!({"id": "2", "title": "Orbix outage", "text": "Orbix said the outage was fixed. Contoso was not affected.", "tags": ["telco"], "kind": "paper"}),
            // contoso 0                              | contoso 0, 3, 6
            json!({"id": "3", "title": "Contoso profit", "text": "Contoso reported profit. Contoso shares rose. Contoso hired staff.", "tags": ["finance"], "kind": "web"}),
            json!({"id": "4", "title": "Universities and the university sector", "text": "The interest rates decision", "tags": ["education"], "kind": "web"}),
            // tags: element 0 contoso, element 1 outage
            json!({"id": "5", "title": "Rates", "text": "interest rate cut", "tags": ["contoso", "outage"], "kind": "web"}),
            // outage 0                               | outage 1, contoso 4 ; tags: [contoso network] [big outage]
            json!({"id": "6", "title": "Outage report", "text": "The outage was at Contoso.", "tags": ["contoso network", "big outage"], "kind": "web"}),
        ],
    );
    fx
}

const TT: &str = "title,text";

// ---------------------------------------------------------------------------------------------------------------
// AND, OR, NOT, parentheses, phrases

#[test]
fn words_side_by_side_are_and() {
    let fx = sample("and");
    assert_eq!(fx.bq("docs", TT, "contoso"), v(&["1", "2", "3", "6"]));
    assert_eq!(fx.bq("docs", TT, "contoso outage"), v(&["1", "2", "6"]));
    assert_eq!(fx.bq("docs", TT, "contoso AND outage"), v(&["1", "2", "6"]));
}

#[test]
fn sorted_by_a_field_it_ranks_by_that_field_alone() {
    let fx = Fx::new("sorted-by-field");
    fx.collection(
        "news",
        json!([{"name": "title", "type": "string"}, {"name": "year", "type": "int32"}]),
        &[
            json!({"id": "1", "title": "Contoso Contoso Contoso outage", "year": 2020}),
            json!({"id": "2", "title": "Contoso results", "year": 2024}),
            json!({"id": "3", "title": "Orbix", "year": 2025}),
        ],
    );
    let ids = |r: &Value| -> Vec<String> {
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect()
    };

    let by_year = fx
        .search("news", &[("q", "*"), ("query_by", "title"), ("boolean_query", "contos*"), ("sort_by", "year:desc")])
        .expect("search");
    assert_eq!(ids(&by_year), v(&["2", "1"]));
    // No order reads the text match, so no hit reports one.
    assert!(by_year["hits"][0].get("text_match").is_none(), "{by_year}");

    let by_text =
        fx.search("news", &[("q", "*"), ("query_by", "title"), ("boolean_query", "contos*")]).expect("search");
    assert_eq!(by_text["found"], json!(2));
    assert!(by_text["hits"][0]["text_match"].as_i64().is_some_and(|m| m > 0), "{by_text}");
}

#[test]
fn eval_expressions_rank_the_filtered_matches_as_over_the_whole_collection() {
    let fx = Fx::new("eval-within");
    fx.collection(
        "news",
        json!([{"name": "title", "type": "string"}, {"name": "year", "type": "int32"}]),
        &[
            json!({"id": "1", "title": "red apple harvest", "year": 2020}),
            json!({"id": "2", "title": "apple red sale", "year": 2021}),
            json!({"id": "3", "title": "green apricot", "year": 2022}),
            json!({"id": "4", "title": "red apple pie", "year": 2023}),
            json!({"id": "5", "title": "pear", "year": 2024}),
        ],
    );
    let ids = |sort: &str| -> Vec<String> {
        let r = fx
            .search("news", &[("q", "*"), ("query_by", "title"), ("filter_by", "year:<2024"), ("sort_by", sort)])
            .expect("search");
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect()
    };
    // A phrase, then a word: read among the filter's four matches, scored as over all five.
    assert_eq!(ids("_eval([(title:[`\"red apple\"`]):3,(title:red):1]):desc,year:desc"), v(&["4", "1", "2", "3"]));
    // A prefix expects its terms from the whole collection, so it is read there.
    assert_eq!(ids("_eval([(title:apri*):1]):desc,year:desc"), v(&["3", "4", "2", "1"]));
}

#[test]
fn or_and_not() {
    let fx = sample("or-not");
    assert_eq!(fx.bq("docs", TT, "contoso OR orbix"), v(&["1", "2", "3", "6"]));
    assert_eq!(fx.bq("docs", TT, "contoso NOT outage"), v(&["3"]));
    assert_eq!(fx.bq("docs", TT, "NOT contoso"), v(&["4", "5"]));
    // Operators are uppercase; lowercase ones are words.
    assert_eq!(fx.bq("docs", TT, "contoso or orbix"), NONE);
}

#[test]
fn and_binds_tighter_than_or() {
    let fx = sample("precedence");
    // orbix OR (contoso AND profit)
    assert_eq!(fx.bq("docs", TT, "orbix OR contoso AND profit"), v(&["2", "3"]));
    assert_eq!(fx.bq("docs", TT, "(orbix OR contoso) AND profit"), v(&["3"]));
}

#[test]
fn parentheses_nest() {
    let fx = sample("nest");
    assert_eq!(
        fx.bq("docs", TT, "((contoso OR orbix) AND (outage OR profit)) NOT (university OR (rates AND cut))"),
        v(&["1", "2", "3", "6"])
    );
    assert_eq!(fx.bq("docs", TT, "(((contoso)))"), v(&["1", "2", "3", "6"]));
    assert_eq!(fx.bq("docs", TT, "contoso NOT (orbix OR (shares AND rose))"), v(&["1", "6"]));
}

#[test]
fn nesting_past_128_levels_is_refused_and_the_server_keeps_answering() {
    let fx = sample("depth");
    let deep = |n: usize| format!("{}contoso{}", "(".repeat(n), ")".repeat(n));
    assert_eq!(fx.bq("docs", TT, &deep(128)), v(&["1", "2", "3", "6"]));
    let e = fx.err("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", &deep(100_000))]);
    assert!(e.starts_with("400") && e.contains("nests more than 128 levels") && e.contains("at character 129"), "{e}");
    let e = fx
        .err("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", &format!("{}contoso", "NOT ".repeat(10_000)))]);
    assert!(e.contains("nests more than 128 levels"), "{e}");
    assert_eq!(fx.bq("docs", TT, "contoso"), v(&["1", "2", "3", "6"]));
}

#[test]
fn phrases_match_words_in_a_row() {
    let fx = sample("phrase");
    assert_eq!(fx.bq("docs", TT, "\"network outage\""), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "\"outage network\""), NONE);
    // Curly quotes are quotes.
    assert_eq!(fx.bq("docs", TT, "“network outage”"), v(&["1"]));
    // A phrase is in one array element.
    assert_eq!(fx.bq("docs", "tags", "\"contoso network\""), v(&["6"]));
    assert_eq!(fx.bq("docs", "tags", "\"network big\""), NONE);
}

#[test]
fn errors_say_what_and_where() {
    let fx = sample("errors");
    let e = |q: &str| fx.err("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", q)]);
    assert!(e("(contoso OR").contains("at character 12"), "{}", e("(contoso OR"));
    assert!(e("(contoso OR orbix").contains("A `(` is not closed. (at character 1)"), "{}", e("(contoso OR orbix"));
    assert!(e("contoso OR orbix)").contains("Unbalanced `)`. (at character 17)"), "{}", e("contoso OR orbix)"));
    assert!(e("contoso ()").contains("Empty parentheses"), "{}", e("contoso ()"));
    assert!(e("Euronext:ROTH").contains("Unknown field `Euronext`"), "{}", e("Euronext:ROTH"));
    assert!(e("*").contains("matches every word"), "{}", e("*"));
    assert!(e("contoso NEAR/x outage").starts_with("400"), "{}", e("contoso NEAR/x outage"));
    // A colon inside a word is fine between quotes.
    assert_eq!(fx.bq("docs", TT, "\"Euronext:ROTH\""), NONE);
    // The same errors from a field's expression in `filter_by`, naming the field.
    let e = fx.err("docs", &[("q", "*"), ("filter_by", "title:(contoso NEAR/x outage)")]);
    assert!(e.starts_with("400 Error with filter field `title`:"), "{e}");
}

// ---------------------------------------------------------------------------------------------------------------
// Patterns

#[test]
fn patterns_trailing_leading_inner_and_one_character() {
    let fx = sample("patterns");
    assert_eq!(fx.bq("docs", TT, "universit*"), v(&["4"]));
    assert_eq!(fx.bq("docs", TT, "*toso"), v(&["1", "2", "3", "6"]));
    assert_eq!(fx.bq("docs", TT, "c*o"), v(&["1", "2", "3", "6"]));
    assert_eq!(fx.bq("docs", TT, "rat?"), v(&["5"]));
    assert_eq!(fx.bq("docs", TT, "rate?"), v(&["4", "5"]));
    assert_eq!(fx.bq("docs", TT, "zz*"), NONE);
}

#[test]
fn patterns_inside_phrases() {
    let fx = sample("pattern-phrase");
    assert_eq!(fx.bq("docs", TT, "\"interest rate*\""), v(&["4", "5"]));
    assert_eq!(fx.bq("docs", TT, "\"net* out*\""), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "\"out* net*\""), NONE);
}

#[test]
fn patterns_that_cannot_be_searched_are_refused() {
    let fx = sample("pattern-errors");
    let e = |q: &str| fx.err("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", q)]);
    assert!(e("**").contains("matches every word"), "{}", e("**"));
    assert!(e("\"* outage\"").contains("matches every word"), "{}", e("\"* outage\""));
}

// ---------------------------------------------------------------------------------------------------------------
// NEAR, ONEAR

#[test]
fn near_holds_within_n_positions() {
    let fx = sample("near");
    // 1: title contoso 0 / outage 1, text contoso 1 / outage 3. 2: text outage 3 / contoso 6. 6: text outage 1 /
    // contoso 4.
    assert_eq!(fx.bq("docs", TT, "contoso NEAR/1 outage"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "contoso NEAR/2 outage"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "contoso NEAR/3 outage"), v(&["1", "2", "6"]));
    // Lowercase is the operator too.
    assert_eq!(fx.bq("docs", TT, "contoso near/1 outage"), v(&["1"]));
}

#[test]
fn onear_keeps_the_order() {
    let fx = sample("onear");
    assert_eq!(fx.bq("docs", TT, "contoso ONEAR/3 outage"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "outage ONEAR/4 contoso"), v(&["2", "6"]));
}

#[test]
fn near_stays_inside_one_field_and_one_array_element() {
    let fx = sample("near-scope");
    // 5: contoso and outage are elements 0 and 1.
    assert_eq!(fx.bq("docs", "tags", "contoso NEAR/5 outage"), NONE);
    assert_eq!(fx.bq("docs", "tags", "contoso NEAR/1 network"), v(&["6"]));
    // 6: report in the title (1), contoso in the text (4): both in the document, never in one field.
    assert_eq!(fx.bq("docs", TT, "report AND contoso"), v(&["6"]));
    assert_eq!(fx.bq("docs", TT, "report NEAR/10 contoso"), NONE);
}

#[test]
fn near_takes_phrases_groups_patterns_and_chains() {
    let fx = sample("near-operands");
    assert_eq!(fx.bq("docs", TT, "(contoso OR orbix) NEAR/1 outage"), v(&["1", "2"]));
    assert_eq!(fx.bq("docs", TT, "\"network outage\" NEAR/2 contoso"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "conto* NEAR/1 outag*"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "contoso NEAR/1 network NEAR/1 outage"), v(&["1"]));
}

#[test]
fn near_of_what_has_no_positions_is_refused() {
    let fx = sample("near-errors");
    let e = |q: &str| fx.err("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", q)]);
    assert!(
        e("contoso NEAR/2 (outage AND customers)").starts_with("400"),
        "{}",
        e("contoso NEAR/2 (outage AND customers)")
    );
    assert!(e("contoso NEAR/2 NOT outage").starts_with("400"), "{}", e("contoso NEAR/2 NOT outage"));
}

// ---------------------------------------------------------------------------------------------------------------
// Frequency

#[test]
fn frequency_forms() {
    let fx = sample("frequency");
    // contoso: 1 → 2 times (title + text), 2 → 1, 3 → 4, 6 → 1.
    assert_eq!(fx.bq("docs", TT, "contoso{3,}"), v(&["3"]));
    assert_eq!(fx.bq("docs", TT, "contoso{2}"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "contoso{,1}"), v(&["2", "6"]));
    assert_eq!(fx.bq("docs", TT, "contoso{1,2}"), v(&["1", "2", "6"]));
    assert_eq!(fx.bq("docs", TT, "contoso ATLEAST/4"), v(&["3"]));
    assert_eq!(fx.bq("docs", TT, "\"network outage\"{1}"), v(&["1"]));
}

// ---------------------------------------------------------------------------------------------------------------
// Fields

#[test]
fn a_field_prefix_searches_that_field() {
    let fx = sample("fields");
    assert_eq!(fx.bq("docs", TT, "title:contoso AND outage"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "text:(contoso NEAR/3 outage)"), v(&["1", "2", "6"]));
    assert_eq!(fx.bq("docs", TT, "title:(contoso NEAR/3 outage)"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "kind:paper"), v(&["2"]));
    // A field outside `query_by` can be named.
    assert_eq!(fx.bq("docs", "title", "tags:telco"), v(&["1", "2"]));
}

#[test]
fn a_reference_field_matches_by_name() {
    let fx = Fx::new("reference");
    fx.collection(
        "authors",
        json!([{"name": "name", "type": "string"}]),
        &[json!({"id": "a1", "name": "Ann Lee"}), json!({"id": "a2", "name": "Ben Ortiz"})],
    );
    // `author.id` references the authors; `author:` names one.
    fx.collection(
        "docs",
        json!([{"name": "title", "type": "string"}, {"name": "author.id", "type": "string", "reference": "authors.id"}]),
        &[json!({"id": "1", "title": "one", "author.id": "a1"}), json!({"id": "2", "title": "two", "author.id": "a2"}), json!({"id": "3", "title": "three", "author.id": "a1"})],
    );
    assert_eq!(fx.bq("docs", "title", "author:\"Ann Lee\""), v(&["1", "3"]));
    assert_eq!(fx.bq("docs", "title", "author:(\"Ann Lee\" OR \"Ben Ortiz\") NOT three"), v(&["1", "2"]));
    assert_eq!(fx.bq("docs", "title", "author:\"Nobody\""), NONE);
    let e = fx.err("docs", &[("q", "*"), ("query_by", "title"), ("boolean_query", "author:ann NEAR/2 one")]);
    assert!(e.contains("no word positions"), "{e}");
}

// ---------------------------------------------------------------------------------------------------------------
// With q and filter_by (a field's expression); ranking and highlights

#[test]
fn q_and_boolean_query_both_have_to_match() {
    let fx = sample("with-q");
    assert_eq!(fx.ids("docs", &[("q", "customers"), ("query_by", TT), ("boolean_query", "contoso")]), v(&["1"]));
    assert_eq!(fx.ids("docs", &[("q", "profit"), ("query_by", TT), ("boolean_query", "NOT contoso")]), NONE);
}

#[test]
fn filter_by_narrows_a_boolean_search() {
    let fx = sample("with-filter");
    assert_eq!(
        fx.ids("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", "contoso"), ("filter_by", "kind:paper")]),
        v(&["2"])
    );
}

#[test]
fn field_expressions_combine_with_the_rest_of_the_filter() {
    let fx = sample("clause");
    let f = |q: &str| fx.ids("docs", &[("q", "*"), ("filter_by", q)]);
    assert_eq!(f("(title:(contoso NEAR/3 outage) || text:(contoso NEAR/3 outage)) && kind:web"), v(&["1", "6"]));
    // Any of the string fields, tags too.
    assert_eq!(f("title:(contoso) || text:(contoso) || tags:(contoso)"), v(&["1", "2", "3", "5", "6"]));
    assert_eq!(f("text:(profit) || kind:(paper)"), v(&["2", "3"]));
    // `field:!=(…)`: the documents the expression does not match; NOT inside does the same.
    assert_eq!(f("kind:web && title:!=(contoso) && text:!=(contoso)"), v(&["4", "5"]));
    assert_eq!(f("kind:web && title:(NOT contoso) && text:(NOT contoso)"), v(&["4", "5"]));
}

/// A field's expression finds what `boolean_query` finds with that field alone, for every operator.
#[test]
fn a_field_expression_finds_what_boolean_query_finds_on_that_field() {
    let fx = sample("expr-same");
    let queries = [
        "contoso",
        "contoso outage",
        "contoso OR orbix",
        "contoso NOT outage",
        "(contoso OR orbix) AND outage",
        "\"contoso network\"",
        "tel*",
        "c?ntoso",
        "*stra",
        "contoso NEAR/3 outage",
        "contoso ONEAR/3 outage",
        "outage ONEAR/3 contoso",
        "contoso{3,}",
        "contoso{2}",
        "contoso ATLEAST/2",
        "(contoso OR orbix) NEAR/2 (outage OR profit)",
    ];
    for q in queries {
        for field in ["title", "text", "tags"] {
            let filter = format!("{field}:({q})");
            assert_eq!(fx.ids("docs", &[("q", "*"), ("filter_by", &filter)]), fx.bq("docs", field, q), "{filter}");
        }
    }
}

/// What `field:(…)` takes and refuses: nested parentheses and `)` in quotes, `!=`, `:=` (v31's exact value), the
/// field's own prefixes only, an indexed string field, the nesting limit; geo values stay geo values.
#[test]
fn field_expression_syntax_and_refusals() {
    let fx = sample("expr-syntax");
    fx.collection(
        "places",
        json!([{"name": "name", "type": "string"}, {"name": "loc", "type": "geopoint"}, {"name": "n", "type": "int32"}, {"name": "hidden", "type": "string", "index": false, "optional": true}]),
        &[json!({"id": "1", "name": "Sydney (CBD) office", "loc": [-33.87, 151.21], "n": 1}), json!({"id": "2", "name": "Melbourne office", "loc": [-37.81, 144.96], "n": 2})],
    );
    let f = |coll: &str, q: &str| fx.ids(coll, &[("q", "*"), ("filter_by", q)]);
    let e = |coll: &str, q: &str| fx.err(coll, &[("q", "*"), ("filter_by", q)]);
    assert_eq!(f("docs", "title:((contoso OR orbix) NEAR/1 (outage OR profit)) && kind:web"), v(&["1", "3"]));
    assert_eq!(f("places", "name:(\"(CBD)\" OR melbourne)"), v(&["1", "2"]));
    assert_eq!(f("places", "name:!=(sydney)"), v(&["2"]));
    // `:=` keeps v31's exact match (of the value's words: the punctuation goes); a geopoint's parentheses are a
    // radius, as in v31.
    assert_eq!(f("places", "name:=(Sydney (CBD) office)"), v(&["1"]));
    assert_eq!(f("places", "name:=(Sydney office)"), NONE);
    assert_eq!(f("places", "loc:(-33.87, 151.21, 5 km)"), v(&["1"]));
    let err = e("docs", "title:(text:contoso)");
    assert!(err.starts_with("400 Error with filter field `title`:") && err.contains("text"), "{err}");
    assert!(e("places", "hidden:(x)").contains("needs an indexed field"), "{}", e("places", "hidden:(x)"));
    // Parentheses that do not close the value: v31's plain words, as before.
    assert_eq!(f("docs", "title:(contoso ()"), v(&["1", "3"]));
    let deep = format!("title:({}contoso{})", "(".repeat(130), ")".repeat(130));
    assert!(e("docs", &deep).starts_with("400 Error with filter field `title`:"), "{}", e("docs", &deep));
}

/// Wherever `filter_by` goes: `_eval` in `sort_by`, a scoped key's filter, a search's time budget, deletes by filter.
#[test]
fn field_expressions_wherever_a_filter_goes() {
    let fx = sample("expr-paths");
    let ids = |r: Value| -> Vec<String> {
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect()
    };
    // `_eval`: the matches of the expression first.
    let r = fx
        .search("docs", &[("q", "*"), ("sort_by", "_eval(text:(contoso NEAR/1 network)):desc"), ("per_page", "1")])
        .expect("eval");
    assert_eq!(ids(r), v(&["1"]));
    // A scoped key's embedded filter, ANDed with the caller's.
    let key = json!({"filter_by": "title:(contoso)"});
    assert_eq!(
        ids(fx.search_as("docs", &[("q", "*"), ("filter_by", "kind:web"), ("per_page", "250")], &key).expect("scoped"))
            .len(),
        2
    );
    // The search's time budget stops its walks, as `boolean_query`'s.
    let e = fx.err("docs", &[("q", "*"), ("filter_by", "text:(contoso NEAR/3 outage)"), ("search_cutoff_ms", "0")]);
    assert_eq!(e, "408 Request Timeout");
    // Deletes by filter.
    let c = fx.m().get("docs").expect("collection");
    let found = c.filter_with("text:(contoso NEAR/1 network)", fx.m(), true, 100).expect("filter").expect("ids").ids;
    let mut st = ts_engine::deletion::DeletionState::new(&found);
    while !ts_engine::deletion::stateful_remove_docs(&c, &mut st, 1000, fx.m()).expect("delete") {}
    assert_eq!(st.num_removed, 1);
    assert_eq!(fx.ids("docs", &[("q", "*"), ("filter_by", "title:(contoso)")]), v(&["3"]));
}

#[test]
fn more_words_rank_first_and_say_how_many() {
    let fx = sample("ranking");
    let r = fx.search("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", "contoso OR outage")]).expect("search");
    let order: Vec<&str> =
        r["hits"].as_array().expect("hits").iter().map(|h| h["document"]["id"].as_str().expect("id")).collect();
    assert_eq!(order[0], "1", "both words, in the title: {order:?}");
    assert_eq!(r["hits"][0]["text_match_info"]["tokens_matched"], json!(2));
    assert_eq!(r["hits"][0]["text_match_info"]["fields_matched"], json!(2));
    assert_eq!(r["found"], json!(4));
}

#[test]
fn highlights_mark_the_words_matched() {
    let fx = sample("highlight");
    let r = fx
        .search("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", "contoso NEAR/1 outage"), ("per_page", "1")])
        .expect("search");
    let hl = r["hits"][0]["highlight"]["title"]["snippet"].as_str().unwrap_or("");
    assert!(hl.contains("<mark>Contoso</mark>") && hl.contains("<mark>outage</mark>"), "{hl}");
    let r = fx.search("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", "universit*")]).expect("search");
    let hl = r["hits"][0]["highlight"]["title"]["snippet"].as_str().unwrap_or("");
    assert!(hl.contains("<mark>Universities</mark>") && hl.contains("<mark>university</mark>"), "{hl}");
}

#[test]
fn a_spent_budget_stops_the_walk() {
    let fx = sample("budget");
    // v31's `search_cutoff_ms`: a search the budget stops before it finds anything answers 408 (one that found some
    // says `search_cutoff: true`); the walk over documents of a NEAR stops at once with a budget of 0.
    let e = fx.err(
        "docs",
        &[("q", "*"), ("query_by", TT), ("boolean_query", "contoso NEAR/3 outage"), ("search_cutoff_ms", "0")],
    );
    assert_eq!(e, "408 Request Timeout");
    let r =
        fx.search("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", "contoso NEAR/3 outage")]).expect("search");
    assert_eq!((r["found"].clone(), r["search_cutoff"].clone()), (json!(3), json!(false)));
}

// ---------------------------------------------------------------------------------------------------------------
// Words as written: `case_sensitive` fields

fn cased(name: &str) -> Fx {
    let fx = Fx::new(name);
    fx.collection(
        "docs",
        json!([
            {"name": "title", "type": "string", "case_sensitive": true},
            {"name": "text", "type": "string"},
            {"name": "tags", "type": "string[]", "case_sensitive": true, "optional": true}
        ]),
        &[
            json!({"id": "1", "title": "Apple launches a new iPhone", "text": "Apple said", "tags": ["Apple Inc", "phones"]}),
            json!({"id": "2", "title": "An apple pie recipe", "text": "apple pie", "tags": ["food"]}),
            json!({"id": "3", "title": "APPLE shares fall", "text": "apple shares", "tags": ["markets"]}),
            json!({"id": "4", "title": "Apple results and apple cider", "text": "results", "tags": ["apple", "Cider"]}),
            json!({"id": "5", "title": "The U.S. economy and US rates at the Café and a cafe", "text": "us"}),
            json!({"id": "6", "title": "CAFÉ menu", "text": "x"}),
        ],
    );
    fx
}

#[test]
fn the_schema_says_which_fields_keep_case() {
    let fx = cased("schema");
    let s = fx.m().get("docs").expect("collection").summary_json();
    assert_eq!(s["fields"][0]["case_sensitive"], json!(true));
    assert!(s["fields"][1].get("case_sensitive").is_none());
    let e = fx
        .m()
        .create(json!({"name": "bad", "fields": [{"name": "n", "type": "int32", "case_sensitive": true}]}))
        .err()
        .expect("int32");
    assert!(e.message.contains("only allowed for string"), "{}", e.message);
    let e = fx
        .m()
        .create(json!({"name": "bad2", "fields": [{"name": "n", "type": "string", "ingress": "yes"}]}))
        .err()
        .expect("not a boolean");
    assert!(e.message.contains("ingress"), "{}", e.message);
}

#[test]
fn a_word_with_capitals_matches_that_spelling_only() {
    let fx = cased("capitals");
    assert_eq!(fx.bq("docs", "title", "apple"), v(&["1", "2", "3", "4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple)"), v(&["1", "4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(APPLE)"), v(&["3"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(iPhone)"), v(&["1"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Iphone)"), NONE);
}

#[test]
fn a_lowercase_word_matches_lowercase_only() {
    let fx = cased("lowercase");
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(apple)"), v(&["2", "4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple) NOT caseSensitive:(apple)"), v(&["1"]));
}

#[test]
fn spelling_is_letters_and_digits_without_accents() {
    let fx = cased("spelling");
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(US)"), v(&["5"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(U.S.)"), v(&["5"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(us)"), NONE);
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Café)"), v(&["5"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Cafe)"), v(&["5"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(cafe)"), v(&["5"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(CAFE)"), v(&["6"]));
}

#[test]
fn case_sensitive_phrases_patterns_proximity_and_frequency() {
    let fx = cased("case-operators");
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(\"apple cider\")"), v(&["4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(\"Apple cider\")"), NONE);
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Appl*)"), v(&["1", "4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(A*E)"), v(&["3"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(appl?)"), v(&["2", "4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple) NEAR/4 iphone"), v(&["1"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple) NEAR/3 iphone"), NONE);
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(apple OR Apple){2}"), v(&["4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple OR APPLE)"), v(&["1", "3", "4"]));
}

#[test]
fn case_sensitive_on_an_array() {
    let fx = cased("case-array");
    assert_eq!(fx.bq("docs", "tags", "caseSensitive:(Apple)"), v(&["1"]));
    assert_eq!(fx.bq("docs", "tags", "caseSensitive:(apple)"), v(&["4"]));
    assert_eq!(fx.bq("docs", "tags", "caseSensitive:(\"Apple Inc\")"), v(&["1"]));
}

#[test]
fn case_sensitive_reads_the_fields_that_keep_case() {
    let fx = cased("case-scope");
    // In title,text only title keeps case: the text is left out of `caseSensitive:`, the rest of the query reads both.
    assert_eq!(fx.bq("docs", "title,text", "caseSensitive:(apple) AND pie"), v(&["2"]));
    let e = fx.err("docs", &[("q", "*"), ("query_by", "text"), ("boolean_query", "caseSensitive:(Apple)")]);
    assert!(e.contains("case_sensitive") && e.contains("text"), "{e}");
    let e = fx.err("docs", &[("q", "*"), ("query_by", "title"), ("boolean_query", "caseSensitive:(text:Apple)")]);
    assert!(e.contains("on field `text`"), "{e}");
    // A field's expression in `filter_by`.
    assert_eq!(fx.ids("docs", &[("q", "*"), ("filter_by", "title:(caseSensitive:(APPLE))")]), v(&["3"]));
    let e = fx.err("docs", &[("q", "*"), ("filter_by", "text:(caseSensitive:(Apple))")]);
    assert!(e.contains("case_sensitive") && e.contains("text"), "{e}");
}

#[test]
fn q_with_case_sensitive_searches_as_written() {
    let fx = cased("q-case");
    let q = |query: &str| fx.ids("docs", &[("q", query), ("query_by", "title"), ("case_sensitive", "true")]);
    assert_eq!(fx.ids("docs", &[("q", "Apple"), ("query_by", "title")]), v(&["1", "2", "3", "4"]));
    assert_eq!(q("Apple"), v(&["1", "4"]));
    assert_eq!(q("apple"), v(&["2", "4"]));
    assert_eq!(q("APPLE"), v(&["3"]));
    assert_eq!(q("App"), v(&["1", "4"]), "a prefix as written");
    assert_eq!(q("\"apple cider\""), v(&["4"]));
    assert_eq!(q("\"Apple cider\""), NONE);
    assert_eq!(q("Apple -iPhone"), v(&["4"]));
    assert_eq!(q("US"), v(&["5"]));
    assert_eq!(q("Café"), v(&["5"]));
    // One per `query_by` field: title as written, text as usual.
    assert_eq!(
        fx.ids("docs", &[("q", "APPLE"), ("query_by", "title,text"), ("case_sensitive", "true,false")]),
        v(&["1", "2", "3"])
    );
    let e = fx.err("docs", &[("q", "Apple"), ("query_by", "text"), ("case_sensitive", "true")]);
    assert!(e.contains("not indexed as written"), "{e}");
}

/// Several words as written, each required (`drop_tokens_threshold` 0): the second word is looked for in the fields
/// the first was found in, in their as-written index (before, it was looked for in the stemmed one, where `Apple`
/// and `launches` are not words, and nothing was found).
#[test]
fn q_with_case_sensitive_finds_several_words_together() {
    let fx = cased("q-case-words");
    let q = |query: &str| {
        fx.ids(
            "docs",
            &[("q", query), ("query_by", "title"), ("case_sensitive", "true"), ("drop_tokens_threshold", "0")],
        )
    };
    assert_eq!(q("Apple launches"), v(&["1"]));
    assert_eq!(q("Apple results"), v(&["4"]));
    assert_eq!(q("apple cider"), v(&["4"]));
    assert_eq!(q("apple launches"), NONE);
    assert_eq!(q("APPLE shares"), v(&["3"]));
}

#[test]
fn case_highlights_mark_the_spelling_matched_only() {
    let fx = cased("case-highlight");
    let snippet = |params: &[(&str, &str)]| -> String {
        let r = fx.search("docs", params).expect("search");
        let hit = r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .find(|h| h["document"]["id"] == json!("4"))
            .cloned()
            .expect("doc 4");
        hit["highlight"]["title"]["snippet"].as_str().unwrap_or("").to_string()
    };
    let hl = snippet(&[("q", "Apple"), ("query_by", "title"), ("case_sensitive", "true")]);
    assert!(hl.contains("<mark>Apple</mark>") && !hl.contains("<mark>apple</mark>"), "{hl}");
    let hl = snippet(&[("q", "*"), ("query_by", "title"), ("boolean_query", "caseSensitive:(apple)")]);
    assert!(hl.contains("<mark>apple</mark>") && !hl.contains("<mark>Apple</mark>"), "{hl}");
    let hl = snippet(&[("q", "*"), ("query_by", "title"), ("boolean_query", "caseSensitive:(Apple) AND cider")]);
    assert!(
        hl.contains("<mark>Apple</mark>") && hl.contains("<mark>cider</mark>") && !hl.contains("<mark>apple</mark>"),
        "{hl}"
    );
}

#[test]
fn a_possessive_is_also_its_word() {
    let fx = Fx::new("possessive");
    fx.collection(
        "p",
        json!([{"name": "title", "type": "string", "case_sensitive": true}]),
        &[
            json!({"id": "1", "title": "Deloitte’s results"}),
            json!({"id": "2", "title": "Deloitte's audit."}),
            json!({"id": "3", "title": "Deloitte hires"}),
            json!({"id": "4", "title": "deloitte’s rival"}),
            json!({"id": "5", "title": "Deloittes Ltd"}),
        ],
    );
    // The word as written finds its possessives; the possessive as written finds what v31 found.
    assert_eq!(fx.bq("p", "title", "caseSensitive:(Deloitte)"), v(&["1", "2", "3"]));
    assert_eq!(fx.bq("p", "title", "caseSensitive:(deloitte)"), v(&["4"]));
    assert_eq!(fx.bq("p", "title", "caseSensitive:(Deloitte’s)"), v(&["1", "2", "5"]));
    assert_eq!(fx.bq("p", "title", "caseSensitive:(Deloittes)"), v(&["1", "2", "5"]));
    assert_eq!(fx.bq("p", "title", "Deloitte"), v(&["1", "2", "3", "4"]));
    assert_eq!(fx.bq("p", "title", "Deloittes"), v(&["1", "2", "4", "5"]));
    assert_eq!(fx.bq("p", "title", "\"Deloitte results\""), v(&["1"]));
    assert_eq!(fx.bq("p", "title", "\"Deloitte's results\""), v(&["1"]));
    let q = |q: &str, case: &str| {
        fx.ids(
            "p",
            &[("q", q), ("query_by", "title"), ("case_sensitive", case), ("prefix", "false"), ("num_typos", "0")],
        )
    };
    assert_eq!(q("Deloitte", "true"), v(&["1", "2", "3"]));
    assert_eq!(q("Deloitte", "false"), v(&["1", "2", "3", "4"]));
    let snippet = |q: &str, prefix: &str| {
        let r = fx
            .search(
                "p",
                &[("q", q), ("query_by", "title"), ("prefix", prefix), ("num_typos", "0"), ("filter_by", "id:1")],
            )
            .expect("search");
        r["hits"][0]["highlight"]["title"]["snippet"].clone()
    };
    assert_eq!(snippet("Deloitte", "false"), json!("<mark>Deloitte’s</mark> results"));
    assert_eq!(snippet("Deloi", "true"), json!("<mark>Deloi</mark>tte’s results"));
    // A change takes the word out with the token.
    fx.write("p", "upsert", &[json!({"id": "1", "title": "Other results"})]);
    assert_eq!(fx.bq("p", "title", "caseSensitive:(Deloitte)"), v(&["2", "3"]));
    assert_eq!(fx.bq("p", "title", "Deloitte"), v(&["2", "3", "4"]));
}

/// typesense#3216: with typos off a Cyrillic word only finds itself, and a prefix only the words it starts.
#[test]
fn cyrillic_letters_stay_apart() {
    if ts_text::icu::icu().is_none() {
        return;
    }
    let fx = Fx::new("cyrillic");
    fx.collection(
        "c",
        json!([{"name": "title", "type": "string", "locale": "ru"}]),
        &[
            json!({"id": "1", "title": "шарики"}),
            json!({"id": "2", "title": "жара"}),
            json!({"id": "3", "title": "чай"}),
            json!({"id": "4", "title": "каша"}),
            json!({"id": "5", "title": "касса"}),
        ],
    );
    let q =
        |q: &str, prefix: &str| fx.ids("c", &[("q", q), ("query_by", "title"), ("prefix", prefix), ("num_typos", "0")]);
    for word in ["сарики", "зара", "цай"] {
        assert_eq!(q(word, "false"), v(NONE), "{word}");
    }
    assert_eq!(q("шарики", "false"), v(&["1"]));
    assert_eq!(q("кас", "true"), v(&["5"]));
    assert_eq!(q("каш", "true"), v(&["4"]));
}

#[test]
fn a_stemmed_field_as_written_is_unstemmed() {
    let fx = Fx::new("stemmed");
    fx.collection(
        "s",
        json!([{"name": "body", "type": "string", "stem": true, "case_sensitive": true}]),
        &[
            json!({"id": "1", "body": "Apples and Apple"}),
            json!({"id": "2", "body": "apples only"}),
            json!({"id": "3", "body": "APPLES"}),
        ],
    );
    assert_eq!(fx.bq("s", "body", "apple"), v(&["1", "2", "3"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(Apple)"), v(&["1"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(apples)"), v(&["2"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(Apple*)"), v(&["1"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(APPLE*)"), v(&["3"]));
}

#[test]
fn updates_and_deletes_keep_the_spellings_right() {
    let fx = cased("case-writes");
    fx.write("docs", "update", &[json!({"id": "1", "title": "apple launches a new phone"})]);
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple)"), v(&["4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(apple)"), v(&["1", "2", "4"]));
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(iPhone)"), NONE);
    fx.m().get("docs").expect("collection").remove("4", fx.m()).expect("delete");
    assert_eq!(fx.bq("docs", "title", "caseSensitive:(Apple)"), NONE);
    assert_eq!(fx.bq("docs", "tags", "caseSensitive:(Cider)"), NONE);
}

#[test]
fn an_alter_turns_case_on_for_the_documents_already_there() {
    let fx = Fx::new("case-alter");
    fx.collection(
        "c",
        json!([{"name": "title", "type": "string"}]),
        &[json!({"id": "1", "title": "Apple"}), json!({"id": "2", "title": "apple"})],
    );
    assert!(
        fx.err("c", &[("q", "*"), ("query_by", "title"), ("boolean_query", "caseSensitive:(Apple)")])
            .contains("case_sensitive")
    );
    let mut alter = json!({"fields": [{"name": "title", "drop": true}, {"name": "title", "type": "string", "case_sensitive": true}]});
    fx.m().alter_collection("c", &mut alter).expect("alter");
    assert_eq!(fx.bq("c", "title", "caseSensitive:(Apple)"), v(&["1"]));
    // And off again.
    let mut alter = json!({"fields": [{"name": "title", "drop": true}, {"name": "title", "type": "string"}]});
    fx.m().alter_collection("c", &mut alter).expect("alter");
    assert!(
        fx.err("c", &[("q", "*"), ("query_by", "title"), ("boolean_query", "caseSensitive:(Apple)")])
            .contains("case_sensitive")
    );
}

// ---------------------------------------------------------------------------------------------------------------
// The first paragraph: `ingress` fields

fn lead(name: &str) -> Fx {
    let fx = Fx::new(name);
    fx.collection(
        "docs",
        json!([
            {"name": "title", "type": "string"},
            {"name": "text", "type": "string", "ingress": true, "case_sensitive": true},
            {"name": "paras", "type": "string[]", "ingress": true, "optional": true}
        ]),
        &[
            json!({"id": "1", "title": "a", "text": "Contoso announced a deal.\n\nOrbix responded later."}),
            json!({"id": "2", "title": "b", "text": "\nOrbix first.\nContoso second."}),
            json!({"id": "3", "title": "c", "text": "contoso only paragraph, no break\n"}),
            json!({"id": "4", "title": "d", "text": "none", "paras": ["Orbix lead", "Contoso body"]}),
        ],
    );
    fx
}

#[test]
fn ingress_reads_the_first_paragraph() {
    let fx = lead("ingress");
    assert_eq!(fx.bq("docs", TT, "contoso"), v(&["1", "2", "3"]));
    assert_eq!(fx.bq("docs", TT, "ingress:contoso"), v(&["1", "3"]));
    assert_eq!(fx.bq("docs", TT, "ingress:\"announced a deal\""), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "ingress:\"deal orbix\""), NONE);
    assert_eq!(fx.bq("docs", TT, "ingress:(contoso NEAR/3 deal)"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "ingress:respond*"), NONE);
    assert_eq!(fx.bq("docs", TT, "orbix AND NOT ingress:orbix"), v(&["1"]));
}

#[test]
fn ingress_of_an_array_is_its_first_element() {
    let fx = lead("ingress-array");
    assert_eq!(fx.bq("docs", TT, "ingress:orbix"), v(&["2", "4"]));
    assert_eq!(fx.bq("docs", TT, "ingress:(orbix{1})"), v(&["2", "4"]));
}

#[test]
fn ingress_with_case_and_in_the_filter_clause() {
    let fx = lead("ingress-case");
    assert_eq!(fx.bq("docs", TT, "ingress:caseSensitive:(Contoso)"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "ingress:caseSensitive:(contoso)"), v(&["3"]));
    // In `filter_by`, on each field whose first paragraph it is; a field without `ingress` is refused.
    assert_eq!(
        fx.ids("docs", &[("q", "*"), ("filter_by", "text:(ingress:contoso) || paras:(ingress:contoso)")]),
        v(&["1", "3"])
    );
    let e = fx.err("docs", &[("q", "*"), ("filter_by", "title:(ingress:contoso)")]);
    assert!(e.contains("`ingress:` needs a field"), "{e}");
}

#[test]
fn ingress_follows_updates() {
    let fx = lead("ingress-writes");
    fx.write(
        "docs",
        "update",
        &[
            json!({"id": "3", "text": "Intro.\ncontoso later"}),
            json!({"id": "2", "text": "Orbix and Contoso, one paragraph"}),
        ],
    );
    assert_eq!(fx.bq("docs", TT, "ingress:contoso"), v(&["1", "2"]));
}

#[test]
fn ingress_needs_an_ingress_field() {
    let fx = sample("ingress-none");
    let e = fx.err("docs", &[("q", "*"), ("query_by", TT), ("boolean_query", "ingress:contoso")]);
    assert!(e.contains("\"ingress\": true"), "{e}");
}

// ---------------------------------------------------------------------------------------------------------------
// After a restart

#[test]
fn spellings_and_paragraph_ends_come_back_after_a_restart() {
    let mut fx = lead("restart");
    let want = [
        ("ingress:contoso", v(&["1", "3"])),
        ("ingress:caseSensitive:(Contoso)", v(&["1"])),
        ("caseSensitive:(contoso)", v(&["3"])),
        ("ingress:orbix", v(&["2", "4"])),
    ];
    // Rebuilt from the store (no snapshot yet), then read from a snapshot.
    for snapshot in [false, true] {
        fx.open();
        for (q, ids) in &want {
            assert_eq!(&fx.bq("docs", TT, q), ids, "{q} (from a snapshot: {snapshot})");
        }
        fx.m().snapshot_all();
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The cases the coverage report found without a test

#[test]
fn every_text_match_type_ranks_more_words_first() {
    let fx = sample("match-types");
    for t in ["max_score", "max_weight", "sum_score"] {
        let r = fx
            .search(
                "docs",
                &[("q", "*"), ("query_by", TT), ("boolean_query", "contoso OR outage"), ("text_match_type", t)],
            )
            .expect("search");
        assert_eq!(r["hits"][0]["document"]["id"], json!("1"), "{t}");
        assert_eq!(r["found"], json!(4), "{t}");
    }
}

#[test]
fn a_reference_field_in_the_filter_clause_and_its_refusals() {
    let fx = Fx::new("reference-more");
    fx.collection(
        "authors",
        json!([{"name": "name", "type": "string"}]),
        &[json!({"id": "a1", "name": "Ann Lee"}), json!({"id": "a2", "name": "Ben Ortiz"})],
    );
    fx.collection(
        "docs",
        json!([{"name": "title", "type": "string"}, {"name": "author.id", "type": "string", "reference": "authors.id"}]),
        &[json!({"id": "1", "title": "one", "author.id": "a1"}), json!({"id": "2", "title": "two", "author.id": "a2"})],
    );
    assert_eq!(fx.bq("docs", "title", "author:(NOT \"Ann Lee\")"), v(&["2"]));
    assert_eq!(fx.bq("docs", "title", "author:(\"Ann Lee\" AND NOT \"Ben Ortiz\")"), v(&["1"]));
    // In `filter_by`, the referenced collection's field itself: `$authors(name:(…))`.
    assert_eq!(fx.ids("docs", &[("q", "*"), ("filter_by", "$authors(name:(\"Ben Ortiz\"))")]), v(&["2"]));
    let e = |q: &str| fx.err("docs", &[("q", "*"), ("query_by", "title"), ("boolean_query", q)]);
    assert!(
        e("author:(\"Ann\" NEAR/2 \"Lee\")").contains("takes values, OR, AND and NOT"),
        "{}",
        e("author:(\"Ann\" NEAR/2 \"Lee\")")
    );
    assert!(e("author:\"a`b\"").contains("cannot hold a backtick"), "{}", e("author:\"a`b\""));
    // A referenced collection without `name`: the lookup's error, named.
    fx.collection("desks", json!([{"name": "label", "type": "string"}]), &[json!({"id": "d1", "label": "Business"})]);
    fx.collection(
        "pieces",
        json!([{"name": "title", "type": "string"}, {"name": "desk.id", "type": "string", "reference": "desks.id"}]),
        &[json!({"id": "1", "title": "x", "desk.id": "d1"})],
    );
    let e = fx.err("pieces", &[("q", "*"), ("query_by", "title"), ("boolean_query", "desk:Business")]);
    assert!(e.contains("`desk:Business`"), "{e}");
}

#[test]
fn prefixes_inside_near_and_phrases_in_the_first_paragraph() {
    let fx = sample("prefix-near");
    // `title:` binds tighter than NEAR: contoso in the title, near an outage in the title.
    assert_eq!(fx.bq("docs", TT, "title:contoso NEAR/1 outage"), v(&["1"]));
    assert_eq!(fx.bq("docs", TT, "text:contoso NEAR/1 outage"), NONE);
    let fx = lead("ingress-near");
    assert_eq!(fx.bq("docs", TT, "ingress:contoso NEAR/3 deal"), v(&["1"]));
    // 3 has no break: all of it is the first paragraph.
    assert_eq!(fx.bq("docs", TT, "ingress:\"only paragraph\""), v(&["3"]));
}

#[test]
fn a_field_with_its_own_separators() {
    let fx = Fx::new("separators");
    fx.collection(
        "s",
        json!([{"name": "body", "type": "string", "token_separators": ["-"], "case_sensitive": true}]),
        &[json!({"id": "1", "body": "covid-19 cases"}), json!({"id": "2", "body": "COVID cases"})],
    );
    assert_eq!(fx.bq("s", "body", "covid"), v(&["1", "2"]));
    assert_eq!(fx.bq("s", "body", "\"covid-19\""), v(&["1"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(COVID)"), v(&["2"]));
    assert_eq!(fx.ids("s", &[("q", "*"), ("filter_by", "body:(caseSensitive:(covid) NEAR/1 \"19\")")]), v(&["1"]));
    let e = fx.err("s", &[("q", "*"), ("query_by", "body"), ("boolean_query", "covid-1*")]);
    assert!(e.contains("cannot hold a separator"), "{e}");
}

#[test]
fn without_query_by_every_string_field_is_searched() {
    let fx = sample("no-query-by");
    // 5 holds contoso in its tags only.
    assert_eq!(fx.ids("docs", &[("q", "*"), ("boolean_query", "contoso")]), v(&["1", "2", "3", "5", "6"]));
}

#[test]
fn spellings_are_cut_where_the_field_cuts_its_tokens() {
    let fx = Fx::new("truncate");
    fx.collection(
        "s",
        json!([{"name": "body", "type": "string", "case_sensitive": true, "truncate_len": 5}]),
        &[json!({"id": "1", "body": "Contosonetwork"}), json!({"id": "2", "body": "contosonetwork"})],
    );
    assert_eq!(fx.bq("s", "body", "conto"), v(&["1", "2"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(Conto)"), v(&["1"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(conto)"), v(&["2"]));
    // Cut at a character boundary: `Мо` is 4 bytes, `Мос` 6.
    fx.write("s", "create", &[json!({"id": "3", "body": "Москва"})]);
    assert_eq!(fx.bq("s", "body", "caseSensitive:(Мо)"), v(&["3"]));
}

#[test]
fn letters_without_a_latin_spelling_are_kept() {
    let fx = Fx::new("non-latin");
    fx.collection(
        "s",
        json!([{"name": "body", "type": "string", "case_sensitive": true}]),
        &[json!({"id": "1", "body": "Москва metro"}), json!({"id": "2", "body": "москва metro"})],
    );
    assert_eq!(fx.bq("s", "body", "caseSensitive:(Москва)"), v(&["1"]));
    assert_eq!(fx.bq("s", "body", "caseSensitive:(москва)"), v(&["2"]));
}

#[test]
fn many_spellings_highlight_as_few() {
    // More than 32 spellings matched: the highlighter analyzes the hit's text instead of a lookup per spelling.
    let fx = Fx::new("many-spellings");
    let words: Vec<String> = (0..40).map(|i| format!("Word{i}")).collect();
    fx.collection(
        "s",
        json!([{"name": "body", "type": "string", "case_sensitive": true}]),
        &[json!({"id": "1", "body": format!("{} word3 WORD4", words.join(" "))})],
    );
    let r = fx
        .search(
            "s",
            &[
                ("q", "*"),
                ("query_by", "body"),
                ("boolean_query", "caseSensitive:(Word*)"),
                ("highlight_full_fields", "body"),
            ],
        )
        .expect("search");
    let value = r["hits"][0]["highlight"]["body"]["value"].as_str().unwrap_or("").to_string();
    assert!(value.contains("<mark>Word0</mark>") && value.contains("<mark>Word39</mark>"), "{value}");
    assert!(!value.contains("<mark>word3</mark>") && !value.contains("<mark>WORD4</mark>"), "{value}");
}

/// A scoped key's join policy covers what `boolean_query` joins: a reference field's collection and its `name`
/// (`author:` searches `$authors(name:=…)`), refused as that filter is (without the check a key whose policy left
/// `authors` out, or denied its `name`, could still search by it). A field's expression inside a join is a leaf of
/// that field, checked as any other.
#[test]
fn a_join_policy_covers_what_a_boolean_query_joins_and_reads() {
    let fx = Fx::new("join-policy");
    fx.collection(
        "authors",
        json!([{"name": "name", "type": "string"}, {"name": "notes", "type": "string"}]),
        &[
            json!({"id": "a1", "name": "Ann Lee", "notes": "secret source"}),
            json!({"id": "a2", "name": "Ben Ortiz", "notes": "public"}),
        ],
    );
    fx.collection(
        "docs",
        json!([{"name": "title", "type": "string"}, {"name": "author.id", "type": "string", "reference": "authors.id"}]),
        &[json!({"id": "1", "title": "one", "author.id": "a1"}), json!({"id": "2", "title": "two", "author.id": "a2"})],
    );
    let key = |policy: Value| json!({"__typesense_join_policy": policy});
    let ids = |r: Value| -> Vec<String> {
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| h["document"]["id"].as_str().expect("id").to_string())
            .collect()
    };
    let by_param = [("q", "*"), ("query_by", "title"), ("boolean_query", "author:\"Ann Lee\"")];
    let by_clause = [("q", "*"), ("query_by", "title"), ("filter_by", "$authors(name:(\"Ann Lee\"))")];
    let as_filter = [("q", "*"), ("query_by", "title"), ("filter_by", "$authors(name:=`Ann Lee`)")];
    // Allowed: the join and `name`.
    let allowed = key(json!({"authors": {"allowed_fields": ["name"]}}));
    assert_eq!(ids(fx.search_as("docs", &by_param, &allowed).expect("allowed")), v(&["1"]));
    assert_eq!(ids(fx.search_as("docs", &by_clause, &allowed).expect("allowed")), v(&["1"]));
    // `authors` left out of the policy, or its `name` denied: refused, as the filter it stands for.
    for policy in [
        json!({"desks": {}}),
        json!({"authors": {"allowed_fields": ["notes"]}}),
        json!({"authors": {"denied_fields": ["name"]}}),
    ] {
        let k = key(policy.clone());
        let want = fx.search_as("docs", &as_filter, &k).expect_err("the filter is refused");
        assert!(want.starts_with("403") || want.starts_with("400"), "{want}");
        assert_eq!(fx.search_as("docs", &by_param, &k).expect_err("boolean_query is refused"), want, "{policy}");
        assert_eq!(fx.search_as("docs", &by_clause, &k).expect_err("the expression is refused"), want, "{policy}");
    }
    // Inside a join, an expression on an allowed field answers; on a denied one it is refused.
    let only_name = key(json!({"authors": {"allowed_fields": ["name"]}}));
    let joined = |q: &str| [("q", "*"), ("query_by", "title"), ("filter_by", format!("$authors({q})").leak() as &str)];
    assert_eq!(ids(fx.search_as("docs", &joined("name:(Ann)"), &only_name).expect("an allowed field")), v(&["1"]));
    let e = fx.search_as("docs", &joined("notes:(secret)"), &only_name).expect_err("a denied field");
    assert!(e.contains("403") && e.contains("`notes`"), "{e}");
    assert_eq!(ids(fx.search_as("docs", &joined("notes:(secret)"), &json!({})).expect("no policy")), v(&["1"]));
}

/// What the options and the parameter refuse: `case_sensitive` and `ingress` on a field with no index (they would do
/// nothing), and a `case_sensitive` list that is neither one value nor one per `query_by` field (as `prefix`).
#[test]
fn case_and_ingress_options_and_the_parameter_refuse_what_would_do_nothing() {
    let fx = sample("refusals");
    for prop in ["case_sensitive", "ingress"] {
        let Err(e) = fx.m().create(json!({"name": format!("c_{prop}"), "fields": [{"name": "body", "type": "string", "index": false, "optional": true, prop: true}]})) else {
            panic!("{prop} on a field with no index should be refused")
        };
        assert!(e.code == 400 && e.message.contains("needs an indexed field"), "{prop}: {}", e.message);
    }
    let e = fx.err("docs", &[("q", "contoso"), ("query_by", "title,text"), ("case_sensitive", "true,false,true")]);
    assert!(e.starts_with("400") && e.contains("`case_sensitive`"), "{e}");
}

/// A pattern's walk over the dictionary stops with the search's time budget (`search_cutoff_ms`): a leading `*` reads
/// every term, and a spent budget stops it after the first 1024, the search saying `search_cutoff`.
#[test]
fn a_spent_budget_stops_a_patterns_walk_over_the_dictionary() {
    let fx = Fx::new("pattern-budget");
    let docs: Vec<Value> = (0..3000).map(|i| json!({"id": i.to_string(), "body": format!("w{i:05}x")})).collect();
    fx.collection("words", json!([{"name": "body", "type": "string"}]), &docs);
    let all = fx.search("words", &[("q", "*"), ("query_by", "body"), ("boolean_query", "*x")]).expect("search");
    assert_eq!((all["found"].clone(), all["search_cutoff"].clone()), (json!(3000), json!(false)));
    let cut =
        fx.search("words", &[("q", "*"), ("query_by", "body"), ("boolean_query", "*x"), ("search_cutoff_ms", "0")]);
    match cut {
        Ok(r) => assert!(r["search_cutoff"] == json!(true) && r["found"].as_u64().is_some_and(|n| n < 3000), "{r}"),
        Err(e) => assert_eq!(e, "408 Request Timeout"),
    }
}

/// `ingress:` marks its words in the first paragraph only (an array: its first element), not their later occurrences;
/// the same word searched anywhere too is marked everywhere.
#[test]
fn ingress_highlights_mark_the_first_paragraph_only() {
    let fx = Fx::new("ingress-highlight");
    fx.collection(
        "n",
        json!([{"name": "text", "type": "string", "ingress": true}, {"name": "paras", "type": "string[]", "ingress": true, "optional": true}]),
        &[json!({"id": "1", "text": "Orbix deal today\n\nContoso and Orbix later", "paras": ["Orbix lead", "Orbix body"]})],
    );
    let hl = |q: &str| -> Value {
        let r = fx
            .search(
                "n",
                &[
                    ("q", "*"),
                    ("query_by", "text,paras"),
                    ("boolean_query", q),
                    ("highlight_full_fields", "text,paras"),
                ],
            )
            .expect("search");
        r["hits"][0]["highlight"].clone()
    };
    let h = hl("ingress:orbix");
    let text = h["text"]["value"].as_str().unwrap_or("");
    assert_eq!(text.matches("<mark>").count(), 1, "{h}");
    assert!(text.starts_with("<mark>Orbix</mark> deal"), "{h}");
    assert!(h["paras"][0]["value"].as_str().is_some_and(|v| v.contains("<mark>Orbix</mark>")), "{h}");
    assert!(!h["paras"][1]["value"].as_str().unwrap_or("").contains("<mark>"), "{h}");
    // Searched anywhere too: every occurrence.
    let h = hl("ingress:orbix OR orbix");
    assert_eq!(h["text"]["value"].as_str().unwrap_or("").matches("<mark>").count(), 2, "{h}");
    // A word searched anywhere next to one searched in the first paragraph only: the later one still marked.
    let h = hl("ingress:orbix AND contoso");
    let text = h["text"]["value"].as_str().unwrap_or("");
    assert!(
        text.starts_with("<mark>Orbix</mark> deal") && text.contains("<mark>Contoso</mark> and Orbix later"),
        "{h}"
    );
    assert!(!h["paras"][1]["value"].as_str().unwrap_or("").contains("<mark>"), "{h}");
}

/// Ranked as `q` ranks: a boolean query of words finds what `q` with those words finds (no typos, no prefix, no
/// dropped words), in the same order, with the same `_text_match`, for every text match type and with weights.
#[test]
fn a_boolean_query_ranks_as_q_ranks() {
    let fx = sample("rank-as-q");
    let hits = |r: Value| -> Vec<(String, Value)> {
        r["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .map(|h| (h["document"]["id"].as_str().expect("id").to_string(), h["text_match"].clone()))
            .collect()
    };
    for words in ["contoso", "contoso outage", "outage contoso network", "orbix outage"] {
        for (by, weights) in [(TT, ""), ("text,title", ""), (TT, "1,4"), ("title,text,tags", "")] {
            for match_type in ["max_score", "max_weight", "sum_score"] {
                let mut common = vec![("query_by", by), ("text_match_type", match_type), ("per_page", "250")];
                if !weights.is_empty() {
                    common.push(("query_by_weights", weights));
                }
                let by_q = [
                    common.as_slice(),
                    &[("q", words), ("num_typos", "0"), ("prefix", "false"), ("drop_tokens_threshold", "0")],
                ]
                .concat();
                let by_bool = [common.as_slice(), &[("q", "*"), ("boolean_query", words)]].concat();
                let (q, b) =
                    (hits(fx.search("docs", &by_q).expect("q")), hits(fx.search("docs", &by_bool).expect("boolean")));
                assert_eq!(b, q, "{words:?} by {by} weights {weights:?} {match_type}");
            }
        }
    }
}
