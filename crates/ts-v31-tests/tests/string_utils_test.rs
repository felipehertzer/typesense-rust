//! v31 `test/string_utils_test.cpp`, ported (see `src/lib.rs`): v31's `StringUtils` helpers are the Rust
//! functions that do their work (the query string parser, filter tokenizer, facet and include/exclude
//! splitters, the curation helpers, the API key HMAC, the query truncation).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    dead_code,
    clippy::all
)]

use std::collections::BTreeMap;
use ts_v31_tests::*;

fn tokenize_test_helper(filter_query: &str, token_list: &[&str]) {
    let tokens = ts_query::filter::tokenize_filter_query(filter_query).expect("tokenized");
    assert_eq!(token_list.len(), tokens.len(), "{filter_query}: {tokens:?}");
    for (i, t) in tokens.iter().enumerate() {
        assert_eq!(token_list[i], t, "{filter_query}");
    }
}

fn split_include_exclude_test_helper(include_exclude_fields: &str, expected: &[&str]) {
    let output = ts_query::params::split_include_exclude_fields(include_exclude_fields).expect("split");
    assert_eq!(expected.len(), output.len(), "{include_exclude_fields}: {output:?}");
    for (i, o) in output.iter().enumerate() {
        assert_eq!(expected[i], o);
    }
}

fn parse_qs(qs: &str) -> BTreeMap<String, String> {
    let mut qmap = BTreeMap::new();
    ts_server::http::parse_query_string(qs, &mut qmap);
    qmap
}
#[test]
fn HMAC() {
    // `StringUtils::hmac`: the scoped key's digest.
    let digest1 = ts_auth::hmac_sha256_base64(b"KeyVal", b"{\"filter_by\": \"user_id:1080\"}");
    assert_eq!("IvjqWNZ5M5ElcvbMoXj45BxkQrZG4ZKEaNQoRioCx2s=", digest1);
}

#[test]
fn UInt32Validation() {
    let big_num = "99999999999999999999999999999999";
    assert!(!ts_engine::cnum::is_uint32(big_num));
}

#[test]
fn ShouldSplitString() {
    // `StringUtils::split(text, out, delim)` with its defaults (trimmed, empty parts dropped): `split_trimmed`.
    let obj1 = json!({"s": "Line one.\nLine two.\n"});
    let obj2 = json!({"s": "Line 1.\nLine 2.\n"});
    let text = format!("{}\n{}", obj1.dump(), obj2.dump());
    let lines = ts_schema::split_trimmed(&text, '\n');
    assert_eq!("{\"s\":\"Line one.\\nLine two.\\n\"}", lines[0]);
    assert_eq!("{\"s\":\"Line 1.\\nLine 2.\\n\"}", lines[1]);
    // empty string should produce empty list
    assert!(ts_schema::split_trimmed("", '\n').is_empty());
    // DEV: v31's `start_index` / `max_values` and untrimmed modes have no Rust caller (the import splits its
    // body on '\n' as a whole), so they are not ported.
    let comma_space_parts = ts_schema::split_trimmed("foo, bar", ',');
    assert_eq!("foo", comma_space_parts[0]);
    assert_eq!("bar", comma_space_parts[1]);
}

#[test]
fn ShouldComputeSHA256() {
    assert_eq!("c3ab8ff13720e8ad9047dd39466b3c8974e592c2fa383d4a3960714caef0c4f2", ts_auth::hash_sha256("foobar"));
    assert_eq!(
        "d8705968091d40b60436675240712c584c187eef091514d4092483dc342ca3de",
        ts_auth::hash_sha256("some random key")
    );
    assert_eq!(
        "6613f67d3d78d48e2678faf55c33fabc5895c538ce70ea10218ce9b7eccbf394",
        ts_auth::hash_sha256("791a27668b3e01fc6ab3482b6e6a36255154df3ecd7dcec")
    );
}

