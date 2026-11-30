//! Parse-level cases from v31's tests (test/filter_test.cpp, collection_filtering_test.cpp,
//! collection_join_test.cpp, geo_filtering_test.cpp, geo_filtering_old_test.cpp) plus the field types the
//! fixture collection does not have (int32, float, bool, geo), checked against v31's code paths.

use NumComparator::*;
use serde_json::json;
use ts_query::filter::{
    Filter, FilterNode, FilterNodeKind, FilterOperator, NumComparator, ParseOptions, SearchSchema, parse_filter_query,
};
use ts_schema::Field;

fn schema() -> SearchSchema {
    let field = |name: &str, type_: &str| Field::new(name, type_, false);
    let mut color = field("color", "string");
    color.optional = true;
    color.track_missing_values = true;
    let mut summary = field("summary", "string");
    summary.optional = true;
    let mut emb = field("emb", "float[]");
    emb.num_dim = 4;
    SearchSchema::new([
        field("name", "string"),
        field("title", "string"),
        field("tags", "string[]"),
        field("age", "int32"),
        field("years", "int32"),
        field("points", "int32"),
        field("big", "int64"),
        field("rating", "float"),
        field("is_active", "bool"),
        field("popular", "bool"),
        field("bool_array", "bool[]"),
        field("loc", "geopoint"),
        field("locs", "geopoint[]"),
        field("area", "geopolygon"),
        field("ingredients", "object[]"),
        field("ingredients.name", "string[]"),
        field("ingredients.concentration", "int32[]"),
        color,
        summary,
        emb,
        field("dyn", "string*"),
        field("auto_field", "auto"),
    ])
}

fn collections(name: &str) -> bool {
    matches!(name, "Customers" | "Products")
}

fn parse_with(q: &str, options: &ParseOptions) -> Result<Option<FilterNode>, String> {
    parse_filter_query(q, &schema(), &collections, options).map_err(|e| {
        assert_eq!(e.code, 400, "{q}: {}", e.message);
        e.message
    })
}

fn tree(q: &str) -> FilterNode {
    match parse_with(q, &ParseOptions::default()) {
        Ok(Some(t)) => t,
        other => panic!("{q}: {other:?}"),
    }
}

fn leaf(q: &str) -> Filter {
    tree(q).filter().cloned().unwrap_or_else(|| panic!("{q}: not a leaf"))
}

fn err(q: &str) -> String {
    match parse_with(q, &ParseOptions::default()) {
        Err(e) => e,
        Ok(t) => panic!("{q}: accepted as {t:?}"),
    }
}

fn values(f: &Filter) -> Vec<&str> {
    f.values.iter().map(String::as_str).collect()
}

fn children(t: &FilterNode) -> (FilterOperator, &FilterNode, &FilterNode) {
    match &t.kind {
        FilterNodeKind::Operator { op, left, right } => (*op, left, right),
        FilterNodeKind::Filter(f) => panic!("leaf {f:?}"),
    }
}

#[test]
fn empty_filter_is_no_filter() {
    assert_eq!(parse_with("", &ParseOptions::default()), Ok(None));
    assert_eq!(parse_with("   ", &ParseOptions::default()), Ok(None));
    assert_eq!(err("()"), "Filter query cannot be empty.");
}

#[test]
fn operators_are_left_associative_with_equal_precedence() {
    let t = tree("name: James || tags: gold && tags: silver");
    assert_eq!(t.filter_query, "name: James || tags: gold && tags: silver");
    let (op, left, right) = children(&t);
    assert_eq!(op, FilterOperator::And);
    assert_eq!(right.filter().unwrap().field_name, "tags");
    let (op, a, b) = children(left);
    assert_eq!(op, FilterOperator::Or);
    assert_eq!(left.filter_query, "name: James || tags: gold");
    assert_eq!(a.filter().unwrap().field_name, "name");
    assert_eq!(b.filter_query, "tags: gold");

    let t = tree("name: James || (tags: gold && tags: [silver, bronze])");
    let (op, _, right) = children(&t);
    assert_eq!(op, FilterOperator::Or);
    assert_eq!(children(right).0, FilterOperator::And);
}

