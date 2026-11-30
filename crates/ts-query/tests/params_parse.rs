//! v31's own tests of search parameter parsing, ported: `CollectionManagerTest.ParseSortByClause`
//! (test/collection_manager_test.cpp:1573), `StringUtilsTest.ShouldSplitRangeFacet` / `SplitIncludeExcludeFields`
//! (test/string_utils_test.cpp:324, 452), `CollectionJoinTest.GetReferenceCollectionNames` /
//! `InitializeRefIncludeExcludeFields` (test/collection_join_test.cpp:13494, 13588),
//! `JoinIncludeExcludeFieldsTest.ErrorHandling` (:4795), `AuthManagerTest` filter merging
//! (test/auth_manager_test.cpp:328), `CoreAPIUtilsTest.MultiSearchEmbeddedKeys` (test/core_api_utils_test.cpp:246)
//! and the parameter checks in the collection, faceting, grouping, synonym and drop-tokens tests.

use serde_json::{Map, Value, json};
use ts_query::params::*;

fn params(pairs: &[(&str, &str)]) -> Params {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn parse(pairs: &[(&str, &str)]) -> Result<SearchArgs, String> {
    parse_search_params(&params(pairs), 0, &InitContext::default()).map_err(|e| e.message)
}

fn parse_and_validate(pairs: &[(&str, &str)]) -> Result<SearchArgs, String> {
    let a = parse(pairs)?;
    validate_search_args(&a, DEFAULT_MAX_GROUP_LIMIT).map_err(|e| e.message)?;
    Ok(a)
}

fn sort(s: &str) -> Vec<SortBy> {
    parse_sort_by(s).unwrap_or_else(|| panic!("{s:?} should parse"))
}

fn names_orders(sorts: &[SortBy]) -> Vec<(&str, &str)> {
    sorts.iter().map(|s| (s.name.as_str(), s.order.as_str())).collect()
}

#[test]
fn sort_by_fields_geo_and_text_match() {
    assert_eq!(
        names_orders(&sort("points:desc,loc(24.56,10.45):ASC")),
        [("points", "DESC"), ("loc(24.56,10.45)", "ASC")]
    );
    assert_eq!(
        names_orders(&sort(" points:desc , loc(24.56,10.45):ASC")),
        [("points", "DESC"), ("loc(24.56,10.45)", "ASC")]
    );
    assert_eq!(
        names_orders(&sort(" loc(24.56,10.45):ASC, points: desc ")),
        [("loc(24.56,10.45)", "ASC"), ("points", "DESC")]
    );
    let s = sort(" location(48.853, 2.344, exclude_radius: 2mi):asc,popularity:desc");
    assert_eq!(names_orders(&s)[0], ("location(48.853, 2.344, exclude_radius: 2mi)", "ASC"));
    let s = sort(" location(48.853, 2.344, precision: 2mi):asc,popularity:desc");
    assert_eq!(names_orders(&s)[0], ("location(48.853, 2.344, precision: 2mi)", "ASC"));
    let s = sort(" _text_match(buckets: 10):ASC, points:desc ");
    assert_eq!(names_orders(&s)[0], ("_text_match(buckets: 10)", "ASC"));
    assert_eq!(
        names_orders(&sort("_vector_distance:asc,genericFlField1:desc,genericFlField2:asc"))[0],
        ("_vector_distance", "ASC")
    );
}

#[test]
fn sort_by_single_eval() {
    let s = sort("_eval(brand:nike && foo:bar):DESC,points:desc ");
    assert_eq!(s[0].name, "_eval");
    assert_eq!(s[0].eval_expressions, ["brand:nike && foo:bar"]);
    assert_eq!(s[0].eval_scores, [1]);
    assert_eq!(s[0].order, "DESC");
    assert_eq!(names_orders(&s)[1], ("points", "DESC"));

    let s = sort("_eval((brand:nike), mode: sum):DESC");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].eval_expressions, ["brand:nike"]);
    assert_eq!(s[0].eval_mode, EvalMode::SumMatches);
    assert_eq!(s[0].order, "DESC");

    let s = sort("_eval((brand:nike),mode:first_match):ASC");
    assert_eq!((s[0].eval_expressions[0].as_str(), s[0].eval_mode), ("brand:nike", EvalMode::FirstMatch));
    assert!(parse_sort_by("_eval((brand:nike), mode: sumx):DESC").is_none());

    for (input, expr) in [
        ("_eval(brand:nike, mode: sum):DESC", "brand:nike, mode: sum"),
        ("_eval((brand:nike) && (size:10)):DESC", "(brand:nike) && (size:10)"),
        ("_eval((brand:nike || brand:air) && size:10):DESC", "(brand:nike || brand:air) && size:10"),
        ("_eval(title:Hello, World):DESC", "title:Hello, World"),
        ("_eval(brand:[nike,adidas]):DESC", "brand:[nike,adidas]"),
        ("_eval(loc:(48.90,2.33,5.1 km)):DESC", "loc:(48.90,2.33,5.1 km)"),
        ("_eval(title:`Hello, mode: sum`):DESC", "title:`Hello, mode: sum`"),
    ] {
        let s = sort(input);
        assert_eq!(s[0].eval_expressions, [expr], "{input}");
        assert_eq!(s[0].eval_mode, EvalMode::FirstMatch, "{input}");
    }
}