#[test]
fn ShouldCheckFloat() {
    let is_float = ts_engine::cnum::is_float;
    assert!(is_float("0.23"));
    assert!(is_float("9.872019290924072e-07"));
    assert!(!is_float("4.2f"));
    assert!(!is_float("-5.3f"));
    assert!(!is_float("+6.2f"));
    assert!(!is_float("0.x87"));
    assert!(!is_float("1.0.0"));
    assert!(!is_float("2f"));
    assert!(!is_float("2.0f1"));
}

#[test]
fn ShouldParseQueryString() {
    let qmap = parse_qs("?q=bar&filter_by=points: >100 && points: <200");
    assert_eq!(2, qmap.len());
    assert_eq!("bar", qmap["q"]);
    assert_eq!("points: >100 && points: <200", qmap["filter_by"]);
    let qmap = parse_qs("?q=bar&filter_by=points%3A%20%3E100%20%26%26%20points%3A%20%3C200");
    assert_eq!(2, qmap.len());
    assert_eq!("bar", qmap["q"]);
    assert_eq!("points: >100 && points: <200", qmap["filter_by"]);
    let qmap = parse_qs("?q=bar&filter_by=points%3A%20%3E100%20%26%26%20points%3A%20%3C200&");
    assert_eq!(2, qmap.len());
    assert_eq!("points: >100 && points: <200", qmap["filter_by"]);
    let qmap = parse_qs("q=bar&filter_by=baz&&");
    assert_eq!(2, qmap.len());
    assert_eq!("bar", qmap["q"]);
    assert_eq!("baz&", qmap["filter_by"]);
    let qmap = parse_qs("q=bar&filter_by=");
    assert_eq!(2, qmap.len());
    assert_eq!("", qmap["filter_by"]);
    let qmap = parse_qs("q=bread && breakfast&filter_by=");
    assert_eq!(2, qmap.len());
    assert_eq!("bread && breakfast", qmap["q"]);
    let qmap = parse_qs("q=bread & breakfast&filter_by=");
    assert_eq!(3, qmap.len());
    assert_eq!("bread ", qmap["q"]);
    assert_eq!("", qmap[" breakfast"]);
    assert_eq!("", qmap["filter_by"]);
    let qmap = parse_qs("q=bar&filter_by=&");
    assert_eq!(2, qmap.len());
    assert_eq!("", qmap["filter_by"]);
    let qmap = parse_qs("foo=bar&bazinga=true&foo=buzz");
    assert_eq!(2, qmap.len());
    assert_eq!("buzz", qmap["foo"]);
    assert_eq!("true", qmap["bazinga"]);
    let qmap = parse_qs("filter_by=points:>100&bazinga=true&filter_by=points:<=200");
    assert_eq!(2, qmap.len());
    assert_eq!("points:>100&&points:<=200", qmap["filter_by"]);
    let qmap = parse_qs("filter_by=points:>100 && brand:= nike&bazinga=true&filter_by=points:<=200");
    assert_eq!(2, qmap.len());
    assert_eq!("points:>100 && brand:= nike&&points:<=200", qmap["filter_by"]);
    assert_eq!(1, parse_qs("foo").len());
    assert_eq!(1, parse_qs("?foo=").len());
    assert_eq!(1, parse_qs("?foo").len());
    assert_eq!(0, parse_qs("?").len());
    assert_eq!(0, parse_qs("").len());
    assert_eq!(0, parse_qs("&").len());
    assert_eq!(0, parse_qs("&&").len());
}