#[test]
fn leftover_operands_keep_the_last() {
    // toParseTree returns the top of the stack (src/filter.cpp:896).
    assert_eq!(leaf("(name: a)(age: 5)").field_name, "age");
}

#[test]
fn string_filters() {
    let f = leaf("name: foo");
    assert_eq!((values(&f), f.comparators.clone(), f.apply_not_equals), (vec!["foo"], vec![Contains], false));
    let f = leaf("name: [`ALPHA1]X`,`ALPHA2]X`,`ALPHA3]X`]");
    assert_eq!(values(&f), ["ALPHA1]X", "ALPHA2]X", "ALPHA3]X"]);
    let f = leaf("name:= Jeremy Howard");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["Jeremy Howard"], vec![Equals]));
    let f = leaf("tags:!= gold");
    assert_eq!((values(&f), f.comparators.clone(), f.apply_not_equals), (vec!["gold"], vec![NotEquals], true));
    let f = leaf("tags: != [gold, silver]");
    assert_eq!((f.comparators.clone(), f.apply_not_equals), (vec![NotEquals, NotEquals], true));
    let f = leaf("title:!x");
    assert_eq!((values(&f), f.comparators.clone(), f.apply_not_equals), (vec!["x"], vec![Contains], true));
    // A lone `!` is a value.
    assert_eq!(values(&leaf("title:!")), ["!"]);
    // A single value between backticks is its inside, as each of a list's is (v31 kept them, so `` f:`KAT*` `` was
    // no prefix: typesense#3196).
    assert_eq!(values(&leaf("title:=`a\\`b`")), ["a\\`b"]);
    assert_eq!(values(&leaf("title:`KAT*`")), ["KAT*"]);
    assert_eq!(values(&leaf("title:[`it\\`s`]")), ["it\\`s"]);
    assert_eq!(values(&leaf("name:= S*")), ["S*"]);
}

#[test]
fn phrases() {
    let f = leaf("title: \"x y\"");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["x y"], vec![ContainsPhrase]));
    // One phrase in a list makes the plain values exact matches.
    let f = leaf("title:[`\"x y\"`, foo]");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["x y", "foo"], vec![ContainsPhrase, Equals]));
    let f = leaf("title:!=[`\"word\"`]");
    assert_eq!((f.comparators, f.apply_not_equals), (vec![ContainsPhrase], true));
}

#[test]
fn string_errors() {
    for q in ["tags:", "tags:=", "tags:= ", "tags:!=", "tags:!= "] {
        assert_eq!(err(q), "Error with filter field `tags`: Filter value cannot be empty.", "{q}");
    }
    // Accepted by the parser; v31 rejects these when evaluating (empty token list).
    assert_eq!(values(&leaf("tags:!=[`foo`, ``]")), ["foo", ""]);
}

#[test]
fn numeric_filters() {
    let f = leaf("age: > 32");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["32"], vec![GreaterThan]));
    assert_eq!(leaf("age: >= 32").comparators, [GreaterThanEquals]);
    let f = leaf("age: != 21");
    assert_eq!((f.comparators.clone(), f.apply_not_equals), (vec![NotEquals], false));
    let f = leaf("age: != [21]");
    assert_eq!((f.comparators.clone(), f.apply_not_equals), (vec![Equals], true));
    let f = leaf("age: [<=21, >32]");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["21", "32"], vec![LessThanEquals, GreaterThan]));
    let f = leaf("age: != [<24, >44]");
    assert_eq!((f.comparators.clone(), f.apply_not_equals), (vec![LessThan, GreaterThan], true));
    let f = leaf("age: [21..32, >44]");
    assert_eq!(
        (values(&f), f.comparators.clone()),
        (vec!["21", "32", "44"], vec![RangeInclusive, RangeInclusive, GreaterThan])
    );
    let f = leaf("rating: [0..6, >8]");
    assert_eq!(values(&f), ["0", "6", "8"]);
    assert_eq!(values(&leaf("rating: <5")), ["5"]);
    assert!(leaf("rating: != [7.812]").apply_not_equals);
    for (q, n) in [("age:![25]", 1), ("age:![25, 30]", 2), ("rating:![4.5]", 1), ("age:!=[25]", 1)] {
        let f = leaf(q);
        assert!(f.apply_not_equals && f.comparators.iter().all(|c| *c == Equals) && f.values.len() == n, "{q}");
    }
    let f = leaf("age: !5");
    assert_eq!((f.comparators.clone(), f.apply_not_equals), (vec![Equals], true));
    // `!` before a range is dropped (src/filter.cpp:583-595).
    assert!(!leaf("age: !1..5").apply_not_equals);
    // `:=` is skipped for numbers, so `:=>5` is `> 5`.
    assert_eq!(leaf("age:=>5").comparators, [GreaterThan]);
    assert_eq!(values(&leaf("big: 99999999999999999999")), ["99999999999999999999"]);
    assert_eq!(values(&leaf("rating: inf")), ["inf"]);
    assert_eq!(values(&leaf("age: 1....2")), ["1", "2"]);
}