#[test]
fn sort_by_multi_eval() {
    let s = sort("_eval([(brand:nike || brand:air):3, (brand:adidas):2]):DESC");
    assert_eq!(s[0].name, "_eval");
    assert_eq!(s[0].eval_expressions, ["brand:nike || brand:air", "brand:adidas"]);
    assert_eq!(s[0].eval_scores, [3, 2]);
    assert_eq!((s[0].order.as_str(), s[0].eval_mode), ("DESC", EvalMode::FirstMatch));

    let s = sort("_eval([(brand:nike):3, (brand:adidas):2], mode: sum):DESC, points:desc");
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].eval_mode, EvalMode::SumMatches);
    assert_eq!(s[0].eval_expressions, ["brand:nike", "brand:adidas"]);
    assert_eq!(s[0].eval_scores, [3, 2]);
    assert_eq!(names_orders(&s), [("_eval", "DESC"), ("points", "DESC")]);

    let s = sort("_eval([(brand:nike):3],mode:sum):DESC");
    assert_eq!((s.len(), s[0].eval_mode, s[0].order.as_str()), (1, EvalMode::SumMatches, "DESC"));
    let s = sort("_eval([(brand:nike):3], mode: first_match):ASC");
    assert_eq!((s.len(), s[0].eval_mode, s[0].order.as_str()), (1, EvalMode::FirstMatch, "ASC"));

    for bad in [
        "_eval([(brand:nike):3], combine: sum):DESC",
        "_eval([(brand:nike):3], mode: product):DESC",
        "_eval([(brand:nike):3], mode):DESC",
        "_eval([(brand:nike):3], ):DESC",
        "_eval([(brand:nike):3]:DESC",
    ] {
        assert!(parse_sort_by(bad).is_none(), "{bad}");
    }

    let s = sort("_eval([(category:Fresh):3,(category:Notebook):2,(category:Phone):1]):desc");
    assert_eq!(s[0].eval_scores, [3, 2, 1]);
}

#[test]
fn sort_by_references() {
    let s = sort("points:desc, loc(24.56,10.45):ASC, $Customers(product_price:DESC)");
    assert_eq!(
        names_orders(&s),
        [("points", "DESC"), ("loc(24.56,10.45)", "ASC"), ("$Customers(product_price:DESC)", "")]
    );

    let s = sort("_eval(brand:nike && foo:bar):DESC, $Customers(product_price:DESC)");
    assert_eq!(s.len(), 2);
    assert_eq!((s[0].eval_expressions[0].as_str(), s[0].eval_scores[0]), ("brand:nike && foo:bar", 1));
    assert_eq!(s[1].name, "$Customers(product_price:DESC)");

    let s = sort("$foo(bar:ASC), $Customers(product_price:DESC)");
    assert_eq!(names_orders(&s), [("$foo(bar:ASC)", ""), ("$Customers(product_price:DESC)", "")]);

    let s = sort("$foo( _eval(brand:nike && foo:bar):DESC,points:desc) ");
    assert_eq!(s[0].name, "$foo( _eval(brand:nike && foo:bar):DESC,points:desc)");

    let s = sort("$Customers(product_price:DESC, $foo(bar:asc))");
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].name, "$Customers(product_price:DESC, )");
    assert_eq!(s[1].name, "$foo(bar:asc)");
    assert!(s[1].is_nested_join_sort_by());
    assert_eq!(s[1].nested_join_collection_names, ["Customers", "foo"]);

    let s = sort("$foo($bar($baz(field:asc)))");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].name, "$baz(field:asc)");
    assert_eq!(s[0].nested_join_collection_names, ["foo", "bar", "baz"]);

    let s = sort("$Customers(product_price:DESC, $foo($bar( _eval(brand:nike && foo:bar):DESC), baz:asc))");
    assert_eq!(s.len(), 3);
    assert_eq!(s[0].name, "$Customers(product_price:DESC, )");
    assert_eq!(s[1].name, "$bar( _eval(brand:nike && foo:bar):DESC)");
    assert_eq!(s[1].nested_join_collection_names, ["Customers", "foo", "bar"]);
    assert_eq!(s[2].name, "$foo(baz:asc)");
    assert_eq!(s[2].nested_join_collection_names, ["Customers", "foo"]);
}

#[test]
fn sort_by_malformed() {
    assert!(sort("").is_empty());
    for bad in
        ["foobar:", "foobar:,bar:desc", ",", ",,", "created_at", "$authors", "$authors(rank:desc", "_evaluated:desc"]
    {
        assert!(parse_sort_by(bad).is_none(), "{bad}");
    }
    // A reference inside `_eval`, and a score past i64 (`std::stoll` throws in v31).
    assert!(parse_sort_by("_eval($authors(name:x)):desc").is_none());
    assert!(parse_sort_by("_eval([(type:book):99999999999999999999]):desc").is_none());
    // A comma after a digit does not split, and a trailing comma stays in the order.
    assert_eq!(names_orders(&sort("a:1,b:desc")), [("a:1,b", "DESC")]);
    assert_eq!(names_orders(&sort("points:desc,")), [("points", "DESC,")]);
}

#[test]
fn split_range_and_reference_facets() {
    assert_eq!(
        split_facet("score(fail:[0, 40], pass:[40, 100]), grade(A:[80,100], B:[60, 80], C:[40, 60])"),
        ["score(fail:[0, 40], pass:[40, 100])", "grade(A:[80,100], B:[60, 80], C:[40, 60])"]
    );
    assert_eq!(split_facet("score, grade"), ["score", "grade"]);
    assert_eq!(
        split_facet("score, grade(A:[80,100], B:[60, 80], C:[40, 60]), rank"),
        ["score", "grade(A:[80,100], B:[60, 80], C:[40, 60])", "rank"]
    );
    assert_eq!(
        split_facet(" $Collection(score(fail:[0, 40], pass:[40, 100]), city) , grade,"),
        ["$Collection(score(fail:[0, 40], pass:[40, 100]), city)", "grade"]
    );
    assert_eq!(
        split_facet("score(fail:[0, 40], pass:[40, 100]), $Collection(city)"),
        ["score(fail:[0, 40], pass:[40, 100])", "$Collection(city)"]
    );
    assert_eq!(split_facet("rating, $Customers(product_price)"), ["rating", "$Customers(product_price)"]);
    assert_eq!(
        split_facet("rating, $Customers(product_price), score(fail:[0, 40], pass:[40, 100])"),
        ["rating", "$Customers(product_price)", "score(fail:[0, 40], pass:[40, 100])"]
    );
    assert_eq!(
        split_facet(
            "rating, $Customers(product_price), score(fail:[0, 40], pass:[40, 100]), $Customers(score(fail:[0, 40], pass:[40, 100]), city)"
        ),
        [
            "rating",
            "$Customers(product_price)",
            "score(fail:[0, 40], pass:[40, 100])",
            "$Customers(score(fail:[0, 40], pass:[40, 100]), city)"
        ]
    );
    assert!(split_facet("").is_empty());
}