#[test]
fn ShouldParseStringifiedList() {
    let split_to_values = ts_query::filter::split_to_values;
    let strs = split_to_values("John Galt, Random Jack");
    assert_eq!(vec!["John Galt", "Random Jack"], strs);
    let strs = split_to_values("`John Galt`, `Random, Jack`");
    assert_eq!(vec!["John Galt", "Random, Jack"], strs);
    let strs = split_to_values("`John Galt, `Random, Jack`");
    assert_eq!(vec!["John Galt, Random", "Jack"], strs);
    let strs = split_to_values("`Traveller's \\`delight\\`!`, Not wrapped, Last word");
    assert_eq!(vec!["Traveller's \\`delight\\`!", "Not wrapped", "Last word"], strs);
    let strs = split_to_values("`John Galt`");
    assert_eq!(vec!["John Galt"], strs);
}

#[test]
fn ShouldTrimCurlySpaces() {
    let t = ts_engine::curation::trim_curly_spaces;
    assert_eq!("foo {bar}", t("foo { bar }"));
    assert_eq!("foo  {bar}", t("foo  { bar }"));
    assert_eq!("", t(""));
    assert_eq!("{}", t("{ }"));
    assert_eq!("foo {bar} {baz}", t("foo { bar } {  baz}"));
}

#[test]
fn ContainsWord() {
    let c = ts_engine::curation::contains_word;
    assert!(c("foo bar", "foo"));
    assert!(c("foo bar", "bar"));
    assert!(c("foo bar baz", "bar"));
    assert!(c("foo bar baz", "foo bar"));
    assert!(c("foo bar baz", "bar baz"));
    assert!(!c("foobar", "bar"));
    assert!(!c("foobar", "foo"));
    assert!(!c("foobar baz", "bar"));
    assert!(!c("foobar baz", "bar baz"));
    assert!(!c("baz foobar", "foo"));
}

#[test]
fn ShouldSplitRangeFacet() {
    let split_facet = ts_query::params::split_facet;
    let range_facets = split_facet("score(fail:[0, 40], pass:[40, 100]), grade(A:[80,100], B:[60, 80], C:[40, 60])");
    assert_eq!("score(fail:[0, 40], pass:[40, 100])", range_facets[0]);
    assert_eq!("grade(A:[80,100], B:[60, 80], C:[40, 60])", range_facets[1]);
    let facets = split_facet("score, grade");
    assert_eq!("score", facets[0]);
    assert_eq!("grade", facets[1]);
    let mixed_facets = split_facet("score, grade(A:[80,100], B:[60, 80], C:[40, 60]), rank");
    assert_eq!("score", mixed_facets[0]);
    assert_eq!("grade(A:[80,100], B:[60, 80], C:[40, 60])", mixed_facets[1]);
    assert_eq!("rank", mixed_facets[2]);
    let reference_facets = split_facet(" $Collection(score(fail:[0, 40], pass:[40, 100]), city) , grade,");
    assert_eq!("$Collection(score(fail:[0, 40], pass:[40, 100]), city)", reference_facets[0]);
    assert_eq!("grade", reference_facets[1]);
    let reference_facets = split_facet("score(fail:[0, 40], pass:[40, 100]), $Collection(city)");
    assert_eq!("score(fail:[0, 40], pass:[40, 100])", reference_facets[0]);
    assert_eq!("$Collection(city)", reference_facets[1]);
    let reference_facets = split_facet("rating, $Customers(product_price)");
    assert_eq!("rating", reference_facets[0]);
    assert_eq!("$Customers(product_price)", reference_facets[1]);
    let reference_facets = split_facet("rating, $Customers(product_price), score(fail:[0, 40], pass:[40, 100])");
    assert_eq!("rating", reference_facets[0]);
    assert_eq!("$Customers(product_price)", reference_facets[1]);
    assert_eq!("score(fail:[0, 40], pass:[40, 100])", reference_facets[2]);
    let reference_facets = split_facet(
        "rating, $Customers(product_price), score(fail:[0, 40], pass:[40, 100]), $Customers(score(fail:[0, 40], pass:[40, 100]), city)",
    );
    assert_eq!("rating", reference_facets[0]);
    assert_eq!("$Customers(product_price)", reference_facets[1]);
    assert_eq!("score(fail:[0, 40], pass:[40, 100])", reference_facets[2]);
    assert_eq!("$Customers(score(fail:[0, 40], pass:[40, 100]), city)", reference_facets[3]);
    // empty string should produce empty list
    assert!(split_facet("").is_empty());
}