#[test]
fn numeric_errors() {
    let cases = [
        ("age:", "Error with filter field `age`: Numerical field has an invalid comparator."),
        ("points: \"100\"", "Error with filter field `points`: Numerical field has an invalid comparator."),
        ("points:<= foo", "Error with filter field `points`: Not an int32."),
        ("points: 100.34", "Error with filter field `points`: Not an int32."),
        ("points: <100.0", "Error with filter field `points`: Not an int32."),
        ("points: <2230070399", "Error with filter field `points`: `2230070399` exceeds the range of an int32."),
        (
            "points:<= 9223372036854775808",
            "Error with filter field `points`: `9223372036854775808` exceeds the range of an int32.",
        ),
        ("age:!", "Error with filter field `age`: Filter value cannot be empty after '!' operator."),
        ("rating:!", "Error with filter field `rating`: Filter value cannot be empty after '!' operator."),
        ("age:!   ", "Error with filter field `age`: Filter value cannot be empty after '!' operator."),
        ("age:!=", "Error with filter field `age`: Not an int32."),
        ("rating:!=", "Error with filter field `rating`: Not a float."),
        ("rating: 1e40", "Error with filter field `rating`: Numerical field has an invalid comparator."),
        (
            "rating: abc..",
            "Error with filter field `rating`: A range filter must have a start and an end value, like `[10..20]`.",
        ),
        (
            "age: [1..2..3]",
            "Error with filter field `age`: A range filter must have a start and an end value, like `[10..20]`.",
        ),
        ("big: 1.5", "Error with filter field `big`: Not an int64."),
    ];
    for (q, msg) in cases {
        assert_eq!(err(q), msg, "{q}");
    }
}

#[test]
fn bool_filters() {
    let f = leaf("is_active: false");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["0"], vec![Equals]));
    let f = leaf("is_active: !true");
    assert_eq!((values(&f), f.comparators.clone(), f.apply_not_equals), (vec!["1"], vec![NotEquals], false));
    let f = leaf("is_active:![true, false]");
    assert_eq!((values(&f), f.comparators.clone(), f.apply_not_equals), (vec!["1", "0"], vec![Equals, Equals], true));
    let f = leaf("popular: !=[true, false]");
    assert!(f.apply_not_equals);
    assert_eq!(leaf("bool_array:!= [true]").values, ["1"]);

    assert_eq!(
        err("is_active:!"),
        "Error with filter field `is_active`: Filter value cannot be empty after '!' operator."
    );
    assert_eq!(
        err("is_active:!="),
        "Error with filter field `is_active`: Filter value cannot be empty after '!' operator."
    );
    // The generic `:=` skip leaves nothing, and the bool branch reports a plain empty value.
    assert_eq!(err("bool_array:="), "Error with filter field `bool_array`: Filter value cannot be empty.");
    assert_eq!(
        err("is_active:=="),
        "Error with filter field `is_active`: Filter value cannot be empty after '!' operator."
    );
    assert_eq!(err("is_active: maybe"), "Value of filter field `is_active` must be `true` or `false`.");
    assert_eq!(err("is_active: [true, x]"), "Values of filter field `is_active`: must be `true` or `false`.");
}