#[test]
fn split_facet_quirks() {
    // `$Coll` without `(` drops the rest; an unbalanced one stops but keeps what came before.
    assert!(split_facet("$authors").is_empty());
    assert_eq!(split_facet("type,$authors("), ["type"]);
    // Leading spaces shift where the scan after a first reference resumes (v31 answers "Invalid facet format.").
    assert_eq!(split_facet("      $authors(name,rank),type"), ["$authors(name,rank)", "rank)", "type"]);
    assert_eq!(split_facet("$authors(name,rank),type"), ["$authors(name,rank)", "type"]);
}

#[test]
fn split_include_exclude() {
    let split = |s: &str| split_include_exclude_fields(s).unwrap();
    assert_eq!(split(" id, title , count "), ["id", "title", "count"]);
    assert_eq!(split("id, $Collection(title, pref*),count"), ["id", "$Collection(title, pref*)", "count"]);
    assert_eq!(split("id, $Collection(title, pref*), count, "), ["id", "$Collection(title, pref*)", "count"]);
    assert_eq!(split("$Collection(title, pref*) as coll"), ["$Collection(title, pref*) as coll"]);
    assert_eq!(
        split("id, $Collection(title, pref*)  as coll , count, "),
        ["id", "$Collection(title, pref*) as coll", "count"]
    );
    assert_eq!(split("$Collection(title, pref*: merge) as coll"), ["$Collection(title, pref*: merge) as coll"]);
    assert_eq!(
        split("$product_variants(id,$inventory(qty,sku,$retailer(id,title: merge) as retailer_info))  as variants"),
        ["$product_variants(id,$inventory(qty,sku,$retailer(id,title: merge) as retailer_info)) as variants"]
    );
    assert_eq!(split(" id, title, $Collection(title), count,"), ["id", "title", "$Collection(title)", "count"]);
    assert_eq!(
        split(" id, title , count, $Collection(title), $product_variants(id,$inventory(qty,sku,$retailer(id,title)))"),
        ["id", "title", "count", "$Collection(title)", "$product_variants(id,$inventory(qty,sku,$retailer(id,title)))"]
    );
    // Text after a last reference with no ` as ` is dropped.
    assert_eq!(split("$authors(name) junk"), ["$authors(name)"]);
    assert_eq!(split("$authors(name) junk, title"), ["$authors(name)", "title"]);
}

#[test]
fn include_exclude_errors() {
    let err = |inc: &str| parse(&[("q", "*"), ("include_fields", inc)]).unwrap_err();
    assert_eq!(
        err("$foo.bar"),
        "Invalid reference `$foo.bar` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`."
    );
    assert_eq!(
        err("$foo(bar"),
        "Invalid reference `$foo(bar` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`."
    );
    // The whole parameter is quoted, not just the reference.
    assert_eq!(
        parse(&[("q", "*"), ("exclude_fields", "title, $a(")]).unwrap_err(),
        "Invalid reference `title, $a(` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`."
    );
    // `exclude_fields` sorts first, so its error wins.
    assert!(
        parse(&[("q", "*"), ("exclude_fields", "$a.b"), ("include_fields", "$c.d")]).unwrap_err().contains("`$a.b`")
    );
}

fn init_refs(filter: &str, include: &[&str], exclude: &[&str]) -> Result<Vec<RefIncludeExcludeFields>, String> {
    let mut inc: Vec<String> = include.iter().map(std::string::ToString::to_string).collect();
    let mut exc: Vec<String> = exclude.iter().map(std::string::ToString::to_string).collect();
    initialize_ref_include_exclude_fields_vec(filter, &mut inc, &mut exc).map_err(|e| e.message)
}

fn collection_names(refs: &[RefIncludeExcludeFields]) -> Vec<&str> {
    refs.iter().map(|r| r.collection_name.as_str()).collect()
}