#[test]
fn TokenizeFilterQuery() {
    tokenize_test_helper("name: Steve Smith", &["name: Steve Smith"]);
    tokenize_test_helper("name: `Toccata & Fugue`", &["name: `Toccata & Fugue`"]);
    tokenize_test_helper("name: [Steve Smith, `Jack & Jill`]", &["name: [Steve Smith, `Jack & Jill`]"]);
    tokenize_test_helper("age:[10..100]", &["age:[10..100]"]);
    tokenize_test_helper(
        "age:>20 && category:= [`Running Shoes, Men`, Sneaker]",
        &["age:>20", "&&", "category:= [`Running Shoes, Men`, Sneaker]"],
    );
    tokenize_test_helper("location:(48.906, 2.343, 5 mi)", &["location:(48.906, 2.343, 5 mi)"]);
    tokenize_test_helper(
        "((age: <5 || age: >10) && category:= [shoes]) || is_curated: true",
        &["(", "(", "age: <5", "||", "age: >10", ")", "&&", "category:= [shoes]", ")", "||", "is_curated: true"],
    );
    tokenize_test_helper(
        "((age:<5||age:>10)&&location:(48.906,2.343,5mi))||tags:AT&T",
        &["(", "(", "age:<5", "||", "age:>10", ")", "&&", "location:(48.906,2.343,5mi)", ")", "||", "tags:AT&T"],
    );
    tokenize_test_helper(
        "((age: <5 || age: >10) && category:= [shoes]) && $Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))",
        &[
            "(",
            "(",
            "age: <5",
            "||",
            "age: >10",
            ")",
            "&&",
            "category:= [shoes]",
            ")",
            "&&",
            "$Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))",
        ],
    );
    tokenize_test_helper(
        "$Customers(customer_id:=customer_a) || !$Customers_2(customer_id:=customer_a)",
        &["$Customers(customer_id:=customer_a)", "||", "!$Customers_2(customer_id:=customer_a)"],
    );
    tokenize_test_helper("name: `ingredients.{name: spinach}`", &["name: `ingredients.{name: spinach}`"]);
    tokenize_test_helper(
        "ingredients.{name: != spinach && concentration: >50}",
        &[".{ingredients.{name: != spinach && concentration: >50}"],
    );
    tokenize_test_helper(
        "name: p* && ingredients.{name : cheese && concentration : [25..45]}",
        &["name: p*", "&&", ".{ingredients.{name : cheese && concentration : [25..45]}"],
    );
    tokenize_test_helper(
        "ingredients.{name : cheese && concentration : >50} || ingredients.{name : cheese && concentration : [25..45]}",
        &[
            ".{ingredients.{name : cheese && concentration : >50}",
            "||",
            ".{ingredients.{name : cheese && concentration : [25..45]}",
        ],
    );
    tokenize_test_helper(
        "ingredients.{(name : olives && concentration :<50) || (name : cheese && concentration :>50)}",
        &[".{ingredients.{(name : olives && concentration :<50) || (name : cheese && concentration :>50)}"],
    );
}