#[test]
fn id_filters() {
    let f = leaf("id: *");
    assert_eq!((values(&f), f.comparators.clone()), (vec!["*"], vec![Equals]));
    let f = leaf("id: != [foo, *, bar]");
    assert_eq!((values(&f), f.comparators.clone(), f.apply_not_equals), (vec!["*"], vec![NotEquals], true));
    assert_eq!(values(&leaf("id: [foo, bar]")), ["foo", "bar"]);
    // Only the first value of an unbracketed list counts.
    assert_eq!(values(&leaf("id: a, b")), ["a"]);
    for q in ["id:", "id:=", "id:= ", "id: ", "id: ``", "id: !", "id:!="] {
        assert_eq!(err(q), "Error with filter field `id`: Filter value cannot be empty.", "{q}");
    }

    // Without a schema and without field validation, as `ValidateIdFiltersWithoutResolution`.
    let options = ParseOptions { validate_field_names: false, ..Default::default() };
    for q in ["id: foo", "id: [foo, bar]"] {
        let t = parse_filter_query(q, &SearchSchema::default(), &collections, &options).unwrap().unwrap();
        assert_eq!(t.filter().unwrap().field_name, "id");
    }

    let mut t = tree("id: [a, b, c] || id: *");
    t.resolve_ids(&mut |doc_id| (doc_id != "b").then(|| format!("{}", doc_id.len() + 10)));
    let (_, left, right) = children(&t);
    assert_eq!((values(left.filter().unwrap()), left.filter().unwrap().comparators.len()), (vec!["11", "11"], 2));
    assert_eq!(values(right.filter().unwrap()), ["*"]);
}

#[test]
fn field_lookup() {
    assert_eq!(err("BLAH"), "Could not parse the filter query.");
    assert_eq!(err("nope: 100"), "Could not find a filter field named `nope` in the schema.");
    assert_eq!(err("emb: 1"), "Cannot filter on vector field `emb`.");
    assert_eq!(
        err("ingredients: x"),
        "Error with filter field `ingredients`: Unidentified field data type, see docs for supported data types."
    );
    // Dynamic fields are not in v31's search_schema.
    assert_eq!(err("dyn: x"), "Could not find a filter field named `dyn` in the schema.");

    let options = ParseOptions { validate_field_names: false, ..Default::default() };
    let t = parse_with("nope: 1 && name: a", &options).unwrap().unwrap();
    let (_, left, _) = children(&t);
    assert!(left.filter().unwrap().is_ignored_filter);
}

#[test]
fn missing_filters() {
    let f = leaf("color: !_missing");
    assert_eq!((f.comparators.clone(), f.apply_not_equals, f.values.len()), (vec![Missing], true, 0));
    assert!(!leaf("color: _missing").apply_not_equals);
    let msg =
        "Missing filter can only be applied to optional fields with `track_missing_values` enabled in the schema.";
    assert_eq!(err("title: _missing"), msg);
    assert_eq!(err("summary: _missing"), msg);
    assert_eq!(err("age: !_missing"), msg);
    assert_eq!(values(&leaf("title:= _missing")), ["_missing"]);
}

#[test]
fn object_filters() {
    let t = tree("ingredients.{name : cheese && concentration : >50}");
    assert!(t.is_object_filter_root);
    assert_eq!(t.object_field_name, "ingredients");
    assert_eq!(t.filter_query, "ingredients.{name : cheese && concentration : >50}");
    let (_, left, right) = children(&t);
    assert_eq!(left.filter().unwrap().field_name, "ingredients.name");
    assert_eq!(values(right.filter().unwrap()), ["50"]);

    let t = tree("name: Pasta && ingredients.{name: cheese}");
    let (_, _, right) = children(&t);
    assert!(right.is_object_filter_root && right.filter().unwrap().field_name == "ingredients.name");

    for q in [
        "x.{}",
        "ingredients.{}",
        "ingredients.{   }",
        "ingredients.{} && name: Pasta",
        "name: Pasta && ingredients.{}",
        "name: Pasta || ingredients.{ }",
        "(name: Pasta && name: Pasta) && ingredients.{}",
        "ingredients.{name: cheese} && ingredients.{}",
    ] {
        assert_eq!(err(q), "Object filter cannot be empty.", "{q}");
    }
    assert_eq!(err("ingredients.{name : cheese && }"), "Could not parse the filter query: unbalanced `&&` operands.");
    assert_eq!(
        err("ingredients.{name : cheese && concentration:30"),
        "Could not parse the object filter: unbalanced curly braces."
    );
    assert_eq!(
        err("ingredients.{name : cheese && concentrations:30}"),
        "Could not find a filter field named `ingredients.concentrations` in the schema."
    );
    assert_eq!(
        err("ingredients{name : cheese && concentration:30}"),
        "Could not find a filter field named `ingredients{name` in the schema."
    );
    assert_eq!(err("ingredients.{name: {x}}"), "Nested object filters are not supported.");
}