#[test]
fn reference_collection_names_from_filter() {
    for none in ["", "foo", "foo:bar", "$foo(bar:baz) & age: <5"] {
        assert!(init_refs(none, &[], &[]).unwrap().is_empty(), "{none}");
    }
    assert_eq!(collection_names(&init_refs("$foo(bar:baz)", &[], &[]).unwrap()), ["foo"]);
    let refs = init_refs(
        "((age: <5 || age: >10) && category:= [shoes]) && $Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))",
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(collection_names(&refs), ["Customers"]);
    assert!(refs[0].nested_join_includes.is_empty());

    let refs =
        init_refs("$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))", &[], &[]).unwrap();
    assert_eq!(collection_names(&refs), ["product_variants"]);
    assert_eq!(collection_names(&refs[0].nested_join_includes), ["inventory"]);
    assert_eq!(collection_names(&refs[0].nested_join_includes[0].nested_join_includes), ["retailers"]);

    let refs =
        init_refs("$product_variants( $inventory(id:*) && $retailers(location:(33.865,-118.375,100 km)))", &[], &[])
            .unwrap();
    assert_eq!(collection_names(&refs), ["product_variants"]);
    assert_eq!(collection_names(&refs[0].nested_join_includes), ["inventory", "retailers"]);

    let refs = init_refs("!$retailers(location:(33.865,-118.375,100 km))", &[], &[]).unwrap();
    assert_eq!(collection_names(&refs), ["retailers"]);
    assert_eq!((refs[0].include_fields.as_str(), refs[0].strategy), ("", IncludeStrategy::Nest));
}

#[test]
fn initialize_ref_include_exclude_fields() {
    assert!(init_refs("", &[], &[]).unwrap().is_empty());

    let refs = init_refs("$foo(bar:baz)", &[], &["$foo(bar)"]).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!((refs[0].collection_name.as_str(), refs[0].exclude_fields.as_str()), ("foo", "bar"));
    assert!(refs[0].include_fields.is_empty() && refs[0].alias.is_empty());
    assert_eq!(refs[0].strategy, IncludeStrategy::Nest);

    assert_eq!(
        init_refs("", &["$Customers(product_price, strategy: foo) as customers"], &[]).unwrap_err(),
        "Error parsing `$Customers(product_price, strategy: foo) as customers`: Unknown include strategy `foo`. \
         Valid options are `merge`, `nest`, `nest_array`."
    );
    assert_eq!(
        init_refs("", &["$Customers(product_price, foo: bar) as customers"], &[]).unwrap_err(),
        "Unknown reference `include_fields` parameter: `foo`."
    );

    let f = "$Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))";
    let refs = init_refs(f, &["$Customers(product_price, strategy: merge) as customers"], &[]).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(
        (refs[0].collection_name.as_str(), refs[0].include_fields.as_str(), refs[0].alias.as_str(), refs[0].strategy),
        ("Customers", "product_price", "customers.", IncludeStrategy::Merge)
    );
    let refs = init_refs(f, &["$Customers(product_price, strategy: nest_array) as customers"], &[]).unwrap();
    assert_eq!((refs[0].alias.as_str(), refs[0].strategy), ("customers", IncludeStrategy::NestArray));

    let f = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))";
    let refs = init_refs(f, &["$product_variants(id,$inventory(qty,sku,$retailers(id,title)))"], &[]).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!((refs[0].collection_name.as_str(), refs[0].include_fields.as_str()), ("product_variants", "id,"));
    let inv = &refs[0].nested_join_includes[0];
    assert_eq!((inv.collection_name.as_str(), inv.include_fields.as_str()), ("inventory", "qty,sku,"));
    let ret = &inv.nested_join_includes[0];
    assert_eq!((ret.collection_name.as_str(), ret.include_fields.as_str()), ("retailers", "id,title"));

    let refs = init_refs(
        f,
        &["$product_variants(title, $inventory(qty, strategy:merge) as inventory, strategy: nest) as variants"],
        &[],
    )
    .unwrap();
    assert_eq!(
        (refs[0].include_fields.as_str(), refs[0].alias.as_str(), refs[0].strategy),
        ("title", "variants", IncludeStrategy::Nest)
    );
    let inv = &refs[0].nested_join_includes[0];
    assert_eq!(
        (inv.collection_name.as_str(), inv.include_fields.as_str(), inv.alias.as_str(), inv.strategy),
        ("inventory", "qty", "inventory.", IncludeStrategy::Merge)
    );
    let ret = &inv.nested_join_includes[0];
    assert_eq!((ret.collection_name.as_str(), ret.include_fields.as_str(), ret.alias.as_str()), ("retailers", "", ""));

    let f = "$product_variants( $inventory(id:*) && $retailers(location:(33.865,-118.375,100 km)))";
    let refs = init_refs(
        f,
        &["$product_variants(title, $inventory(qty, strategy:merge) as inventory, $retailers(title), strategy: merge) as variants"],
        &[],
    )
    .unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(
        (refs[0].include_fields.as_str(), refs[0].alias.as_str(), refs[0].strategy),
        ("title", "variants.", IncludeStrategy::Merge)
    );
    let nested = &refs[0].nested_join_includes;
    assert_eq!(
        (nested[0].collection_name.as_str(), nested[0].include_fields.as_str(), nested[0].alias.as_str()),
        ("inventory", "qty", "inventory.")
    );
    assert_eq!(
        (nested[1].collection_name.as_str(), nested[1].include_fields.as_str(), nested[1].strategy),
        ("retailers", "title", IncludeStrategy::Nest)
    );

    let refs = init_refs(
        f,
        &["$product_variants(title, $inventory(qty, strategy:merge) as inventory, description, $retailers(title), foo, strategy: merge) as variants"],
        &[],
    )
    .unwrap();
    assert_eq!((refs[0].include_fields.as_str(), refs[0].alias.as_str()), ("title, description, foo", "variants."));
    assert_eq!(collection_names(&refs[0].nested_join_includes), ["inventory", "retailers"]);

    let refs = init_refs(
        "$Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))",
        &[],
        &["$Customers(product_price)"],
    )
    .unwrap();
    assert_eq!(
        (refs[0].collection_name.as_str(), refs[0].include_fields.as_str(), refs[0].exclude_fields.as_str()),
        ("Customers", "", "product_price")
    );

    let refs =
        init_refs(f, &[], &["$product_variants(title, $inventory(qty), description, $retailers(title), foo)"]).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!((refs[0].include_fields.as_str(), refs[0].exclude_fields.as_str()), ("", "title, description, foo"));
    let nested = &refs[0].nested_join_includes;
    assert_eq!((nested[0].collection_name.as_str(), nested[0].exclude_fields.as_str()), ("inventory", "qty"));
    assert_eq!((nested[1].collection_name.as_str(), nested[1].exclude_fields.as_str()), ("retailers", "title"));

    let f = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))";
    let refs = init_refs(
        f,
        &["$product_variants(title, $inventory(qty, strategy:merge) as inventory, strategy: nest) as variants"],
        &["$product_variants(title, $inventory(qty, $retailers(title)))"],
    )
    .unwrap();
    assert_eq!(
        (refs[0].include_fields.as_str(), refs[0].exclude_fields.as_str(), refs[0].alias.as_str()),
        ("title", "title,", "variants")
    );
    let inv = &refs[0].nested_join_includes[0];
    assert_eq!(
        (inv.include_fields.as_str(), inv.exclude_fields.as_str(), inv.alias.as_str(), inv.strategy),
        ("qty", "qty,", "inventory.", IncludeStrategy::Merge)
    );
    let ret = &inv.nested_join_includes[0];
    assert_eq!(
        (ret.collection_name.as_str(), ret.include_fields.as_str(), ret.exclude_fields.as_str()),
        ("retailers", "", "title")
    );

    let f = "!$retailers(location:(33.865,-118.375,100 km))";
    let refs = init_refs(f, &["$retailers(*, strategy:merge) as re"], &["$retailers(title)"]).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(
        (refs[0].include_fields.as_str(), refs[0].exclude_fields.as_str(), refs[0].alias.as_str(), refs[0].strategy),
        ("", "title", "re.", IncludeStrategy::Merge)
    );

    let f = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))";
    let refs = init_refs(
        f,
        &["$product_variants(title, $inventory(qty, strategy:merge, sort_by:_eval(qty:>0):asc, limit:2) as inventory, strategy: nest, sort_by:title:desc, limit:1) as variants"],
        &[],
    )
    .unwrap();
    assert_eq!(
        (refs[0].include_fields.as_str(), refs[0].alias.as_str(), refs[0].sort_by_str.as_str(), refs[0].limit),
        ("title", "variants", "title:desc", 1)
    );
    let inv = &refs[0].nested_join_includes[0];
    assert_eq!(
        (inv.include_fields.as_str(), inv.alias.as_str(), inv.sort_by_str.as_str(), inv.limit),
        ("qty", "inventory.", "_eval(qty:>0):asc", 2)
    );

    assert_eq!(
        init_refs(
            f,
            &["$product_variants(title, $inventory(qty, strategy:merge, sort_by:qty:desc, limit:2) as inventory, strategy: nest, sort_by:title, limit:1) as variants"],
            &[],
        )
        .unwrap_err(),
        "Error parsing `$product_variants(title, $inventory(qty, strategy:merge, sort_by:qty:desc, limit:2) as inventory, \
         strategy: nest, sort_by:title, limit:1) as variants`: sort_by:title"
    );
}