#[test]
fn SplitIncludeExcludeFields() {
    split_include_exclude_test_helper(" id, title , count ", &["id", "title", "count"]);
    split_include_exclude_test_helper(
        "id, $Collection(title, pref*),count",
        &["id", "$Collection(title, pref*)", "count"],
    );
    split_include_exclude_test_helper(
        "id, $Collection(title, pref*), count, ",
        &["id", "$Collection(title, pref*)", "count"],
    );
    split_include_exclude_test_helper("$Collection(title, pref*) as coll", &["$Collection(title, pref*) as coll"]);
    split_include_exclude_test_helper(
        "id, $Collection(title, pref*)  as coll , count, ",
        &["id", "$Collection(title, pref*) as coll", "count"],
    );
    split_include_exclude_test_helper(
        "$Collection(title, pref*: merge) as coll",
        &["$Collection(title, pref*: merge) as coll"],
    );
    split_include_exclude_test_helper(
        "$product_variants(id,$inventory(qty,sku,$retailer(id,title: merge) as retailer_info))  as variants",
        &["$product_variants(id,$inventory(qty,sku,$retailer(id,title: merge) as retailer_info)) as variants"],
    );
    split_include_exclude_test_helper(
        " id, title, $Collection(title), count,",
        &["id", "title", "$Collection(title)", "count"],
    );
    split_include_exclude_test_helper(
        " id, title , count, $Collection(title), $product_variants(id,$inventory(qty,sku,$retailer(id,title)))",
        &[
            "id",
            "title",
            "count",
            "$Collection(title)",
            "$product_variants(id,$inventory(qty,sku,$retailer(id,title)))",
        ],
    );
}

#[test]
fn SplitReferenceIncludeExcludeFields() {
    let split = |s: &str| -> (String, String) {
        let mut index = 0usize;
        let token = ts_query::params::split_reference_include_exclude_fields(s.as_bytes(), &mut index).expect("split");
        (token, s[index..].to_string())
    };
    let (token, rest) = split("$retailer(id,title,strategy:merge) as retailer_info, strategy:merge)  as variants, foo");
    assert_eq!("$retailer(id,title,strategy:merge) as retailer_info", token);
    assert_eq!(", strategy:merge)  as variants, foo", rest);
    let (token, rest) = split(
        "$inventory(qty,sku,$retailer(id,title, strategy : merge) as retailer_info)  as inventory)  as variants, foo",
    );
    assert_eq!("$inventory(qty,sku,$retailer(id,title, strategy : merge) as retailer_info) as inventory", token);
    assert_eq!(")  as variants, foo", rest);
    let (token, rest) = split("$Collection(title), $product_variants(id,$inventory(qty,sku,$retailer(id,title)))");
    assert_eq!("$Collection(title)", token);
    assert_eq!(", $product_variants(id,$inventory(qty,sku,$retailer(id,title)))", rest);
    let (token, rest) = split("$inventory(qty,sku,$retailer(id,title)), foo)");
    assert_eq!("$inventory(qty,sku,$retailer(id,title))", token);
    assert_eq!(", foo)", rest);
}

#[test]
fn TruncateUtf8KeepsCodePointPrefix() {
    // `StringUtils::truncate_utf8(text, limit)`: the query truncation of `max-query-len` (code points; 0 = off).
    let cases: Vec<(String, u64, String)> = vec![
        ("".into(), 1, "".into()),
        ("abcdef".into(), 0, "abcdef".into()),
        ("abc".into(), 3, "abc".into()),
        ("ab".into(), 3, "ab".into()),
        ("abcdef".into(), 3, "abc".into()),
        ("é🙂x".into(), 1, "é".into()),
        ("é🙂x".into(), 2, "é🙂".into()),
        ("é🙂".into(), 2, "é🙂".into()),
        ("é🙂".into(), 3, "é🙂".into()),
        ("中é🙂x".into(), 3, "中é🙂".into()),
        ("e\u{0301}x".into(), 1, "e".into()),
        ("e\u{0301}x".into(), 2, "e\u{0301}".into()),
        ("a\0bc".into(), 2, "a\0".into()),
        ("abc".into(), u64::MAX, "abc".into()),
        (format!("é🙂{}", "x".repeat(1_000_000)), 2, "é🙂".into()),
    ];
    for (input, limit, expected) in cases {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        assert_eq!(expected, ts_engine::limits::truncate_chars(&input, limit), "limit={limit}");
    }
}