#[test]
fn reference_filters() {
    let f = leaf("$Customers(customer_id:=customer_a && product_price:<100)");
    assert_eq!(f.referenced_collection_name, "Customers");
    assert_eq!(f.field_name, "customer_id:=customer_a && product_price:<100");
    assert!(!f.is_negate_join);
    assert!(leaf("!$Customers(x: (1))").is_negate_join);

    assert_eq!(err("$foo:=customer_a"), "Could not parse the reference filter: `$foo:=customer_a`.");
    assert_eq!(err("$foo(:=customer_a"), "Could not parse the reference filter: `$foo(:=customer_a`.");
    assert_eq!(err("$foo(:=customer_a)"), "Referenced collection `foo` not found.");
    assert_eq!(err("$Customers()"), "Could not parse the filter query.");
}

#[test]
fn geo_filters() {
    let fmt = "Value of filter field `loc`: must be in the `([-44.50, 170.29], radius: 0.75 km, exact_filter_radius: 5 km)` \
               or ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7 km) format.";
    let old_fmt = "Value of filter field `loc`: must be in the `(-44.50, 170.29, 0.75 km)` or \
                   (56.33, -65.97, 23.82, -127.82) format.";

    let f = leaf("loc: ([48.85825332869331, 2.303816427653377], radius: 1 mi)");
    assert_eq!(values(&f), ["48.85825332869331, 2.303816427653377, 1, mi"]);
    assert_eq!(
        (f.comparators.clone(), f.params),
        (vec![LessThanEquals], vec![json!({"exact_filter_radius": 10000.0})])
    );

    let f = leaf("loc: ([48.9, 2.3], radius: 1 km, exact_filter_radius: 2 mi)");
    assert_eq!(f.params, [json!({"exact_filter_radius": 2.0 * 1609.34})]);

    let f = leaf("loc: [([48.90615, 2.34358], radius: 1 km), ([48.8462, 2.34515], radius: 1 km)]");
    assert_eq!(values(&f), ["48.90615, 2.34358, 1, km", "48.8462, 2.34515, 1, km"]);
    assert_eq!(f.params.len(), 2);

    let f = leaf(
        "loc: ([48.87756059389807, 2.3443610121873206, 48.859636574404355,2.351469427048221, 48.85745408145392, 2.3267084486160856])",
    );
    assert_eq!(f.values.len(), 1);
    assert_eq!(f.params, [json!({"exact_filter_radius": 10000.0})]);

    assert_eq!(err("loc: ([NaN, nan], radius: 1 mi)"), fmt);
    assert_eq!(err("loc: ([48.85825332869331, 2.303816427653377])"), fmt);
    assert_eq!(err("loc: ([48.87756059389807, 2.3443610121873206, NaN, nan])"), fmt);
    assert_eq!(
        err("loc: ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7k)"),
        "Unit must be either `km` or `mi`."
    );

    // Old format.
    assert_eq!(values(&leaf("loc: (48.90615, 2.34358, 1 km)")), ["48.90615, 2.34358, 1, km"]);
    assert_eq!(values(&leaf("loc: (10, 20, 11, 12, 14, 16, 10, 20)")), ["10, 20, 11, 12, 14, 16, 10, 20"]);
    assert_eq!(err("loc: (NaN, nan, 1 mi)"), old_fmt);
    assert_eq!(err("loc: (1, 2, 3 ft)"), "Unit must be either `km` or `mi`.");
    // The old list form adds a second `)` to its last value, so it never parses (src/filter.cpp:686-688).
    assert_eq!(err("loc: [(1, 2, 3 km)]"), "Unit must be either `km` or `mi`.");

    assert_eq!(values(&leaf("area: (10.5, 20.5)")), ["10.5, 20.5"]);
    assert_eq!(err("area: (1, 2, 3)"), "Value of geopolygon filter field must be in the format `(-44.50, 170.29)`");
}