#[test]
fn include_lists_keep_only_this_collections_fields() {
    let a = parse(&[
        ("q", "*"),
        ("include_fields", "title, $authors(name) as a, *"),
        ("exclude_fields", "text,$authors(rank)"),
    ])
    .unwrap();
    assert_eq!(a.include_fields.iter().collect::<Vec<_>>(), ["title"]);
    assert_eq!(a.exclude_fields.iter().collect::<Vec<_>>(), ["text"]);
    assert_eq!(a.ref_include_exclude_fields_vec.len(), 1);
    assert_eq!(a.ref_include_exclude_fields_vec[0].exclude_fields, "rank");
    // Only `*` or references: all fields of this collection.
    assert!(parse(&[("q", "*"), ("include_fields", "*")]).unwrap().include_fields.is_empty());
    assert!(parse(&[("q", "*"), ("include_fields", "$authors(name)")]).unwrap().include_fields.is_empty());
}

#[test]
fn defaults_match_v31() {
    let a = parse(&[("q", "*")]).unwrap();
    assert_eq!((a.num_typos.as_slice(), a.per_page, a.page, a.offset), (&[2u32][..], 10, 0, 0));
    assert_eq!((a.prefixes.as_slice(), a.infixes.as_slice()), (&[true][..], &[Enable::Off][..]));
    assert_eq!((a.drop_tokens_threshold, a.typo_tokens_threshold), (1, 1));
    assert_eq!((a.min_len_1typo, a.min_len_2typo, a.max_facet_values, a.snippet_threshold), (4, 7, 10, 30));
    assert_eq!((a.highlight_affix_num_tokens, a.limit_hits, a.search_cutoff_ms), (4, 1_000_000, 30_000));
    assert_eq!((a.highlight_start_tag.as_str(), a.highlight_end_tag.as_str()), ("<mark>", "</mark>"));
    assert_eq!((a.group_limit, a.group_max_candidates, a.diversity_limit), (0, 250, 250));
    assert_eq!((a.max_extra_prefix, a.max_extra_suffix), (32767, 32767));
    assert_eq!(
        (a.split_join_tokens, a.match_type, a.token_order),
        (Enable::Fallback, TextMatchType::MaxScore, TokenOrdering::NotSet)
    );
    assert_eq!((a.facet_strategy.as_str(), a.drop_tokens_mode_str.as_str()), ("automatic", "right_to_left"));
    assert_eq!((a.facet_sample_percent, a.facet_min_occurrence_ratio, a.diversity_lamda), (100, 0.5, 0.5));
    assert_eq!((a.remote_embedding_timeout_ms, a.remote_embedding_num_tries, a.max_filter_by_candidates), (5000, 2, 4));
    assert!(a.prioritize_exact_match && a.enable_curations && a.enable_synonyms && a.enable_highlight_v1);
    assert!(a.prioritize_num_matching_fields && a.group_missing_values && a.enable_analytics && a.validate_field_names);
    assert!(!a.exhaustive_search && !a.enable_lazy_filter && !a.rerank_hybrid_matches && !a.conversation);

    // `max_candidates` from the collection size, unless given or exhaustive.
    let candidates = |n: u32, extra: &[(&str, &str)]| {
        let mut p = params(&[("q", "*")]);
        p.extend(params(extra));
        parse_search_params(&p, n, &InitContext::default()).unwrap().max_candidates
    };
    assert_eq!(candidates(499_999, &[]), NUM_CANDIDATES_DEFAULT_MAX);
    assert_eq!(candidates(500_000, &[]), NUM_CANDIDATES_DEFAULT_MIN);
    assert_eq!(candidates(500_000, &[("exhaustive_search", "true")]), COMBINATION_MAX_LIMIT);
    assert_eq!(candidates(500_000, &[("max_candidates", "7")]), 7);
}

#[test]
fn values_and_their_quirks() {
    // Only `voice_query` can stand in for `q` (a GET search always has `q`, see the fixture test).
    assert_eq!(parse(&[]).unwrap_err(), "Parameter `q` is required.");
    assert_eq!(parse(&[("voice_query", "x")]).unwrap().raw_query, "");
    // `per_page` wins over `limit`; a facet query zeroes it unless `per_page` itself is there.
    assert_eq!(parse(&[("q", "*"), ("limit", "5"), ("per_page", "7")]).unwrap().per_page, 7);
    assert_eq!(parse(&[("q", "*"), ("facet_query", "a:b"), ("limit", "5")]).unwrap().per_page, 0);
    assert_eq!(parse(&[("q", "*"), ("facet_query", "a:b"), ("per_page", "5")]).unwrap().per_page, 5);
    // strtoul: sign and leading whitespace pass, a negative wraps, NUL ends the string.
    for (v, n) in [("+5", 5), ("-0", 0), (" 5", 5), ("\t3", 3), ("5\0abc", 5), ("-18446744069414584321", 4294967295)] {
        assert_eq!(parse(&[("q", "*"), ("per_page", v)]).unwrap().per_page, n, "{v:?}");
    }
    for v in ["", "-1", "1.5", "4294967296", "5 ", "0x10", "\0"] {
        assert_eq!(
            parse(&[("q", "*"), ("per_page", v)]).unwrap_err(),
            "Parameter `per_page` must be an unsigned integer."
        );
    }
    assert_eq!(
        parse(&[("q", "*"), ("page", "x"), ("per_page", "y")]).unwrap_err(),
        "Parameter `page` must be an unsigned integer."
    );
    // Lists stop at the first bad value, silently.
    assert_eq!(parse(&[("q", "*"), ("num_typos", "1,x,2")]).unwrap().num_typos, [1]);
    assert!(parse(&[("q", "*"), ("query_by_weights", "x")]).unwrap().query_by_weights.is_empty());
    // Booleans: only "true".
    assert!(!parse(&[("q", "*"), ("prioritize_exact_match", "TRUE")]).unwrap().prioritize_exact_match);
    assert_eq!(parse(&[("q", "*"), ("prefix", "TRUE")]).unwrap().prefixes, [false]);
    assert_eq!(parse(&[("q", "*"), ("prefix", "true,false,x")]).unwrap().prefixes, [true, false, false]);
    assert!(parse(&[("q", "*"), ("prefix", "")]).unwrap().prefixes.is_empty());
    // Enums: exact names; unknown ones keep the default (or drop out of `infix`).
    assert_eq!(parse(&[("q", "*"), ("split_join_tokens", "false")]).unwrap().split_join_tokens, Enable::Off);
    assert_eq!(parse(&[("q", "*"), ("split_join_tokens", "always")]).unwrap().split_join_tokens, Enable::Always);
    assert_eq!(parse(&[("q", "*"), ("split_join_tokens", "Always")]).unwrap().split_join_tokens, Enable::Fallback);
    assert_eq!(parse(&[("q", "*"), ("text_match_type", "max_weight")]).unwrap().match_type, TextMatchType::MaxWeight);
    assert_eq!(parse(&[("q", "*"), ("infix", "always,foo,off")]).unwrap().infixes, [Enable::Always, Enable::Off]);
    assert_eq!(parse(&[("q", "*"), ("rank_tokens_by", "frequency")]).unwrap().token_order, TokenOrdering::Frequency);
    assert_eq!(
        parse(&[("q", "*"), ("rank_tokens_by", "default_sorting_field")]).unwrap().token_order,
        TokenOrdering::MaxScore
    );
    // Floats: strtof, so hex and inf parse; `diversity_lambda` out of range is reset, NaN kept.
    assert_eq!(parse(&[("q", "*"), ("diversity_lambda", "0x1p-2")]).unwrap().diversity_lamda, 0.25);
    assert_eq!(parse(&[("q", "*"), ("diversity_lambda", "inf")]).unwrap().diversity_lamda, 0.5);
    assert!(parse(&[("q", "*"), ("diversity_lambda", "nan")]).unwrap().diversity_lamda.is_nan());
    assert_eq!(
        parse(&[("q", "*"), ("diversity_lambda", "1e-50")]).unwrap_err(),
        "Parameter `diversity_lambda` must be a float."
    );
    for v in ["1.1", "-0.1", "inf"] {
        assert_eq!(
            parse(&[("q", "*"), ("facet_min_occurrence_ratio", v)]).unwrap_err(),
            "Parameter `facet_min_occurrence_ratio` must be between 0.0 and 1.0."
        );
    }
    assert!(parse(&[("q", "*"), ("facet_min_occurrence_ratio", "nan")]).is_ok());
    // Error order after the loop: includes, then sort_by, then the ratio.
    let ratio = ("facet_min_occurrence_ratio", "2");
    assert!(
        parse(&[("q", "*"), ("include_fields", "$x.y"), ("sort_by", ","), ratio])
            .unwrap_err()
            .starts_with("Invalid reference")
    );
    assert_eq!(parse(&[("q", "*"), ("sort_by", ","), ratio]).unwrap_err(), "Parameter `sort_by` is malformed.");
    assert_eq!(
        parse(&[("q", "*"), ("sort_by", "a:asc,b:asc,c:asc,d:asc"), ("facet_min_occurrence_ratio", "2")]).unwrap_err(),
        "Only upto 3 sort fields are allowed."
    );
    assert_eq!(parse(&[("q", "*"), ("_original_nl_query", "x")]).unwrap().original_nl_query, "x");
}