#[test]
fn max_ops() {
    let group = "(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5)))";
    let extreme = [group; 10].join(" ||");
    assert!(tree(&extreme).is_operator());
    let over = format!("{extreme}|| {group}");
    assert_eq!(
        err(&over),
        "`filter_by` has too many operations. Maximum allowed: 100. Use `--filter-by-max-ops` command line argument to \
         customize this value."
    );
    let options = ParseOptions { max_ops: 109, ..Default::default() };
    assert!(parse_with(&over, &options).is_ok());
    let more = format!("{over}|| {group}");
    assert!(parse_with(&more, &options).unwrap_err().contains("Maximum allowed: 109."));
    let unchecked = ParseOptions { validate_max_ops: false, ..Default::default() };
    assert!(parse_with(&more, &unchecked).is_ok());
}

#[test]
fn structure_errors() {
    let cases = [
        ("(name: a", "Could not parse the filter query: unbalanced parentheses."),
        ("name: a)", "Could not parse the filter query: unbalanced parentheses."),
        ("name: a &&", "Could not parse the filter query: unbalanced `&&` operands."),
        ("|| name: a", "Could not parse the filter query: unbalanced `||` operands."),
        ("& name: a", "Could not parse the filter filter_query."),
        ("name: [ (a", "Could not parse the geopoint filter."),
        ("title:=a.{b}", "Could not parse the filter query."),
        ("name: a &&\nage: 1", "Could not find a filter field named `\nage` in the schema."),
    ];
    for (q, msg) in cases {
        assert_eq!(err(q), msg, "{q:?}");
    }
    // A `(` right after the colon runs to its `)`; `&&` inside it is part of the value. On a string field the value is
    // a text expression (not in v31, which matched its words as plain words); `:=` keeps v31's exact value.
    let f = leaf("name: (a && b)");
    assert!(f.expression && !f.apply_not_equals);
    assert_eq!(values(&f), ["a && b"]);
    let f = leaf("name:!=(a NEAR/2 (b OR c))");
    assert!(f.expression && f.apply_not_equals);
    assert_eq!(values(&f), ["a NEAR/2 (b OR c)"]);
    let f = leaf("name:= (a && b)");
    assert!(!f.expression);
    assert_eq!(values(&f), ["(a && b)"]);
    assert!(err("name:(a NEAR/x b)").starts_with("Error with filter field `name`:"), "{}", err("name:(a NEAR/x b)"));
    assert!(err("name:(text:a)").starts_with("Error with filter field `name`:"), "{}", err("name:(text:a)"));
}

#[test]
fn never_panics() {
    // Grammar bytes, field names and multi-byte characters; slicing must never land inside a character.
    let atoms = [
        "loc",
        "area",
        "name",
        "age",
        "rating",
        "is_active",
        "id",
        "ingredients",
        "$Customers",
        "!",
        ":",
        "=",
        "!=",
        "<",
        ">=",
        "..",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        ".",
        ".{",
        "`",
        "\\`",
        ",",
        "&&",
        "||",
        "&",
        "|",
        " ",
        "\"",
        "1",
        "2.5",
        "km",
        "mi",
        "radius",
        "exact_filter_radius",
        "é",
        "中",
        "\n",
        "\t",
        "*",
        "_missing",
        "nan",
        "-",
    ];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let options = ParseOptions::default();
    for _ in 0..20_000 {
        let len = 1 + next() % 14;
        let q: String = (0..len).map(|_| atoms[(next() % atoms.len() as u64) as usize]).collect();
        let _ = parse_filter_query(&q, &schema(), &collections, &options);
    }
    assert!(parse_with("loc: é([1,2], radius: 1km)", &options).is_err());
    assert!(parse_with("loc: ([1,2]é, radius: 1km) && loc: ([3,4])", &options).is_err());
}