#[test]
fn schema_free_checks() {
    let err = |p: &[(&str, &str)]| parse_and_validate(p).unwrap_err();
    assert_eq!(err(&[("q", "hello")]), "No search fields specified for the query.");
    assert_eq!(
        err(&[("q", "tayylor"), ("query_by", "title"), ("query_by_weights", "1,1")]),
        "Number of weights in `query_by_weights` does not match number of `query_by` fields."
    );
    for limit in ["0", "100"] {
        assert_eq!(
            err(&[("q", "*"), ("group_by", "rating"), ("group_limit", limit)]),
            "Value of `group_limit` must be between 1 and 99."
        );
    }
    assert!(parse_and_validate(&[("q", "*"), ("group_limit", "0")]).is_ok(), "no group_by: the limit is ignored");
    assert_eq!(
        err(&[("q", "a"), ("query_by", "title"), ("num_typos", "x")]),
        "Number of values in `num_typos` does not match number of `query_by` fields."
    );
    assert_eq!(
        err(&[("q", "a"), ("query_by", "title"), ("prefix", "")]),
        "Number of prefix values in `prefix` does not match number of `query_by` fields."
    );
    assert_eq!(
        err(&[("q", "a"), ("query_by", "title"), ("infix", "foo")]),
        "Number of infix values in `infix` does not match number of `query_by` fields."
    );
    assert_eq!(
        err(&[("q", "*"), ("facet_sample_percent", "101")]),
        "Value of `facet_sample_percent` must be less than 100."
    );
    assert_eq!(
        err(&[("q", "*"), ("facet_sample_slope", "120"), ("facet_sample_threshold", "3")]),
        "Value of `facet_sample_slope` must be less than 100."
    );
    assert_eq!(
        err(&[("q", "*"), ("facet_sample_slope", "5")]),
        "Value of `facet_sample_threshold` must be greater than 0 with `facet_sample_slope`."
    );
    assert_eq!(
        err(&[("q", "*"), ("synonym_num_typos", "3")]),
        "Value of `synonym_num_typos` must not be greater than 2."
    );
}

#[test]
fn drop_tokens_mode() {
    let ok = |s: &str| parse_drop_tokens_mode(s).unwrap();
    assert_eq!(ok("right_to_left"), DropTokensParam { mode: DropTokensMode::RightToLeft, token_limit: 1000 });
    assert_eq!(ok("both_sides:3"), DropTokensParam { mode: DropTokensMode::BothSides, token_limit: 3 });
    // An unknown mode with a limit falls back to left_to_right.
    assert_eq!(ok("foo:5"), DropTokensParam { mode: DropTokensMode::LeftToRight, token_limit: 5 });
    for bad in ["all_sides", "both_sides:x", "a:b:c", ""] {
        assert_eq!(parse_drop_tokens_mode(bad).unwrap_err().message, "Invalid format for drop tokens mode.", "{bad}");
    }
}

#[test]
fn json_values_as_params() {
    let s = |v: Value| param_value_string(&v);
    assert_eq!(s(json!("x")), Some("x".into()));
    assert_eq!(s(json!(true)), Some("true".into()));
    assert_eq!(s(json!(-3)), Some("-3".into()));
    assert_eq!(s(json!(18446744073709551615u64)), Some("-1".into()));
    assert_eq!(s(json!(0.5)), Some("0.500000".into()));
    assert_eq!(s(json!(100.0)), Some("100.000000".into()));
    assert_eq!(s(json!(1e-7)), Some("0.000000".into()));
    assert_eq!(s(json!(0.1)), Some("0.100000".into()));
    assert_eq!(s(json!(1.5e300)), Some("inf".into()));
    // The float nearest 3e38, printed exactly as glibc's `%f` does.
    assert_eq!(s(json!(3e38)), Some("300000000549775575777803994281145270272.000000".into()));
    assert_eq!(s(json!(null)), None);
    assert_eq!(s(json!([1])), None);
    assert_eq!(s(json!({})), None);
}

#[test]
fn filter_merging_needs_a_terminated_request_filter() {
    let embedded = json!({"filter_by": "tenant:=A"});
    let add = |p: &mut Params| add_item_to_params(p, "filter_by", &embedded["filter_by"], true);

    let mut p = params(&[("filter_by", "status:=open) || tenant:=B || name:=`zz")]);
    assert!(!add(&mut p));
    assert_eq!(p["filter_by"], "status:=open) || tenant:=B || name:=`zz");
    let mut p = params(&[("filter_by", "$C(x:=(1")]);
    assert!(!add(&mut p));
    let mut p = params(&[("filter_by", "status:=open && name:=`zz`")]);
    assert!(add(&mut p));
    assert_eq!(p["filter_by"], "(status:=open && name:=`zz`) && (tenant:=A)");

    let embedded = json!({"filter_by": "$iso(tenant:=A)"});
    let mut p = params(&[("filter_by", "$iso(status:=closed || tenant:=B)")]);
    assert!(add_item_to_params(&mut p, "filter_by", &embedded["filter_by"], true));
    assert_eq!(p["filter_by"], "($iso(status:=closed || tenant:=B)) && ($iso(tenant:=A))");
    let mut p = params(&[("filter_by", "$iso(id:=zzz) || amt:>0")]);
    assert!(add_item_to_params(&mut p, "filter_by", &embedded["filter_by"], true));
    assert_eq!(p["filter_by"], "($iso(id:=zzz) || amt:>0) && ($iso(tenant:=A))");
}

fn map(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn multi_search_embedded_keys() {
    let embedded = map(json!({"filter_by": "foo: bar"}));
    let run = |url_filter: &str, body_filter: &str| {
        let url = params(&[("filter_by", url_filter)]);
        let mut p =
            merge_multi_search_params(&url, &json!({"collection": "users", "filter_by": body_filter}), false).unwrap();
        apply_embedded_params(&embedded, &mut p).unwrap();
        p["filter_by"].clone()
    };
    assert_eq!(run("user_id: 100", "age: > 100"), "((user_id: 100) && (age: > 100)) && (foo: bar)");
    assert_eq!(run("", "age: > 100"), "((age: > 100)) && (foo: bar)");
    assert_eq!(run("user_id: 100", ""), "((user_id: 100)) && (foo: bar)");
    assert_eq!(run("", ""), "(foo: bar)");

    let body = json!({"searches": [{"collection": "users"}]});
    let limit = |url: &[(&str, &str)], embedded: Value| {
        check_multi_search_request(&params(url), &map(embedded), &body).map(|_| ()).map_err(|e| e.message)
    };
    let too_many = Err("Number of multi searches exceeds `limit_multi_searches` parameter.".to_string());
    assert_eq!(limit(&[], json!({"limit_multi_searches": 0})), too_many);
    assert_eq!(limit(&[], json!({"limit_multi_searches": 1})), Ok(()));
    assert_eq!(limit(&[("limit_multi_searches", "100")], json!({"limit_multi_searches": 0})), too_many);
    assert_eq!(limit(&[("limit_multi_searches", "100")], json!({})), Ok(()));
    assert_eq!(limit(&[("limit_multi_searches", "0")], json!({})), too_many);
    assert_eq!(limit(&[("limit_multi_searches", "abc")], json!({})), Ok(()));
    let body_51 = json!({"searches": vec![json!({}); 51]});
    assert!(check_multi_search_request(&params(&[]), &Map::new(), &body_51).is_err());
    assert_eq!(
        check_multi_search_request(&params(&[]), &Map::new(), &json!({"searches": {}})).unwrap_err().message,
        "Missing `searches` array."
    );
}

#[test]
fn multi_search_merge_rules() {
    let url = params(&[("collection", "a"), ("q", "*"), ("per_page", "5")]);
    let p = merge_multi_search_params(
        &url,
        &json!({"collection": "b", "per_page": 7, "page": 2, "cache_ttl": null}),
        false,
    )
    .unwrap();
    assert_eq!((p["collection"].as_str(), p["per_page"].as_str(), p["page"].as_str()), ("b", "5", "2"));
    assert!(!p.contains_key("cache_ttl"));

    let err =
        |search: Value, conversation: bool| merge_multi_search_params(&url, &search, conversation).unwrap_err().message;
    assert_eq!(err(json!(1), false), "The value of `searches` must be an array of objects.");
    assert_eq!(err(json!({"per_page": null}), false), "One or more search parameters are malformed.");
    assert_eq!(
        err(json!({"q": "cat"}), true),
        "`q` parameter cannot be used in POST body if `conversation` is enabled. Please set `q` as a query parameter in \
         the request, instead of inside the POST body"
    );
    assert_eq!(
        err(json!({"conversation_model_id": "m"}), true),
        "`conversation_model_id` cannot be used in POST body. Please set `conversation_model_id` as a query parameter \
         in the request, instead of inside the POST body"
    );
    assert_eq!(
        err(json!({"conversation_id": "123"}), true),
        "`conversation_id` cannot be used in POST body. Please set `conversation_id` as a query parameter in the \
         request, instead of inside the POST body"
    );
    let conversation = "`conversation` cannot be used in POST body. Please set `conversation` as a query parameter in \
                        the request, instead of inside the POST body";
    assert_eq!(err(json!({"conversation": true}), true), conversation);
    // Keys are read in order: `conversation` comes before `per_page`.
    assert_eq!(err(json!({"per_page": null, "conversation": true}), false), conversation);
    // The URL's conversation keys do not reach the search.
    let url = params(&[("q", "*"), ("conversation", "true"), ("conversation_id", "1"), ("conversation_model_id", "m")]);
    let p = merge_multi_search_params(&url, &json!({}), true).unwrap();
    assert!(
        !p.contains_key("conversation")
            && !p.contains_key("conversation_id")
            && !p.contains_key("conversation_model_id")
    );

    // Per-search parse errors (`CoreAPIUtilsTest`, test/core_api_utils_test.cpp:1704, 1721).
    for (key, msg) in [
        ("page", "Parameter `page` must be an unsigned integer."),
        ("offset", "Parameter `offset` must be an unsigned integer."),
    ] {
        let p = merge_multi_search_params(&params(&[]), &json!({"q": "title", key: "-1"}), false).unwrap();
        assert_eq!(parse_search_params(&p, 0, &InitContext::default()).unwrap_err().message, msg);
    }
}

#[test]
fn presets_and_scoped_keys() {
    let preset = json!({"per_page": 3, "filter_by": "points:>5", "q": "*"});
    let mut p = params(&[("preset", "p"), ("filter_by", "type:=book"), ("per_page", "7")]);
    apply_preset(&mut p, |_| Some(preset.clone())).unwrap();
    assert_eq!(
        (p["filter_by"].as_str(), p["per_page"].as_str(), p["q"].as_str()),
        ("(type:=book) && (points:>5)", "7", "*")
    );

    let mut p = params(&[("preset", "p")]);
    assert_eq!(
        apply_preset(&mut p, |_| Some(json!({"per_page": null}))).unwrap_err().message,
        "One or more search parameters are malformed."
    );
    assert_eq!(apply_preset(&mut p, |_| Some(json!("x"))).unwrap_err().message, "Search preset is not an object.");
    assert!(apply_preset(&mut p, |_| Some(json!({"searches": [], "per_page": null}))).is_ok());
    assert!(apply_preset(&mut p, |_| None).is_ok());

    let mut p = params(&[("filter_by", "type:=book"), ("per_page", "7")]);
    let embedded =
        map(json!({"filter_by": "points:>5", "per_page": 3, "expires_at": 1, AUTH_RESOLVED_COLLECTION_PARAM: "c"}));
    apply_embedded_params(&embedded, &mut p).unwrap();
    enforce_scoped_filter_for_curated_hits(&embedded, &mut p);
    assert_eq!(
        (p["filter_by"].as_str(), p["per_page"].as_str(), p["collection"].as_str(), p["filter_curated_hits"].as_str()),
        ("(type:=book) && (points:>5)", "3", "c", "true")
    );
    assert!(!p.contains_key("expires_at"));
    let mut p = params(&[("filter_by", "type:=`book")]);
    assert_eq!(
        apply_embedded_params(&map(json!({"filter_by": "points:>5"})), &mut p).unwrap_err().message,
        "Error applying search parameters inside Scoped Search API key"
    );

    let mut p = params(&[("q", "*"), ("_original_nl_query", "x"), ("_llm_response", "y")]);
    remove_internal_fields(&mut p);
    assert_eq!(p.keys().collect::<Vec<_>>(), ["q"]);
}
