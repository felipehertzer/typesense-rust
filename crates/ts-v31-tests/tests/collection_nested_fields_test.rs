//! v31 `test/collection_nested_fields_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

use ts_v31_tests::*;
#[test]
fn FlattenJSONObject() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut json_str = r#"{
        "company": {"name": "nike"},
        "employees": { "num": 1200 },
        "locations": [
            { "pincode": 100, "country": "USA",
              "address": { "street": "One Bowerman Drive", "city": "Beaverton", "products": ["shoes", "tshirts"] }
            },
            { "pincode": 200, "country": "Canada",
              "address": { "street": "175 Commerce Valley", "city": "Thornhill", "products": ["sneakers", "shoes"] }
            }
        ]}
    "#;

    let mut nested_fields: Vec<F> = vec![field!("locations", field_types::OBJECT_ARRAY, false)];

    // array of objects
    let mut flattened_fields: Vec<ts_schema::Field> = vec![];
    let mut doc = parse(&json_str);
    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());
    assert_eq!(5 as usize, flattened_fields.size());

    for f in flattened_fields.iter() {
        assert!(f.is_array());
    }

    let mut expected_json = r#"
        {
            ".flat": ["locations.address.city","locations.address.products","locations.address.street",
                      "locations.country", "locations.pincode"],
            "company":{"name":"nike"},
            "employees":{"num":1200},
            "locations":[
                {"address":{"city":"Beaverton","products":["shoes","tshirts"],
                "street":"One Bowerman Drive"},"country":"USA","pincode":100},

                {"address":{"city":"Thornhill","products":["sneakers","shoes"],
                "street":"175 Commerce Valley"},"country":"Canada","pincode":200}
            ],

            "locations.address.city":["Beaverton","Thornhill"],
            "locations.address.products":["shoes","tshirts","sneakers","shoes"],
            "locations.address.street":["One Bowerman Drive","175 Commerce Valley"],
            "locations.country":["USA","Canada"],
            "locations.pincode":[100,200]
        }
    "#;

    // handle order of generation differences between compilers (due to iteration of unordered map)
    let mut expected_flat_fields = doc[".flat"].sv();
    expected_flat_fields.sort();
    doc[".flat"] = json!(expected_flat_fields);

    assert_eq!(doc.dump(), parse(&expected_json).dump());

    // plain object
    flattened_fields.clear();
    doc = parse(&json_str);
    nested_fields = vec![field!("company", field_types::OBJECT, false)];

    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());

    expected_json = r#"
        {
          ".flat": ["company.name"],
          "company":{"name":"nike"},
          "company.name":"nike",
          "employees":{"num":1200},
          "company.name":"nike",
          "locations":[
                {"address":{"city":"Beaverton","products":["shoes","tshirts"],
                 "street":"One Bowerman Drive"},"country":"USA","pincode":100},
                {"address":{"city":"Thornhill","products":["sneakers","shoes"],"street":"175 Commerce Valley"},
                 "country":"Canada","pincode":200}
          ]
        }
    "#;

    assert_eq!(doc.dump(), parse(&expected_json).dump());

    // plain object inside an array
    flattened_fields.clear();
    doc = parse(&json_str);
    nested_fields = vec![field!("locations.address", field_types::OBJECT, false)];

    assert!(!field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok()); // must be of type object_array

    nested_fields = vec![field!("locations.address", field_types::OBJECT_ARRAY, false)];

    flattened_fields.clear();
    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());

    expected_json = r#"
        {
          ".flat": ["locations.address.city","locations.address.products","locations.address.street"],
          "company":{"name":"nike"},
          "employees":{"num":1200},
          "locations":[
                {"address":{"city":"Beaverton","products":["shoes","tshirts"],
                 "street":"One Bowerman Drive"},"country":"USA","pincode":100},
                {"address":{"city":"Thornhill","products":["sneakers","shoes"],"street":"175 Commerce Valley"},
                 "country":"Canada","pincode":200}
          ],
          "locations.address.city":["Beaverton","Thornhill"],
          "locations.address.products":["shoes","tshirts","sneakers","shoes"],
          "locations.address.street":["One Bowerman Drive","175 Commerce Valley"]
        }
    "#;

    // handle order of generation differences between compilers (due to iteration of unordered map)
    expected_flat_fields = doc[".flat"].sv();
    expected_flat_fields.sort();
    doc[".flat"] = json!(expected_flat_fields);
    assert_eq!(doc.dump(), parse(&expected_json).dump());

    // primitive inside nested object
    flattened_fields.clear();
    doc = parse(&json_str);
    nested_fields = vec![field!("company.name", field_types::STRING, false)];

    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());

    expected_json = r#"
        {
          ".flat": ["company.name"],
          "company":{"name":"nike"},
          "company.name":"nike",
          "employees":{"num":1200},
          "locations":[
                {"address":{"city":"Beaverton","products":["shoes","tshirts"],
                 "street":"One Bowerman Drive"},"country":"USA","pincode":100},
                {"address":{"city":"Thornhill","products":["sneakers","shoes"],"street":"175 Commerce Valley"},
                 "country":"Canada","pincode":200}
          ]
        }
    "#;

    assert_eq!(doc.dump(), parse(&expected_json).dump());
}

#[test]
fn TestNestedArrayField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut json_str = r#"{
        "company": {"name": "nike"},
        "employees": {
            "num": 1200,
            "detail": {
                "num_tags": 2,
                "tags": ["plumber", "electrician"]
            },
            "details": [{
                "num_tags": 2,
                "tags": ["plumber", "electrician"]
            }]
        },
        "locations": [
            { "pincode": 100, "country": "USA",
              "address": { "street": "One Bowerman Drive", "city": "Beaverton", "products": ["shoes", "tshirts"] }
            },
            { "pincode": 200, "country": "Canada",
              "address": { "street": "175 Commerce Valley", "city": "Thornhill", "products": ["sneakers", "shoes"] }
            }
        ]}
    "#;

    let mut nested_fields: Vec<F> = vec![field!("locations", field_types::OBJECT_ARRAY, false)];

    // array of objects
    let mut flattened_fields: Vec<ts_schema::Field> = vec![];
    let mut doc = parse(&json_str);
    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());
    assert_eq!(5 as usize, flattened_fields.size());

    for f in flattened_fields.iter() {
        assert!(f.is_array());
        assert!((f.nested_array != 0));
    }

    flattened_fields.clear();

    // test against whole object

    nested_fields = vec![field!("employees", field_types::OBJECT, false)];

    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());
    assert_eq!(5 as usize, flattened_fields.size());

    for f in flattened_fields.iter() {
        if f.name.starts_with("employees.details") {
            assert!((f.nested_array != 0));
        } else {
            assert!(!(f.nested_array != 0));
        }
    }

    // test against deep paths
    flattened_fields.clear();
    doc = parse(&json_str);
    nested_fields = vec![
        field!("employees.details.num_tags", field_types::INT32_ARRAY, false),
        field!("employees.details.tags", field_types::STRING_ARRAY, false),
        field!("employees.detail.tags", field_types::STRING_ARRAY, false),
    ];

    assert!(field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields).ok());
    assert_eq!(3 as usize, flattened_fields.size());

    flattened_fields.sort_by(|a, b| a.name.cmp(&b.name));

    assert_eq!("employees.detail.tags", flattened_fields[0].name);
    assert!(!(flattened_fields[0].nested_array != 0));

    assert_eq!("employees.details.num_tags", flattened_fields[1].name);
    assert!((flattened_fields[1].nested_array != 0));

    assert_eq!("employees.details.tags", flattened_fields[2].name);
    assert!((flattened_fields[2].nested_array != 0));
}

#[test]
fn FlattenJSONObjectHandleErrors() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut json_str = r#"{
        "company": {"name": "nike"},
        "employees": { "num": 1200 }
    }"#;

    let mut nested_fields: Vec<F> = vec![field!("locations", field_types::OBJECT_ARRAY, false)];
    let mut flattened_fields: Vec<ts_schema::Field> = vec![];

    let mut doc = parse(&json_str);
    let mut flatten_op =
        field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields);
    assert!(!flatten_op.ok());
    assert_eq!("Field `locations` not found.", flatten_op.error());

    nested_fields = vec![field!("company", field_types::INT32, false)];

    flattened_fields.clear();
    flatten_op = field::flatten_doc(&mut doc, &get_nested_map(&nested_fields), EMPTY, false, &mut flattened_fields);
    assert!(!flatten_op.ok());
    assert_eq!("Field `company` has an incorrect type.", flatten_op.error());
}

#[test]
fn FlattenStoredDoc() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut stored_doc = parse(
        r#"{
        "employees": { "num": 1200 },
        "foo": "bar",
        "details": [{"name": "foo", "year": 2000}]
    }"#,
    );

    let mut schema: Vec<ts_schema::Field> = vec![];
    schema.push(field!("employees.num", field_types::INT32, false).to_field());
    schema.push(field!("details.name", field_types::STRING_ARRAY, false).to_field());
    schema.push(field!("details.year", field_types::INT32_ARRAY, false).to_field());

    let mut flattened_fields: Vec<ts_schema::Field> = vec![];
    field::flatten_doc(&mut stored_doc, &schema, EMPTY, true, &mut flattened_fields);

    assert_eq!(3 as usize, stored_doc[".flat"].size());
    assert_eq!(7 as usize, stored_doc.size());

    assert_eq!(1, stored_doc.count("employees.num"));
    assert_eq!(1, stored_doc.count("details.name"));
    assert_eq!(1, stored_doc.count("details.year"));
}

#[test]
fn CompactNestedFields() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut stored_doc = parse(
        r#"{
      "company_name": "Acme Corp",
      "display_address": {
        "city": "LA",
        "street": "Lumbard St"
      },
      "id": "314",
      "location_addresses": [
        {
          "city": "Columbus",
          "street": "Yale St"
        },
        {
          "city": "Soda Springs",
          "street": "5th St"
        }
      ],
      "num_employees": 10,
      "primary_address": {
        "city": "Los Angeles",
        "street": "123 Lumbard St"
      }
    }"#,
    );

    let mut schema: Vec<ts_schema::Field> = vec![];
    schema.push(field!("location_addresses.city", field_types::STRING_ARRAY, true).to_field());
    schema.push(field!("location_addresses", field_types::OBJECT_ARRAY, true).to_field());
    schema.push(field!("primary_address", field_types::OBJECT, true).to_field());
    schema.push(field!("primary_address.city", field_types::STRING, true).to_field());
    schema.push(field!("location_addresses.street", field_types::STRING_ARRAY, true).to_field());
    schema.push(field!("primary_address.street", field_types::STRING, true).to_field());

    field::compact_nested_fields(&mut schema);
    assert_eq!(2 as usize, schema.size());
    assert_eq!(1, schema.count("primary_address"));
    assert_eq!(1, schema.count("location_addresses"));

    let mut flattened_fields: Vec<ts_schema::Field> = vec![];
    field::flatten_doc(&mut stored_doc, &schema, EMPTY, true, &mut flattened_fields);

    assert_eq!(2 as usize, stored_doc["location_addresses.city"].size());
    assert_eq!(2 as usize, stored_doc["location_addresses.street"].size());
}

#[test]
fn SearchOnFieldsOnWildcardSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut fields: Vec<F> = vec![field!(".*", field_types::AUTO, false, true)];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![
            Arg::from((0).clone()),
            Arg::from((field_types::AUTO).clone()),
            Arg::from((EMPTY).clone()),
            Arg::from((EMPTY).clone()),
            Arg::from((true).clone()),
        ],
    );
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = parse(
        r#"{
        "id": "0",
        "company": {"name": "Nike Inc."},
        "employees": {
            "num": 1200,
            "tags": ["senior plumber", "electrician"]
        },
        "locations": [
            { "pincode": 100, "country": "USA",
              "address": { "street": "One Bowerman Drive", "city": "Beaverton", "products": ["shoes", "tshirts"] }
            },
            { "pincode": 200, "country": "Canada",
              "address": { "street": "175 Commerce Valley", "city": "Thornhill", "products": ["sneakers", "shoes"] }
            }
        ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut create_res = add_op.get();
    assert_eq!(doc.dump(), create_res.dump());

    let mut results =
        search!(coll1, "electrician", ["employees"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    let mut highlight_doc = parse(
        r#"{
        "employees": {
          "num": {
            "matched_tokens": [],
            "snippet": "1200"
          },
          "tags": [
            {
              "matched_tokens": [],
              "snippet": "senior plumber"
            },
            {
              "matched_tokens": [
                "electrician"
              ],
              "snippet": "<mark>electrician</mark>"
            }
          ]
        }
      }"#,
    );

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());

    // search both simply nested and deeply nested array-of-objects
    results = search!(
        coll1,
        "electrician commerce",
        ["employees", "locations"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(doc, results["hits"][0]["document"]);

    highlight_doc = parse(
        r#"{
      "employees": {
        "num": {
          "matched_tokens": [],
          "snippet": "1200"
        },
        "tags": [
          {
            "matched_tokens": [],
            "snippet": "senior plumber"
          },
          {
            "matched_tokens": [
              "electrician"
            ],
            "snippet": "<mark>electrician</mark>"
          }
        ]
      },
      "locations": [
        {
          "address": {
            "city": {
              "matched_tokens": [],
              "snippet": "Beaverton"
            },
            "products": [
              {
                "matched_tokens": [],
                "snippet": "shoes"
              },
              {
                "matched_tokens": [],
                "snippet": "tshirts"
              }
            ],
            "street": {
              "matched_tokens": [],
              "snippet": "One Bowerman Drive"
            }
          },
          "country": {
            "matched_tokens": [],
            "snippet": "USA"
          },
          "pincode": {
            "matched_tokens": [],
            "snippet": "100"
          }
        },
        {
          "address": {
            "city": {
              "matched_tokens": [],
              "snippet": "Thornhill"
            },
            "products": [
              {
                "matched_tokens": [],
                "snippet": "sneakers"
              },
              {
                "matched_tokens": [],
                "snippet": "shoes"
              }
            ],
            "street": {
              "matched_tokens": [
                "Commerce"
              ],
              "snippet": "175 <mark>Commerce</mark> Valley"
            }
          },
          "country": {
            "matched_tokens": [],
            "snippet": "Canada"
          },
          "pincode": {
            "matched_tokens": [],
            "snippet": "200"
          }
        }
      ]
    }"#,
    );

    // ensure that flat fields are not returned in response
    assert_eq!(0, results["hits"][0].count(".flat"));
    assert_eq!(0, results["hits"][0].count("employees.tags"));

    // raw document in the store will not have the .flat meta key or actual flat fields
    let mut raw_doc = json!({});
    coll1.get_document_from_store(0, &mut raw_doc, true);
    assert_eq!(0, raw_doc.count(".flat"));
    assert_eq!(0, raw_doc.count("employees.tags"));
    assert_eq!(4 as usize, raw_doc.size());

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    // after update also the flat fields or meta should not be present on disk
    *cxx_at(&mut doc["employees"]["tags"], 0) = json!("senior plumber 2");
    let mut update_op = coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    raw_doc.clear();
    coll1.get_document_from_store(0, &mut raw_doc, true);
    assert_eq!(0, raw_doc.count(".flat"));
    assert_eq!(0, raw_doc.count("employees.tags"));
    assert_eq!(4 as usize, raw_doc.size());

    // search specific nested fields, only matching field is highlighted by default
    results = search!(
        coll1,
        "one shoe",
        ["locations.address.street", "employees.tags"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(doc, results["hits"][0]["document"]);

    highlight_doc = parse(
        r#"{
      "locations":[
        {
          "address":{
            "street":{
              "matched_tokens":[
                "One"
              ],
              "snippet":"<mark>One</mark> Bowerman Drive"
            }
          }
        },
        {
          "address":{
            "street":{
              "matched_tokens":[],
              "snippet":"175 Commerce Valley"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    // try to search nested fields that don't exist
    let mut res_op =
        search!(coll1, "one shoe", ["locations.address.str"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `locations.address.str` in the schema.", res_op.error());

    res_op =
        search!(coll1, "one shoe", ["locations.address.foo"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `locations.address.foo` in the schema.", res_op.error());

    res_op =
        search!(coll1, "one shoe", ["locations.foo.street"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `locations.foo.street` in the schema.", res_op.error());
}

#[test]
fn IncludeExcludeFieldsPruning() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut doc_str = r#"{
        "company": {"name": "Nike Inc."},
        "employees": {
            "num": 1200,
            "tags": ["senior plumber", "electrician"]
        },
        "employee": true,
        "locations": [
            { "pincode": 100, "country": "USA",
              "address": { "street": "One Bowerman Drive", "city": "Beaverton", "products": ["shoes", "tshirts"] }
            },
            { "pincode": 200, "country": "Canada",
              "address": { "street": "175 Commerce Valley", "city": "Thornhill", "products": ["sneakers", "shoes"] }
            }
        ],
        "one_obj_arr": [{"foo": "bar"}]
    }"#;

    let mut doc = parse(&doc_str);

    prune_doc!(doc, EMPTY, ["one_obj_arr.foo"]);
    assert_eq!(1, doc.count("one_obj_arr"));
    assert_eq!(1 as usize, doc["one_obj_arr"].size());

    // handle non-existing exclude field
    doc = parse(&doc_str);
    prune_doc!(doc, ["employees.num", "employees.tags"], ["foobar"]);
    assert_eq!(1 as usize, doc.size());
    assert_eq!(1, doc.count("employees"));
    assert_eq!(2 as usize, doc["employees"].size());

    // select a specific field within nested array object
    doc = parse(&doc_str);
    prune_doc!(doc, ["locations.address.city"], EMPTY);
    assert_eq!(r#"{"locations":[{"address":{"city":"Beaverton"}},{"address":{"city":"Thornhill"}}]}"#, doc.dump());

    // select 2 fields within nested array object
    doc = parse(&doc_str);
    prune_doc!(doc, ["locations.address.city", "locations.address.products"], EMPTY);
    assert_eq!(
        r#"{"locations":[{"address":{"city":"Beaverton","products":["shoes","tshirts"]}},{"address":{"city":"Thornhill","products":["sneakers","shoes"]}}]}"#,
        doc.dump()
    );

    // exclusion takes preference
    doc = parse(&doc_str);
    prune_doc!(doc, ["locations.address.city"], ["locations.address.city"]);
    assert_eq!(r#"{"locations":[{},{}]}"#, doc.dump());

    // include object, exclude sub-fields
    doc = parse(&doc_str);
    prune_doc!(doc, ["locations.address.city", "locations.address.products"], ["locations.address.city"]);
    assert_eq!(
        r#"{"locations":[{"address":{"products":["shoes","tshirts"]}},{"address":{"products":["sneakers","shoes"]}}]}"#,
        doc.dump()
    );
}

#[test]
fn ShouldNotPruneEmptyFields() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut doc_str = r#"{
        "name": "Foo",
        "obj": {},
        "obj_arr": [{}],
        "price": {
            "per_unit": {},
            "items": [{}]
        }
    }"#;

    let mut doc = parse(&doc_str);
    let mut expected_doc = doc.clone();
    prune_doc!(doc, EMPTY, EMPTY);
    assert_eq!(expected_doc.dump(), doc.dump());
}

#[test]
fn IncludeFieldsSearch() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "name", "type": "object" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "name": {"first": "John", "last": "Smith"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        ["name.first"],
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(1 as usize, results["hits"][0]["document"].size());
    assert_eq!(1, results["hits"][0]["document"].count("name"));
    assert_eq!(1 as usize, results["hits"][0]["document"]["name"].size());
}

#[test]
fn HighlightNestedFieldFully() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut fields: Vec<F> = vec![field!(".*", field_types::AUTO, false, true)];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![
            Arg::from((0).clone()),
            Arg::from((field_types::AUTO).clone()),
            Arg::from((EMPTY).clone()),
            Arg::from((EMPTY).clone()),
            Arg::from((true).clone()),
        ],
    );
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = parse(
        r#"{
        "company_names": ["Space Corp. LLC", "Drive One Inc."],
        "company": {"names": ["Space Corp. LLC", "Drive One Inc."]},
        "locations": [
            { "pincode": 100, "country": "USA",
              "address": { "street": "One Bowerman Drive", "city": "Beaverton", "products": ["shoes", "tshirts"] }
            },
            { "pincode": 200, "country": "Canada",
              "address": { "street": "175 Commerce Drive", "city": "Thornhill", "products": ["sneakers", "shoes"] }
            }
        ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(
        coll1,
        "One",
        ["locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "locations.address"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    let mut highlight_doc = parse(
        r#"{
      "locations":[
        {
          "address":{
            "city":{
              "matched_tokens":[

              ],
              "snippet":"Beaverton",
              "value":"Beaverton"
            },
            "products":[
              {
                "matched_tokens":[

                ],
                "snippet":"shoes",
                "value":"shoes"
              },
              {
                "matched_tokens":[

                ],
                "snippet":"tshirts",
                "value":"tshirts"
              }
            ],
            "street":{
              "matched_tokens":[
                "One"
              ],
              "snippet":"<mark>One</mark> Bowerman Drive",
              "value":"<mark>One</mark> Bowerman Drive"
            }
          }
        },
        {
          "address":{
            "city":{
              "matched_tokens":[

              ],
              "snippet":"Thornhill",
              "value":"Thornhill"
            },
            "products":[
              {
                "matched_tokens":[

                ],
                "snippet":"sneakers",
                "value":"sneakers"
              },
              {
                "matched_tokens":[

                ],
                "snippet":"shoes",
                "value":"shoes"
              }
            ],
            "street":{
              "matched_tokens":[

              ],
              "snippet":"175 Commerce Drive",
              "value":"175 Commerce Drive"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    // repeating token

    results = search!(
        coll1,
        "drive",
        ["locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "locations.address"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    highlight_doc = parse(
        r#"{
      "locations":[
        {
          "address":{
            "city":{
              "matched_tokens":[

              ],
              "snippet":"Beaverton",
              "value":"Beaverton"
            },
            "products":[
              {
                "matched_tokens":[

                ],
                "snippet":"shoes",
                "value":"shoes"
              },
              {
                "matched_tokens":[

                ],
                "snippet":"tshirts",
                "value":"tshirts"
              }
            ],
            "street":{
              "matched_tokens":[
                "Drive"
              ],
              "snippet":"One Bowerman <mark>Drive</mark>",
              "value":"One Bowerman <mark>Drive</mark>"
            }
          }
        },
        {
          "address":{
            "city":{
              "matched_tokens":[

              ],
              "snippet":"Thornhill",
              "value":"Thornhill"
            },
            "products":[
              {
                "matched_tokens":[

                ],
                "snippet":"sneakers",
                "value":"sneakers"
              },
              {
                "matched_tokens":[

                ],
                "snippet":"shoes",
                "value":"shoes"
              }
            ],
            "street":{
              "matched_tokens":[
                "Drive"
              ],
              "snippet":"175 Commerce <mark>Drive</mark>",
              "value":"175 Commerce <mark>Drive</mark>"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    // nested array of array, highlighting parent of searched nested field
    results = search!(
        coll1,
        "shoes",
        ["locations.address.products"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "locations.address",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "locations.address"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    highlight_doc = parse(
        r#"{
      "locations":[
        {
          "address":{
            "city":{
              "matched_tokens":[

              ],
              "snippet":"Beaverton",
              "value":"Beaverton"
            },
            "products":[
              {
                "matched_tokens":[
                  "shoes"
                ],
                "snippet":"<mark>shoes</mark>",
                "value":"<mark>shoes</mark>"
              },
              {
                "matched_tokens":[

                ],
                "snippet":"tshirts",
                "value":"tshirts"
              }
            ],
            "street":{
              "matched_tokens":[

              ],
              "snippet":"One Bowerman Drive",
              "value":"One Bowerman Drive"
            }
          }
        },
        {
          "address":{
            "city":{
              "matched_tokens":[

              ],
              "snippet":"Thornhill",
              "value":"Thornhill"
            },
            "products":[
              {
                "matched_tokens":[

                ],
                "snippet":"sneakers",
                "value":"sneakers"
              },
              {
                "matched_tokens":[
                  "shoes"
                ],
                "snippet":"<mark>shoes</mark>",
                "value":"<mark>shoes</mark>"
              }
            ],
            "street":{
              "matched_tokens":[

              ],
              "snippet":"175 Commerce Drive",
              "value":"175 Commerce Drive"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());

    // full highlighting only one of the 3 highlight fields
    results = search!(
        coll1,
        "drive",
        ["company.names", "company_names", "locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "locations.address",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "company.names,company_names,locations.address"
    )
    .get();

    highlight_doc = parse(
        r#"{
      "company": {
        "names": [
          {
            "matched_tokens": [],
            "snippet": "Space Corp. LLC"
          },
          {
            "matched_tokens": [
              "Drive"
            ],
            "snippet": "<mark>Drive</mark> One Inc."
          }
        ]
      },
      "company_names": [
        {
          "matched_tokens": [],
          "snippet": "Space Corp. LLC"
        },
        {
          "matched_tokens": [
            "Drive"
          ],
          "snippet": "<mark>Drive</mark> One Inc."
        }
      ],
      "locations": [
        {
          "address": {
            "city": {
              "matched_tokens": [],
              "snippet": "Beaverton",
              "value": "Beaverton"
            },
            "products": [
              {
                "matched_tokens": [],
                "snippet": "shoes",
                "value": "shoes"
              },
              {
                "matched_tokens": [],
                "snippet": "tshirts",
                "value": "tshirts"
              }
            ],
            "street": {
              "matched_tokens": [
                "Drive"
              ],
              "snippet": "One Bowerman <mark>Drive</mark>",
              "value": "One Bowerman <mark>Drive</mark>"
            }
          }
        },
        {
          "address": {
            "city": {
              "matched_tokens": [],
              "snippet": "Thornhill",
              "value": "Thornhill"
            },
            "products": [
              {
                "matched_tokens": [],
                "snippet": "sneakers",
                "value": "sneakers"
              },
              {
                "matched_tokens": [],
                "snippet": "shoes",
                "value": "shoes"
              }
            ],
            "street": {
              "matched_tokens": [
                "Drive"
              ],
              "snippet": "175 Commerce <mark>Drive</mark>",
              "value": "175 Commerce <mark>Drive</mark>"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());

    // if highlight fields not provided, only matching sub-fields should appear in highlight

    results = search!(
        coll1,
        "space",
        ["company.names", "company_names", "locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    highlight_doc = parse(
        r#"{
      "company":{
        "names":[
          {
            "matched_tokens":[
              "Space"
            ],
            "snippet":"<mark>Space</mark> Corp. LLC"
          },
          {
            "matched_tokens":[],
            "snippet":"Drive One Inc."
          }
        ]
      },
      "company_names":[
        {
          "matched_tokens":[
            "Space"
          ],
          "snippet":"<mark>Space</mark> Corp. LLC"
        },
        {
          "matched_tokens":[],
          "snippet":"Drive One Inc."
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());

    // only a single highlight full field provided

    results = search!(
        coll1,
        "space",
        ["company.names", "company_names", "locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "company.names"
    )
    .get();

    highlight_doc = parse(
        r#"{
      "company": {
        "names": [
          {
            "matched_tokens": [
              "Space"
            ],
            "snippet": "<mark>Space</mark> Corp. LLC",
            "value": "<mark>Space</mark> Corp. LLC"
          },
          {
            "matched_tokens": [],
            "snippet": "Drive One Inc.",
            "value": "Drive One Inc."
          }
        ]
      },
      "company_names": [
        {
          "matched_tokens": [
            "Space"
          ],
          "snippet": "<mark>Space</mark> Corp. LLC"
        },
        {
          "matched_tokens": [],
          "snippet": "Drive One Inc."
        }
      ]
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());

    // try to highlight `id` field
    results = search!(
        coll1,
        "shoes",
        ["locations.address.products"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "id",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "id"
    )
    .get();

    assert!(results["hits"][0]["highlight"].empty());
}

#[test]
fn FieldsWithExplicitSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object", "optional": false },
          {"name": "company.name", "type": "string", "optional": false, "facet": true },
          {"name": "locations", "type": "object[]", "optional": false }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut coll_summary = coll1.get_summary_json();
    assert_eq!(1, coll_summary.count("enable_nested_fields"));

    for f in coll_summary["fields"].iter() {
        assert_eq!(0, f.count(fields::nested));
        assert_eq!(0, f.count(fields::nested_array));
    }

    let mut doc = parse(
        r#"{
        "company_names": ["Quick brown fox jumped.", "The red fox was not fast."],
        "details": {
            "description": "Quick set, go.",
            "names": ["Quick brown fox jumped.", "The red fox was not fast."]
        },
        "company": {"name": "Quick and easy fix."},
        "locations": [
            {
                "address": { "street": "Brown Shade Avenue" }
            },
            {
                "address": { "street": "Graywolf Lane" }
            }
        ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert!(coll1.get_schema()["company.name"].facet);
    assert!(!coll1.get_schema()["company.name"].optional);

    // search both simply nested and deeply nested array-of-objects
    let mut results = search!(
        coll1,
        "brown fox",
        ["details", "locations"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    let mut snippet_doc = parse(
        r#"{
      "details": {
        "description": {
          "matched_tokens": [],
          "snippet": "Quick set, go."
        },
        "names": [
          {
            "matched_tokens": [
              "brown",
              "fox"
            ],
            "snippet": "Quick <mark>brown</mark> <mark>fox</mark> jumped."
          },
          {
            "matched_tokens": [
              "fox"
            ],
            "snippet": "The red <mark>fox</mark> was not fast."
          }
        ]
      },
      "locations": [
        {
          "address": {
            "street": {
              "matched_tokens": [
                "Brown"
              ],
              "snippet": "<mark>Brown</mark> Shade Avenue"
            }
          }
        },
        {
          "address": {
            "street": {
              "matched_tokens": [],
              "snippet": "Graywolf Lane"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(snippet_doc.dump(), results["hits"][0]["highlight"].dump());

    results = search!(
        coll1,
        "fix",
        ["company.name"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    // explicit nested array field (locations.address.street)
    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object", "optional": false },
          {"name": "company.name", "type": "string", "optional": false },
          {"name": "locations.address.street", "type": "string[]", "optional": false }
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    add_op = coll2.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(
        coll2,
        "brown",
        ["locations.address.street"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    snippet_doc = parse(
        r#"{
      "locations": [
        {
          "address": {
            "street": {
              "matched_tokens": [
                "Brown"
              ],
              "snippet": "<mark>Brown</mark> Shade Avenue"
            }
          }
        },
        {
          "address": {
            "street": {
              "matched_tokens": [],
              "snippet": "Graywolf Lane"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(snippet_doc.dump(), results["hits"][0]["highlight"].dump());

    // explicit partial array object field in the schema
    schema = parse(
        r#"{
        "name": "coll3",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object", "optional": false },
          {"name": "company.name", "type": "string", "optional": false },
          {"name": "locations.address", "type": "object[]", "optional": false }
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll3 = op.get();

    add_op = coll3.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(
        coll3,
        "brown",
        ["locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    snippet_doc = parse(
        r#"{
      "locations": [
        {
          "address": {
            "street": {
              "matched_tokens": [
                "Brown"
              ],
              "snippet": "<mark>Brown</mark> Shade Avenue"
            }
          }
        },
        {
          "address": {
            "street": {
              "matched_tokens": [],
              "snippet": "Graywolf Lane"
            }
          }
        }
      ]
    }"#,
    );

    assert_eq!(snippet_doc.dump(), results["hits"][0]["highlight"].dump());

    // non-optional object field validation (details)
    let mut doc2 = parse(
        r#"{
        "company_names": ["Quick brown fox jumped.", "The red fox was not fast."],
        "company": {"name": "Quick and easy fix."},
        "locations": [
            {
                "address": { "street": "Foo bar street" }
            }
        ]
    }"#,
    );

    add_op = coll3.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `details` not found.", add_op.error());

    // check fields and their properties
    let mut coll_fields = coll1.get_fields();
    assert_eq!(6 as usize, coll_fields.size());

    for i in 0..coll_fields.size() {
        let mut coll_field = coll_fields[i].clone();
        if i <= 2 {
            // original 3 explicit fields will be non-optional, but the sub-properties will be optional
            assert!(!coll_field.optional);
        } else {
            assert!(coll_field.optional);
        }
    }

    // deleting doc from coll1 and try querying again
    coll1.remove("0");
    results = search!(
        coll1,
        "brown",
        ["locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();
    assert_eq!(0, results["found"].i());

    // use remove_if_found API
    coll2.remove_if_found(0);
    results = search!(
        coll2,
        "brown",
        ["locations.address"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn ExplicitSchemaOptionalFieldValidation() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object", "optional": true },
          {"name": "company.name", "type": "string", "optional": true },
          {"name": "locations", "type": "object[]", "optional": true },
          {"name": "blocks.text.description", "type": "string[]", "optional": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    // when a nested field is null it should be allowed
    let mut doc1 = parse(
        r#"{
        "company": {"name": null}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // check the same with nested array type

    doc1 = parse(
        r#"{
        "blocks": {"text": [{"description": null}]}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // no optional field is present and that should be allowed
    doc1 = parse(
        r#"{
        "foo": "bar"
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // some parts of an optional field is present in a subsequent doc indexed
    let mut doc2 = parse(
        r#"{
        "details": {"name": "foo"}
    }"#,
    );
    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc3 = parse(
        r#"{
        "details": {"age": 30}
    }"#,
    );
    add_op = coll1.add_with(doc3.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // check fields and their properties
    let mut coll_fields = coll1.get_fields();
    assert_eq!(6 as usize, coll_fields.size());
    for coll_field in coll_fields.iter() {
        assert!(coll_field.optional);
    }
}

#[test]
fn ExplicitSchemaForNestedArrayTypeValidation() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "blocks.text", "type": "object[]"},
            {"name": "blocks.text.description", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "blocks": {"text": [{"description": "Hello world."}]}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    assert!(!add_op.ok());
    assert_eq!(
        "Field `blocks.text.description` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );
}

#[test]
fn NestedStringArrayHighlight() {
    let env = Env::new();
    let sort_fields: Vec<SortBy> = vec![];
    let schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "passages", "type": "object[]"},
            {"name": "passages.text", "type": "string[]"}
        ]
    }"#,
    );
    let op = env.create_collection_json(schema);
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();
    let doc_str = String::from(
        r#"{"passages": [{"text": "In January 1880, two of Tesla's uncles put together enough money to help him "#,
    ) + "leave Gospić for Prague, where he was to study. He arrived too late to enroll at Charles-Ferdinand "
        + "University; he had never studied Greek, a required subject; and he was illiterate in Czech, another "
        + "required subject. Tesla did, however, attend lectures in philosophy at the university as an auditor "
        + "but he did not receive grades for the courses."
        + r#""}]}"#;
    let doc1 = parse(&doc_str);
    coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    let results = search!(
        coll1,
        "grades",
        ["passages.text"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();
    assert_eq!(1, results["found"].i());
    assert_eq!(
        "he did not receive <mark>grades</mark> for the courses.",
        results["hits"][0]["highlight"]["passages"][0]["text"]["snippet"].s()
    );
}

#[test]
fn OptionalNestedOptionalOjectArrStringField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "enable_nested_fields": true,
            "fields": [
              {"facet":true,"name":"data","optional":false,"type":"object"},
              {"facet":false,"name":"data.locations.stateShort","optional":true,"type":"string[]"}
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
          "data": {
            "locations": [
              {
                "stateShort": null
              }
            ]
          }
        }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc1 = parse(
        r#"{
          "data": {
            "locations": [
              {
                "stateShort": null
              },
              {
                "stateShort": "NY"
              }
            ]
          }
        }"#,
    );

    coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    let mut results = search!(
        coll1,
        "ny",
        ["data.locations.stateShort"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(1, results["found"].i());
}

#[test]
fn OptionalNestedNonOptionalOjectArrStringField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "enable_nested_fields": true,
            "fields": [
              {"facet":true,"name":"data","type":"object"},
              {"facet":false,"name":"data.locations.stateShort","type":"string[]"}
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
          "data": {
            "locations": [
              {
                "stateShort": null
              }
            ]
          }
        }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `data.locations.stateShort` has been declared in the schema, but is not found in the document.",
        add_op.error()
    );

    doc1 = parse(
        r#"{
          "data": {
            "locations": [
              {
                "stateShort": null
              },
              {
                "stateShort": "NY"
              }
            ]
          }
        }"#,
    );

    coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    let mut results = search!(
        coll1,
        "ny",
        ["data.locations.stateShort"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(1, results["found"].i());
}

#[test]
fn RequiredNonIndexNestedField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "enable_nested_fields": true,
            "fields": [
              {"name":"pricing", "type":"object"},
              {"name":"pricing.maxPrice", "type":"int32", "index": false, "optional": false}
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
          "pricing": {
            "maxPrice": 16500
          }
        }"#,
    );
    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn UnindexedNestedFieldShouldNotClutterSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "block", "type": "object", "optional": true, "index": false}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "block": {"text": "Hello world."}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // child fields should not become part of schema
    assert_eq!(1 as usize, coll1.get_fields().size());
}

#[test]
fn UnindexedNonOptionalFieldShouldBeAllowed() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "block", "type": "object", "index": false}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "block": {"text": "Hello world."}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // child fields should not become part of schema
    assert_eq!(1 as usize, coll1.get_fields().size());
}

#[test]
fn SortByNestedField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object", "optional": false },
          {"name": "company.num_employees", "type": "int32", "optional": false }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "details": {"count": 1000},
        "company": {"num_employees": 2000}
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "details": {"count": 2000},
        "company": {"num_employees": 1000}
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("details.count", "ASC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    sort_fields = vec![sort_by("company.num_employees", "ASC")];
    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // with auto schema
    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    assert!(coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll2.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    sort_fields = vec![sort_by("details.count", "ASC")];

    results = search!(
        coll2,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    sort_fields = vec![sort_by("company.num_employees", "ASC")];
    results = search!(
        coll2,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
}

#[test]
fn OnlyExplcitSchemaFieldMustBeIndexedInADoc() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "company.num_employees", "type": "int32", "optional": false },
          {"name": "company.founded", "type": "int32", "optional": false }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "company": {"num_employees": 2000, "founded": 1976, "year": 2000}
    }"#,
    );

    let mut create_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(create_op.ok(), "{}", create_op.error());
    let mut fs = coll1.get_fields();
    assert_eq!(2 as usize, coll1.get_fields().size());
}

#[test]
fn VerifyDisableOfNestedFields() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "company": {"num_employees": 2000, "founded": 1976, "year": 2000},
        "company_num_employees": 2000,
        "company_founded": 1976
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    let mut fs = coll1.get_fields();
    assert_eq!(3 as usize, coll1.get_fields().size());

    // explicit schema
    schema = parse(
        r#"{
        "name": "coll2",
        "fields": [
          {"name": "company_num_employees", "type": "int32"},
          {"name": "company_founded", "type": "int32"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    assert!(coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    fs = coll2.get_fields();
    assert_eq!(2 as usize, coll2.get_fields().size());
}

#[test]
fn ExplicitDotSeparatedFieldsShouldHavePrecendence() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "company": {"num_employees": 1000, "ids": [1,2]},
        "details": [{"name": "bar"}],
        "company.num_employees": 2000,
        "company.ids": [10],
        "details.name": "foo"
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    let mut fs = coll1.get_fields();
    assert_eq!(6 as usize, coll1.get_fields().size());

    // simple nested object
    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "company.num_employees: 2000",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(1, results["found"].i());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "company.num_employees: 1000",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(0, results["found"].i());

    // nested array object
    results =
        search!(coll1, "foo", ["details.name"], "", EMPTY, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true])
            .get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll1, "bar", ["details.name"], "", EMPTY, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true])
            .get();
    assert_eq!(0, results["found"].i());

    // nested simple array
    results = search!(
        coll1,
        "*",
        EMPTY,
        "company.ids: 10",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll1, "*", EMPTY, "company.ids: 1", EMPTY, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true])
            .get();
    assert_eq!(0, results["found"].i());

    // WITH EXPLICIT SCHEMA

    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": "company.num_employees", "type": "int32"},
          {"name": "company.ids", "type": "int32[]"},
          {"name": "details.name", "type": "string[]"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    let mut doc2 = parse(
        r#"{
        "company": {"num_employees": 1000, "ids": [1,2]},
        "details": [{"name": "bar"}],
        "company.num_employees": 2000,
        "company.ids": [10],
        "details.name": ["foo"]
    }"#,
    );

    assert!(coll2.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // simple nested object
    results = search!(
        coll2,
        "*",
        EMPTY,
        "company.num_employees: 2000",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(1, results["found"].i());

    results = search!(
        coll2,
        "*",
        EMPTY,
        "company.num_employees: 1000",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(0, results["found"].i());

    // nested array object
    results =
        search!(coll2, "foo", ["details.name"], "", EMPTY, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true])
            .get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll2, "bar", ["details.name"], "", EMPTY, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true])
            .get();
    assert_eq!(0, results["found"].i());

    // nested simple array
    results = search!(
        coll2,
        "*",
        EMPTY,
        "company.ids: 10",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    )
    .get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll2, "*", EMPTY, "company.ids: 1", EMPTY, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true])
            .get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn NestedFieldWithExplicitWeight() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "company": {"num_employees": 2000, "founded": 1976},
        "studies": [{"name": "College 1", "location": "USA"}]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(
        coll1,
        "college",
        ["studies"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "category",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1]
    )
    .get();
    assert_eq!(1, results["found"].i());
}

#[test]
fn ObjectArrayAllowEmpty() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "addresses", "type": "object[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "addresses": []
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    doc1 = parse(
        r#"{
        "addresses": [{"street": "foobar"}]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    doc1 = parse(
        r#"{
        "addresses": []
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
}

#[test]
fn NestedFieldWithGeopointArray() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "addresses.geoPoint", "type": "geopoint[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "addresses": [{"geoPoint": [1.91, 23.5]}, {"geoPoint": [12.91, 23.5]}]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll1, "*", EMPTY, "addresses.geoPoint: (12.911, 23.5, 1 mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();
    assert_eq!(1, results["found"].i());

    // with nested geopoint array

    let mut doc2 = parse(
        r#"{
        "addresses": [{"geoPoint": [[1.91, 23.5]]}, {"geoPoint": [[1.91, 23.5], [1.95, 24.5]]}]
    }"#,
    );

    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2, results["found"].i());

    // simply nested geopoint array

    let mut doc3 = parse(
        r#"{
        "addresses": {"geoPoint": [[1.91, 23.5]]}
    }"#,
    );

    assert!(coll1.add_with(doc3.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(3, results["found"].i());

    // simply nested geopoint
    // this technically cannot be allowed but it's really tricky to detect so we allow
    let mut doc4 = parse(
        r#"{
        "addresses": {"geoPoint": [1.91, 23.5]}
    }"#,
    );

    let mut simple_geopoint_op = coll1.add_with(doc4.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(simple_geopoint_op.ok(), "{}", simple_geopoint_op.error());

    // data validation
    let mut bad_doc = parse(
        r#"{
        "addresses": [{"geoPoint": [1.91, "x"]}]
    }"#,
    );

    let mut create_op = coll1.add_with(bad_doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!create_op.ok());
    assert_eq!("Field `addresses.geoPoint` has an incorrect type.", create_op.error());

    bad_doc = parse(
        r#"{
        "addresses": [{"geoPoint": [[1.91, "x"]]}]
    }"#,
    );

    create_op = coll1.add_with(bad_doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!create_op.ok());
    assert_eq!("Field `addresses.geoPoint` must be an array of geopoint.", create_op.error());
}

#[test]
fn ObjectArrayWithGeopoint() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "addresses", "type": "object[]"},
            {"name": "addresses.geoPoint", "type": "geopoint[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(r#"{"addresses": [{"geoPoint": [19.07283, 72.88261]}] }"#);
    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "*", EMPTY, "addresses.geoPoint: (19.07, 72.882, 1 mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();
    assert_eq!(1, results["found"]);

    let mut remove_op = coll1.remove("0");
    assert!(remove_op.ok(), "{}", remove_op.error());

    results =
        search!(coll1, "*", EMPTY, "addresses.geoPoint: (19.07, 72.882, 1 mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();
    assert_eq!(0, results["found"]);
}

#[test]
fn NestedFieldWithGeopoint() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "enable_nested_fields": true,
            "fields": [
              {"name": "address.geoPoint", "type": "geopoint"}
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(r#"{"address": {"geoPoint": [19.07283, 72.88261]}}"#);
    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll1, "*", EMPTY, "address.geoPoint: (19.07, 72.882, 1 mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();
    assert_eq!(1, results["found"].i());

    // data validation
    //with integer values
    doc1 = parse(r#"{"address": {"geoPoint": [19, 72.88261]}}"#);
    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc1 = parse(r#"{"address": {"geoPoint": [19.12, 72]}}"#);
    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc1 = parse(r#"{"address": {"geoPoint": [19, 72]}}"#);
    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut bad_doc = parse(
        r#"{
        "address": {"geoPoint": [1.91, "x"]}
    }"#,
    );

    let mut create_op = coll1.add_with(bad_doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!create_op.ok());
    assert_eq!("Field `address.geoPoint` has an incorrect type.", create_op.error());

    bad_doc = parse(
        r#"{
        "address": {"geoPoint": [[1.91, "x"]]}
    }"#,
    );

    create_op = coll1.add_with(bad_doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!create_op.ok());
    assert_eq!("Field `address.geoPoint` must be a 2 element array: [lat, lng].", create_op.error());

    // with nested array field
    bad_doc = parse(
        r#"{
        "address": [
            {"geoPoint": [1.91, 2.56]},
            {"geoPoint": [2.91, 3.56]}
        ]
    }"#,
    );

    create_op = coll1.add_with(bad_doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!create_op.ok());
    assert_eq!(
        "Field `address.geoPoint` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        create_op.error()
    );
}

#[test]
fn NestedFieldWithParentAndChildSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "addresses.street", "type": "string[]"},
          {"name": "addresses", "type": "object[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    // only parent field should be present
    assert_eq!(1 as usize, coll1.get_nested_fields().size());
    assert_eq!(1, coll1.get_nested_fields().count("addresses"));

    // with children after object field
    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": "addresses", "type": "object[]"},
          {"name": "addresses.street", "type": "string[]"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();
    assert_eq!(1 as usize, coll2.get_nested_fields().size());
    assert_eq!(1, coll2.get_nested_fields().count("addresses"));

    // only object in schema
    schema = parse(
        r#"{
        "name": "coll3",
        "enable_nested_fields": true,
        "fields": [
          {"name": "addresses", "type": "object[]"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll3 = op.get();

    let mut doc1 = parse(r#"{"addresses": [{"street": "foobar"}]}"#);
    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    assert_eq!(1 as usize, coll3.get_nested_fields().size());
    assert_eq!(1, coll3.get_nested_fields().count("addresses"));
}

#[test]
fn GroupByOnNestedFieldsWithWildcardSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut fields: Vec<F> = vec![
        field!(".*", field_types::AUTO, false, true),
        field!("education.name", field_types::STRING_ARRAY, true, true),
        field!("employee.num", field_types::INT32, true, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![
            Arg::from((0).clone()),
            Arg::from((field_types::AUTO).clone()),
            Arg::from((EMPTY).clone()),
            Arg::from((EMPTY).clone()),
            Arg::from((true).clone()),
        ],
    );
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "employee": {"num": 5000},
        "education": [
            {"name": "X High School", "type": "school"},
            {"name": "Y University", "type": "undergraduate"}
        ]
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "employee": {"num": 1000},
        "education": [
            {"name": "X High School", "type": "school"},
            {"name": "Z University", "type": "undergraduate"}
        ]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // group on a field inside array of objects
    let mut results = search!(
        coll1,
        "school",
        ["education"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["education.name"],
        2
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["grouped_hits"].size());

    assert_eq!(1 as usize, results["grouped_hits"][0]["group_key"].size());
    assert_eq!(2 as usize, results["grouped_hits"][0]["group_key"][0].size());
    assert_eq!("X High School", results["grouped_hits"][0]["group_key"][0][0].s());
    assert_eq!("Z University", results["grouped_hits"][0]["group_key"][0][1].s());
    assert_eq!(1 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!("1", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["grouped_hits"][1]["group_key"].size());
    assert_eq!(2 as usize, results["grouped_hits"][1]["group_key"][0].size());
    assert_eq!("X High School", results["grouped_hits"][1]["group_key"][0][0].s());
    assert_eq!("Y University", results["grouped_hits"][1]["group_key"][0][1].s());
    assert_eq!(1 as usize, results["grouped_hits"][1]["hits"].size());
    assert_eq!("0", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    // group on plain nested field
    results = search!(
        coll1,
        "school",
        ["education"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["employee.num"],
        2
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["grouped_hits"].size());

    assert_eq!(1 as usize, results["grouped_hits"][0]["group_key"].size());
    assert_eq!(1 as usize, results["grouped_hits"][0]["group_key"][0].size());
    assert_eq!(1000, results["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(1 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!("1", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["grouped_hits"][1]["group_key"].size());
    assert_eq!(1 as usize, results["grouped_hits"][1]["group_key"][0].size());
    assert_eq!(5000, results["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(1 as usize, results["grouped_hits"][1]["hits"].size());
    assert_eq!("0", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());
}

#[test]
fn WildcardWithExplicitSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"},
          {"name": "company.id", "type": "int32"},
          {"name": "studies.year", "type": "int32[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "company": {"id": 1000, "name": "Foo"},
        "studies": [{"name": "College 1", "year": 1997}]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results =
        search!(coll1, "*", EMPTY, "company.id: 1000", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "*", EMPTY, "studies.year: 1997", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
}

#[test]
fn DynamicFieldWithExplicitSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "spec", "type": "object"},
          {"name": "spec\\..*\\.value", "type": "float"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "spec": {"number": {"value": 100}}
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut field_vec = coll1.get_fields();
    assert_eq!(3 as usize, field_vec.size());
    assert_eq!(field_types::FLOAT, field_vec[2].type_);

    // with only explicit nested dynamic type
    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"},
          {"name": "spec\\..*\\.value", "type": "float"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();
    assert!(coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    field_vec = coll2.get_fields();
    assert_eq!(4 as usize, field_vec.size());
    assert_eq!(field_types::FLOAT, field_vec[3].type_);
}

#[test]
fn UpdateOfNestFields() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name":"name", "type": "string", "index": false, "optional": true},
          {"name":"brand","type":"object","optional":true},
          {"name":"brand.id","type":"int32","sort":false},
          {"name":"brand.name","type":"string","index":false,"sort":false,"optional":true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "b4db5f0456a93320428365f92c2a54ce15df2d0a",
        "product_id": 63992305,
        "name": "Chips",
        "link": "http://wicked-uncle.biz",
        "meta": {
            "valid": true
        },
        "brand": {
            "id": 34002,
            "name": "Hodkiewicz - Rempel"
        }
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // action=update - `name` changed
    let mut doc_update = parse(
        r#"{
        "id": "b4db5f0456a93320428365f92c2a54ce15df2d0a",
        "brand": {
            "name": "Rempel"
        }
    }"#,
    );

    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(6 as usize, results["hits"][0]["document"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["brand"].size());
    assert_eq!("Rempel", results["hits"][0]["document"]["brand"]["name"].s());

    // action=emplace
    doc_update = parse(
        r#"{
        "id": "b4db5f0456a93320428365f92c2a54ce15df2d0a",
        "brand": {
            "name": "The Rempel"
        }
    }"#,
    );

    assert!(coll1.add_with(doc_update.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(6 as usize, results["hits"][0]["document"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["brand"].size());
    assert_eq!("The Rempel", results["hits"][0]["document"]["brand"]["name"].s());

    // action=upsert requires the full document
    doc_update = parse(
        r#"{
        "id": "b4db5f0456a93320428365f92c2a54ce15df2d0a",
        "brand": {
            "name": "Xomel"
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `brand.id` has been declared in the schema, but is not found in the document.", add_op.error());

    doc_update = parse(
        r#"{
        "id": "b4db5f0456a93320428365f92c2a54ce15df2d0a",
        "name": "Chips",
        "brand": {
            "id": 34002,
            "name": "Xomel"
        }
    }"#,
    );

    add_op = coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["brand"].size());
    assert_eq!("Xomel", results["hits"][0]["document"]["brand"]["name"].s());

    // upsert with brand.name missing is allowed because it's optional
    doc_update = parse(
        r#"{
        "id": "b4db5f0456a93320428365f92c2a54ce15df2d0a",
        "name": "Potato Chips",
        "brand": {
            "id": 34002
        }
    }"#,
    );

    add_op = coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());
    assert_eq!(1 as usize, results["hits"][0]["document"]["brand"].size());
    assert_eq!(34002, results["hits"][0]["document"]["brand"]["id"].i());
}

#[test]
fn UpdateOfNestFieldsWithWildcardSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "company": {"num_employees": 2000, "founded": 1976},
        "studies": [{"name": "College 1"}]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut doc_update = parse(
        r#"{
        "id": "0",
        "company": {"num_employees": 2000, "founded": 1976, "year": 2000},
        "studies": [{"name": "College Alpha", "year": 1967},{"name": "College Beta", "year": 1978}]
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results =
        search!(coll1, "*", EMPTY, "company.year: 2000", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "*", EMPTY, "studies.year: 1967", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "*", EMPTY, "studies.year: 1978", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "alpha", ["studies.name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "beta", ["studies.name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "*", EMPTY, "company.founded: 1976", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // try removing fields via upsert, dropping "company.year"
    doc_update = parse(
        r#"{
        "id": "0",
        "company": {"num_employees": 4000, "founded": 1976},
        "studies": [{"name": "College Alpha"}]
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "*", EMPTY, "company.year: 2000", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "studies.year: 1967", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "studies.year: 1978", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "company.founded: 1976", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["company"].size());
    assert_eq!(4000, results["hits"][0]["document"]["company"]["num_employees"].i());
    assert_eq!(1976, results["hits"][0]["document"]["company"]["founded"].i());
    assert_eq!(1 as usize, results["hits"][0]["document"]["studies"].size());
    assert_eq!(1 as usize, results["hits"][0]["document"]["studies"][0].size());
    assert_eq!("College Alpha", results["hits"][0]["document"]["studies"][0]["name"].s());

    // via update (should not remove, since document can be partial)
    doc_update = parse(
        r#"{
        "id": "0",
        "company": {"num_employees": 2000},
        "studies": [{"name": "College Alpha"}]
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "*", EMPTY, "company.founded: 1976", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["company"].size());
    assert_eq!(2000, results["hits"][0]["document"]["company"]["num_employees"].i());
    assert_eq!(1976, results["hits"][0]["document"]["company"]["founded"].i());
    assert_eq!(1 as usize, results["hits"][0]["document"]["studies"].size());
    assert_eq!(1 as usize, results["hits"][0]["document"]["studies"][0].size());
    assert_eq!("College Alpha", results["hits"][0]["document"]["studies"][0]["name"].s());

    // via emplace (should not remove, since document can be partial)
    doc_update = parse(
        r#"{
        "id": "0",
        "company": {},
        "studies": [{"name": "College Alpha", "year": 1977}]
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());

    results =
        search!(coll1, "*", EMPTY, "company.num_employees: 2000", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["company"].size());
    assert_eq!(2000, results["hits"][0]["document"]["company"]["num_employees"].i());
    assert_eq!(1976, results["hits"][0]["document"]["company"]["founded"].i());
    assert_eq!(1 as usize, results["hits"][0]["document"]["studies"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"]["studies"][0].size());
    assert_eq!("College Alpha", results["hits"][0]["document"]["studies"][0]["name"].s());
    assert_eq!(1977, results["hits"][0]["document"]["studies"][0]["year"].i());
}

#[test]
fn NestedSchemaWithSingularType() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "studies.year", "type": "int32", "optional": false}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "studies": [{"name": "College 1", "year": 1997}]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `studies.year` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );

    // even when field is optional, there should be an error
    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": "studies.year", "type": "int32", "optional": true}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();
    add_op = coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `studies.year` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );

    // allow optional field to be missing when value is singular
    doc1 = parse(
        r#"{
        "id": "0",
        "studies": {"name": "College 1"}
    }"#,
    );

    add_op = coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn NestedSchemaAutoAndFacet() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "person.*", "type": "auto", "facet": true},
          {"name": "schools.*", "type": "auto", "facet": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "person": {"name": "Tony Stark"},
        "schools": [{"name": "Primary School"}]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut fields = coll1.get_fields();
    for f in fields.iter() {
        assert!(f.facet);
    }

    assert!(coll1.get_schema()["schools.name"].optional);
}

#[test]
fn NestedObjectOfObjectEnableFacet() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "variants", "type": "object"},
          {"name": "variants\\..*\\.price", "type": "int64", "facet": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "variants": {
            "store_1": {"price": 100},
            "store_2": {"price": 200}
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert!(coll1.get_schema()["variants.store_1.price"].facet);
    assert!(coll1.get_schema()["variants.store_2.price"].facet);
}

#[test]
fn ArrayOfObjectsFaceting() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "location_addresses", "type": "object[]", "facet": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "company_name": "Acme Corp",
        "display_address": {
            "city": "LA",
            "street": "Lumbard St"
        },
        "location_addresses": [
            {
                "city": "Columbus",
                "street": "Yale St"
            },
            {
                "city": "Soda Springs",
                "street": "5th St"
            }
        ],
        "num_employees": 10,
        "primary_address": {
            "city": "Los Angeles",
            "street": "123 Lumbard St"
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "*", EMPTY, "", ["location_addresses.city"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    // add same doc again
    doc1["id"] = json!("1");
    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "*", EMPTY, "", ["location_addresses.city"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    // facet count should be 2
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("Columbus", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"].i());

    assert_eq!("Soda Springs", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][1]["count"].i());
}

#[test]
fn HighlightArrayInsideArrayOfObj() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "studies", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "studies": [
            {"name": "College 1", "tags": ["foo", "bar"]},
            {"name": "College 1", "tags": ["alpha", "beta"]}
        ]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "beta", ["studies"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    let mut highlight_meta_doc = parse(
        r#"{
      "studies": [
        {
          "name": {
            "matched_tokens": [],
            "snippet": "College 1"
          },
          "tags": [
            {
              "matched_tokens": [],
              "snippet": "foo"
            },
            {
              "matched_tokens": [],
              "snippet": "bar"
            }
          ]
        },
        {
          "name": {
            "matched_tokens": [],
            "snippet": "College 1"
          },
          "tags": [
            {
              "matched_tokens": [],
              "snippet": "alpha"
            },
            {
              "matched_tokens": [
                "beta"
              ],
              "snippet": "<mark>beta</mark>"
            }
          ]
        }
      ]
    }"#,
    );

    assert_eq!(highlight_meta_doc.dump(), results["hits"][0]["highlight"].dump());
}

#[test]
fn ErrorWhenObjectTypeUsedWithoutEnablingNestedFields() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "details", "type": "object", "optional": false }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!(
        "Type `object` or `object[]` can be used only when nested fields are enabled by setting` enable_nested_fields` to true.",
        op.error()
    );

    schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "details", "type": "object[]", "optional": false }
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!(
        "Type `object` or `object[]` can be used only when nested fields are enabled by setting` enable_nested_fields` to true.",
        op.error()
    );
}

#[test]
fn FieldsWithDotsButNotNested() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "name.first", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "name.first": "Alpha Beta Gamma"
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "beta", ["name.first"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("Alpha <mark>Beta</mark> Gamma", results["hits"][0]["highlight"]["name.first"]["snippet"].s());
}

#[test]
fn NullValuesWithExplicitSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "name", "type": "object"},
          {"name": "name.first", "type": "string"},
          {"name": "name.last", "type": "string", "optional": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "name": {"last": null, "first": "Jack"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "jack", ["name.first"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(2 as usize, results["hits"][0]["document"].size()); // id, name
    assert_eq!(1 as usize, results["hits"][0]["document"]["name"].size()); // name.first
    assert_eq!("Jack", results["hits"][0]["document"]["name"]["first"].s());
}

#[test]
fn EmplaceWithNullValueOnRequiredField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name":"currency", "type":"object"},
            {"name":"currency.eu", "type":"int32", "optional": false}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc_with_null = parse(
        r#"{
      "id": "0",
      "currency": {
        "eu": null
      }
    }"#,
    );

    let mut add_op = coll1.add_with(doc_with_null.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());

    add_op = coll1.add_with(doc_with_null.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());

    let mut doc1 = parse(
        r#"{
      "id": "0",
      "currency": {
        "eu": 12000
      }
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // now update with null value -- should not be allowed
    let mut update_doc = parse(
        r#"{
      "id": "0",
      "currency": {
        "eu": null
      }
    }"#,
    );

    let mut update_op = coll1.add_with(update_doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!update_op.ok());
    assert_eq!("Field `currency.eu` must be an int32.", update_op.error());
}

#[test]
fn EmplaceWithNullValueOnOptionalField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name":"currency", "type":"object"},
            {"name":"currency.eu", "type":"int32", "optional": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
      "id": "0",
      "currency": {
        "eu": 12000
      }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // now update with null value -- should be allowed since field is optional
    let mut update_doc = parse(
        r#"{
      "id": "0",
      "currency": {
        "eu": null
      }
    }"#,
    );

    let mut update_op = coll1.add_with(update_doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(update_op.ok(), "{}", update_op.error());

    // try to fetch the document to see the stored value
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(2 as usize, results["hits"][0]["document"].size()); // id, currency
    assert_eq!(0 as usize, results["hits"][0]["document"]["currency"].size());
}

#[test]
fn UpsertWithNullValueOnObjectlField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "status", "type": "object"},
          {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "status": {"name": "Foo"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["status"].size());

    results = search!(coll1, "foo", ["status"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // upsert again with null value
    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "status": {"name": null}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(0 as usize, results["hits"][0]["document"]["status"].size());

    results = search!(coll1, "foo", ["status"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn UpsertWithNullValueONestedField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "status.name", "type": "string", "facet": true, "optional": true},
          {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "status": {"name": "foo"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["status"].size()); // status.name

    results = search!(coll1, "foo", ["status"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // upsert again with null value
    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "status": {"name": null}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(0 as usize, results["hits"][0]["document"]["status"].size());

    // searching, filtering and faceting should produce no hits

    results = search!(coll1, "foo", ["status"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "status.name: foo", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "", ["status.name"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());
}

#[test]
fn UpdateWithNullValueONestedField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "status.name", "type": "string", "facet": true, "optional": true},
          {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "status": {"name": "foo"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["status"].size()); // status.name

    results = search!(coll1, "foo", ["status"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // upsert again with null value
    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "status": {"name": null}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(0 as usize, results["hits"][0]["document"]["status"].size());

    // searching, filtering and faceting should produce no hits

    results = search!(coll1, "foo", ["status"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "status.name: foo", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "", ["status.name"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());
}

#[test]
fn EmplaceWithNullValueObjectField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
      "name": "coll1",
      "enable_nested_fields": true,
      "fields": [
        {
          "name": "id",
          "type": "string"
        },
        {
          "name": "sale.type",
          "type": "string",
          "optional": true
        }
      ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "sale": {"type": "EnglishAuction"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "*", EMPTY, "sale.type: EnglishAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(2 as usize, results["hits"][0]["document"].size()); // id, sale
    assert_eq!(1 as usize, results["hits"][0]["document"]["sale"].size()); // sale.type_

    // emplace with null parent object
    doc1 = parse(
        r#"{
        "id": "0",
        "sale": null
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // filtering should produce no hits
    results =
        search!(coll1, "*", EMPTY, "sale.type: EnglishAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"][0]["document"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // emplace another value
    doc1 = parse(
        r#"{
        "id": "0",
        "sale": {"type": "GermanAuction"}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    results =
        search!(coll1, "*", EMPTY, "sale.type: GermanAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
}

#[test]
fn EmplaceWithNullValueObjectFieldWithObjectSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
      "name": "coll1",
      "enable_nested_fields": true,
      "fields": [
        {
          "name": "id",
          "type": "string"
        },
        {
          "name": "sale",
          "type": "object",
          "optional": true
        },
        {
          "name": "sale.type",
          "type": "string",
          "optional": true,
          "facet": false
        }
      ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "sale": {"type": "EnglishAuction"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "*", EMPTY, "sale.type: EnglishAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(2 as usize, results["hits"][0]["document"].size()); // id, sale
    assert_eq!(1 as usize, results["hits"][0]["document"]["sale"].size()); // sale.type_

    // emplace with null parent object
    doc1 = parse(
        r#"{
        "id": "0",
        "sale": null
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // filtering should produce no hits
    results =
        search!(coll1, "*", EMPTY, "sale.type: EnglishAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"][0]["document"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // emplace another value
    doc1 = parse(
        r#"{
        "id": "0",
        "sale": {"type": "GermanAuction"}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    results =
        search!(coll1, "*", EMPTY, "sale.type: GermanAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll1, "*", EMPTY, "sale.type: EnglishAuction", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn UpsertWithNullValueONestedArrayField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "statuses", "type": "object[]", "facet": true},
          {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "statuses": [{"name": "foo"}]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["statuses"].size());
    assert_eq!("foo", results["hits"][0]["document"]["statuses"][0]["name"].s());

    results = search!(coll1, "foo", ["statuses"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // upsert again with null value
    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "statuses": [{"name": null}]
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["statuses"].size());
    assert!(results["hits"][0]["document"]["statuses"][0]["name"].is_null());

    // searching, filtering & faceting should produce no hits

    results = search!(coll1, "foo", ["statuses.name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "statuses.name: foo", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "", ["statuses.name"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());
}

#[test]
fn UpdateWithNullValueONestedArrayField() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "statuses", "type": "object[]", "facet": true},
          {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "statuses": [{"name": "foo"}]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["statuses"].size());
    assert_eq!("foo", results["hits"][0]["document"]["statuses"][0]["name"].s());

    results = search!(coll1, "foo", ["statuses"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // upsert again with null value
    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "statuses": [{"name": null}]
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size()); // id, title, status
    assert_eq!(1 as usize, results["hits"][0]["document"]["statuses"].size());
    assert!(results["hits"][0]["document"]["statuses"][0]["name"].is_null());

    // searching, filtering & faceting should produce no hits
    results = search!(coll1, "foo", ["statuses.name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "statuses.name: foo", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "", ["statuses.name"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());
}

#[test]
fn EmplaceWithMissingArrayValueOnOptionalField() {
    let mut env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name":"currency", "type":"object[]"},
            {"name":"currency.eu", "type":"int32[]", "optional": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
      "id": "0",
      "currency": [
        {"eu": 12000},
        {"us": 10000}
      ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // now update with missing value -- should be allowed since field is optional
    let mut update_doc = parse(
        r#"{
      "id": "0",
      "currency": [
        {"us": 10000}
      ]
    }"#,
    );

    let mut update_op = coll1.add_with(update_doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(update_op.ok(), "{}", update_op.error());

    // try to fetch the document to see the stored value
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(2 as usize, results["hits"][0]["document"].size()); // id, currency
    assert_eq!(1 as usize, results["hits"][0]["document"]["currency"].size());
    assert_eq!(10000, results["hits"][0]["document"]["currency"][0]["us"].i());

    // Try querying for `currency.eu` after reload
    // recreate collection manager to ensure that it restores the records from the disk backed store
    drop(op);
    drop(coll1);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}

    assert!(load_op.ok(), "{}", load_op.error());

    let mut coll1 = env.get_collection("coll1").unwrap();
    assert!(coll1.is_some());

    results = search!(coll1, "*", EMPTY, "currency.eu: 12000", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn UpdateNestedDocument() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "contributors", "type": "object", "optional": false},
          {"name": "title", "type": "string", "optional": false}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "contributors": {"first_name": "John", "last_name": "Galt"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // update document partially

    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Beta"
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "beta", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // emplace document partially

    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Gamma"
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "gamma", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // update a sub-field of an object
    doc1 = parse(
        r#"{
        "id": "0",
        "contributors": {"last_name": "Shaw"}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "shaw", ["contributors"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    results =
        search!(coll1, "john", ["contributors.first_name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // should not be able to find the old name

    results = search!(coll1, "galt", ["contributors"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn FirstNullObjectArrayRemoval() {
    let env = Env::new();
    let schema = json!({"name": "null_array", "enable_nested_fields": true, "fields": [
        {"name": "items", "type": "object[]", "optional": true},
        {"name": "items.userId", "type": "int64[]", "optional": true}
    ]});
    let created = env.create_collection_json(schema);
    assert!(created.ok(), "{}", created.error());
    let coll = created.get();
    let mut user_id = 30;
    for operation in [UPDATE, UPSERT] {
        for replacement in [json!([]), Value::Null] {
            user_id += 1;
            let doc = json!({"id": "0", "items": [null, {"userId": user_id}]});
            let filter = format!("items.userId:={user_id}");
            assert!(coll.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
            let before = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0]);
            assert!(before.ok(), "{}", before.error());
            assert_eq!(1, before.get()["found"].i());
            let patch = json!({"id": "0", "items": replacement});
            assert!(coll.add_with(patch.dump(), operation, "", dirty_values::COERCE_OR_REJECT).ok());
            let after = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0]);
            assert!(after.ok(), "{}", after.error());
            assert_eq!(0, after.get()["found"].i(), "{operation} {replacement}");
            assert!(coll.remove("0").ok());
        }
    }
}

#[test]
fn NestedArrayRemovalTracksMissingImmediately() {
    let env = Env::new();
    let schema = json!({"name": "nested_missing", "enable_nested_fields": true, "fields": [
        {"name": "items", "type": "object[]", "optional": true},
        {"name": "items.userId", "type": "int64[]", "optional": true, "track_missing_values": true},
        {"name": "wrapper", "type": "object", "optional": true},
        {"name": "wrapper.items", "type": "object[]", "optional": true},
        {"name": "wrapper.items.userId", "type": "int64[]", "optional": true, "track_missing_values": true}
    ]});
    let created = env.create_collection_json(schema);
    assert!(created.ok(), "{}", created.error());
    let coll = created.get();
    for operation in [UPDATE, UPSERT] {
        for replacement in [json!([]), Value::Null] {
            let doc = parse(r#"{"id":"0","items":[{"userId":31}],"wrapper":{"items":[{"userId":32}]}}"#);
            assert!(coll.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
            let patch = json!({"id": "0", "items": replacement, "wrapper": {"items": replacement}});
            assert!(coll.add_with(patch.dump(), operation, "", dirty_values::COERCE_OR_REJECT).ok());
            for name in ["items.userId", "wrapper.items.userId"] {
                let missing = search!(coll, "*", EMPTY, format!("{name}: _missing"), EMPTY, EMPTY, [0]);
                assert!(missing.ok(), "{}", missing.error());
                assert_eq!(1, missing.get()["found"].i(), "{name} {operation} {replacement}");
                let present = search!(coll, "*", EMPTY, format!("{name}: !_missing"), EMPTY, EMPTY, [0]);
                assert!(present.ok(), "{}", present.error());
                assert_eq!(0, present.get()["found"].i(), "{name} {operation} {replacement}");
            }
            assert!(coll.remove("0").ok());
        }
    }
}

#[test]
fn IndependentDottedFieldSurvivesParentArrayReplacement() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{"name":"independent_dotted", "enable_nested_fields":true, "fields":[
        {"name":"items", "type":"object[]", "optional":true},
        {"name":"items.userId", "type":"int64[]", "optional":true},
        {"name":"items.taskIds", "type":"int64[]", "optional":true},
        {"name":"itemsExtra", "type":"object[]", "optional":true},
        {"name":"itemsExtra.taskIds", "type":"int64[]", "optional":true}
    ]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut coll = created.get();
    assert!(
        coll.add_with(
            parse(r#"{"id":"0","items":[{"taskIds":[11]}],"items.userId":[31],"itemsExtra":[{"taskIds":[55]}]}"#)
                .dump(),
            CREATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    assert!(
        coll.add_with(
            parse(r#"{"id":"0","items":[{"taskIds":[22]}]}"#).dump(),
            UPDATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    assert!(coll.add_with(parse(r#"{"id":"0","items":[]}"#).dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());
    let mut result = search!(coll, "*", EMPTY, "items.userId:=31", EMPTY, EMPTY, [0]);
    assert!(result.ok(), "{}", result.error());
    assert_eq!(1, result.get()["found"].i());
    let mut removed = search!(coll, "*", EMPTY, "items.taskIds:=11", EMPTY, EMPTY, [0]);
    assert!(removed.ok(), "{}", removed.error());
    assert_eq!(0, removed.get()["found"].i());
    removed = search!(coll, "*", EMPTY, "items.taskIds:=22", EMPTY, EMPTY, [0]);
    assert!(removed.ok(), "{}", removed.error());
    assert_eq!(0, removed.get()["found"].i());
    let mut neighbor = search!(coll, "*", EMPTY, "itemsExtra.taskIds:=55", EMPTY, EMPTY, [0]);
    assert!(neighbor.ok(), "{}", neighbor.error());
    assert_eq!(1, neighbor.get()["found"].i());
}

#[test]
fn NullObjectParentTracksMissingImmediately() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{"name":"null_object_missing", "enable_nested_fields":true, "fields":[
        {"name":"wrapper", "type":"object", "optional":true},
        {"name":"wrapper.items", "type":"object[]", "optional":true},
        {"name":"wrapper.items.userId", "type":"int64[]", "optional":true, "track_missing_values":true}
    ]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut coll = created.get();
    assert!(
        coll.add_with(
            parse(r#"{"id":"0","wrapper":{"items":[{"userId":31}]}}"#).dump(),
            CREATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    assert!(
        coll.add_with(parse(r#"{"id":"0","wrapper":null}"#).dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok()
    );
    let mut missing = search!(coll, "*", EMPTY, "wrapper.items.userId: _missing", EMPTY, EMPTY, [0]);
    assert!(missing.ok(), "{}", missing.error());
    assert_eq!(1, missing.get()["found"].i());
    let mut old_value = search!(coll, "*", EMPTY, "wrapper.items.userId:=31", EMPTY, EMPTY, [0]);
    assert!(old_value.ok(), "{}", old_value.error());
    assert_eq!(0, old_value.get()["found"].i());
}

#[test]
fn UpdateNestedObjectArrayRemovesChildIndexes() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "review_tasks",
        "enable_nested_fields": true,
        "fields": [
          {"name": "title", "type": "string", "optional": true},
          {"name": "reviewQueue", "type": "object[]", "optional": true},
          {"name": "reviewQueue.reviewerId", "type": "int64[]", "facet": true, "optional": true},
          {"name": "reviewQueue.taskIds", "type": "int64[]", "facet": true, "optional": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "reviewQueue": [{"reviewerId": 9001, "taskIds": [11, 22, 33]}]
    }"#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "*", EMPTY, "reviewQueue.reviewerId:=9001", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    doc = parse(
        r#"{
        "id": "0",
        "reviewQueue": []
    }"#,
    );

    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results =
        search!(coll1, "*", EMPTY, "reviewQueue.reviewerId:=9001", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    let mut get_op = coll1.get("0");
    assert!(get_op.ok(), "{}", get_op.error());
    assert!(get_op.get()["reviewQueue"].empty());
}

#[test]
fn UpdateNestedObjectArrayPreservesUnchangedChildIndexes() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "review_tasks_siblings",
        "enable_nested_fields": true,
        "fields": [
          {"name": "reviewQueue", "type": "object[]", "optional": true},
          {"name": "reviewQueue.reviewerId", "type": "int64[]", "facet": true, "optional": true},
          {"name": "reviewQueue.taskIds", "type": "int64[]", "facet": true, "optional": true}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    for operation in [UPDATE, UPSERT].iter() {
        let mut doc = parse(r#"{"id":"0","reviewQueue":[{"reviewerId":9001,"taskIds":[11]}]}"#);
        doc["id"] = json!((operation).to_string());
        assert!(coll.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());
        let mut patch = parse(r#"{"id":"0","reviewQueue":[{"reviewerId":9001,"taskIds":[44]}]}"#);
        patch["id"] = json!(doc["id"]);
        assert!(coll.add_with(patch.dump(), operation, "", dirty_values::COERCE_OR_REJECT).ok());

        for filter in ["reviewQueue.reviewerId:=9001", "reviewQueue.taskIds:=44"].iter() {
            let mut result = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
            assert!(result.ok(), "{}", result.error());
            assert_eq!(1, result.get()["found"].i());
        }
        let mut result =
            search!(coll, "*", EMPTY, "reviewQueue.taskIds:=11", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(result.ok(), "{}", result.error());
        assert_eq!(0, result.get()["found"].i());
        let mut stored = coll.get(doc["id"].s());
        assert!(stored.ok(), "{}", stored.error());
        assert_eq!(patch["reviewQueue"], stored.get()["reviewQueue"]);
        assert!(coll.remove(doc["id"].s()).ok());
    }
}

#[test]
fn UpdateDeepNestedObjectArrayRemovesChildIndexes() {
    let env = Env::new();
    let schema = parse(
        r#"{
        "name": "review_tasks_nested",
        "enable_nested_fields": true,
        "fields": [
          {"name": "wrapper", "type": "object", "optional": true},
          {"name": "wrapper.reviewQueue", "type": "object[]", "optional": true},
          {"name": "wrapper.reviewQueue.reviewerId", "type": "int64[]", "facet": true, "optional": true},
          {"name": "wrapper.label", "type": "string", "optional": true}
        ]
    }"#,
    );
    let create_op = env.create_collection_json(schema);
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    for replacement in [json!([]), Value::Null] {
        let doc = parse(r#"{"id":"0","wrapper":{"reviewQueue":[{"reviewerId":9001}],"label":"retained"}}"#);
        assert!(coll.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());
        let before = search!(
            coll,
            "*",
            EMPTY,
            "wrapper.reviewQueue.reviewerId:=9001",
            EMPTY,
            EMPTY,
            [0],
            10,
            1,
            FREQUENCY,
            [false]
        );
        assert!(before.ok(), "{}", before.error());
        assert_eq!(1, before.get()["found"].i());
        let mut patch = parse(r#"{"id":"0","wrapper":{}}"#);
        patch["wrapper"]["reviewQueue"] = replacement.clone();
        assert!(coll.add_with(patch.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());
        let after = search!(
            coll,
            "*",
            EMPTY,
            "wrapper.reviewQueue.reviewerId:=9001",
            EMPTY,
            EMPTY,
            [0],
            10,
            1,
            FREQUENCY,
            [false]
        );
        assert!(after.ok(), "{}", after.error());
        assert_eq!(0, after.get()["found"].i(), "{replacement}");
        let retained = search!(coll, "retained", ["wrapper.label"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(retained.ok(), "{}", retained.error());
        assert_eq!(1, retained.get()["found"].i(), "{replacement}");
        let stored = coll.get("0");
        assert!(stored.ok(), "{}", stored.error());
        assert_eq!("retained", stored.get()["wrapper"]["label"]);
        if replacement.is_null() {
            assert!(!stored.get()["wrapper"].contains("reviewQueue"));
        } else {
            assert_eq!(replacement, stored.get()["wrapper"]["reviewQueue"]);
        }
    }
}

#[test]
fn UpdateNestedDocumentAutoSchema() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "price": {"now": 3000, "country": "US"}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // update document partially

    doc1 = parse(
        r#"{
        "id": "0",
        "price": {"now": 4000}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "us", ["price.country"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
}

#[test]
fn UpdateNestedDocumentWithOptionalNullValue() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "contributors", "type": "object", "optional": true},
          {"name": "title", "type": "string", "optional": false}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Alpha",
        "contributors": {"first_name": "John", "last_name": null}
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // update document partially

    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Beta",
        "contributors": {"first_name": "Jack", "last_name": null}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "beta", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // emplace document partially

    doc1 = parse(
        r#"{
        "id": "0",
        "title": "Title Gamma",
        "contributors": {"first_name": "Jim", "last_name": null}
    }"#,
    );

    add_op = coll1.add_with(doc1.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "gamma", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // remove field with null value
    let mut del_op = coll1.remove("0");
    assert!(del_op.ok(), "{}", del_op.error());
    results = search!(coll1, "gamma", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn ImproveErrorMessageForNestedArrayNumericalFields() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
       "fields": [
            {"name": "variants", "type": "object[]", "facet": true, "index": true},
            {"name": "variants.sellingPrice", "type": "int32", "facet": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
       "variants": [
      {
        "sellingPrice": 2300,
        "timestamp": 10000,
        "is_deleted": false,
        "price": 50.50
      },
      {
        "sellingPrice": 1200,
        "timestamp": 10000,
        "is_deleted": false,
        "price": 150.50
      }
    ]

    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `variants.sellingPrice` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );

    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
       "fields": [
            {"name": "variants", "type": "object[]", "facet": true, "index": true},
            {"name": "variants.timestamp", "type": "int64", "facet": true}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    add_op = coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `variants.timestamp` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );

    schema = parse(
        r#"{
        "name": "coll3",
        "enable_nested_fields": true,
       "fields": [
            {"name": "variants", "type": "object[]", "facet": true, "index": true},
            {"name": "variants.is_deleted", "type": "bool", "facet": true}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll3 = op.get();

    add_op = coll3.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `variants.is_deleted` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );

    // float

    schema = parse(
        r#"{
        "name": "coll4",
        "enable_nested_fields": true,
       "fields": [
            {"name": "variants", "type": "object[]", "facet": true, "index": true},
            {"name": "variants.price", "type": "float", "facet": true}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll4 = op.get();

    add_op = coll4.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(
        "Field `variants.price` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_op.error()
    );
}

#[test]
fn HighlightArrayOfObjects() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "details": [
            {"foo": "John Smith"},
            {"name": "James Peterson"},
            {"bar": "John Galt"}
        ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(
        coll1,
        "james",
        ["details.name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["highlight"]["details"].size());
    assert_eq!(0 as usize, results["hits"][0]["highlight"]["details"][0].size());
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["details"][1].size());
    assert_eq!(0 as usize, results["hits"][0]["highlight"]["details"][2].size());

    results = search!(
        coll1,
        "james",
        ["details.name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        10000,
        true,
        false,
        true,
        "details.name"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(0 as usize, results["hits"][0]["highlight"]["details"][0].size());
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["details"][1].size());
    assert_eq!(0 as usize, results["hits"][0]["highlight"]["details"][2].size());

    results = search!(
        coll1,
        "james",
        ["details.name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        10000,
        true,
        false,
        true,
        "details"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["highlight"]["details"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["details"][0].size());
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["details"][1].size());
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["details"][2].size());
}

#[test]
fn DeepNestedOptionalArrayValue() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {
                "facet": false,
                "index": true,
                "infix": false,
                "locale": "",
                "name": "items.name",
                "optional": true,
                "sort": false,
                "type": "string[]"
            },
            {
                "facet": false,
                "index": true,
                "infix": false,
                "locale": "",
                "name": "items.description",
                "optional": true,
                "sort": false,
                "type": "string[]"
            },
            {
                "facet": false,
                "index": true,
                "infix": false,
                "locale": "",
                "name": "items.nested_items.name",
                "optional": true,
                "sort": false,
                "type": "string[]"
            }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "items": [
            {
                "description": "random description.",
                "name": "foobar",
                "nested_items": [
                    {
                        "isAvailable": true
                    },
                    {
                        "description": "nested description here",
                        "isAvailable": true,
                        "name": "naruto"
                    },
                    {
                        "description": "description again",
                        "isAvailable": true,
                        "name": "dragon ball"
                    }
                ]
            }
        ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(
        coll1,
        "naruto",
        ["items.nested_items.name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4
    )
    .get();
    assert_eq!(1, results["found"].i());
}

#[test]
fn FloatInsideNestedObject() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "price.*", "type": "float"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "price": {
            "USD": 75.40
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // should also accept whole numbers
    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": "price.*", "type": "float"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    let mut doc2 = parse(
        r#"{
        "price": {
            "USD": 75
        }
    }"#,
    );

    add_op = coll2.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut fs = coll2.get_fields();
    assert_eq!(3 as usize, fs.size());

    add_op = coll2.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn NestedFieldWithRegexName() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name":"titles", "type":"object"},
            {"name": "titles\\..*", "type":"string"},
            {"name":"start_date", "type":"object"},
            {"name":"start_date\\..*", "type":"int32", "facet":true, "optional":true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
      "titles": {
        "en": "Foobar baz"
      },
      "start_date": {
        "year": 2020,
        "month": 2,
        "day": 3
      }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "foobar", ["titles.en"], "start_date.year: 2020", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true])
            .get();

    assert_eq!(1, results["found"].i());
}

#[test]
fn HighlightOnFlatFieldWithSnippeting() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("body", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("pimples keep popping up on chin");
    doc1["body"] = json!(
        "on left side of chin under the corner of my mouth i keep getting huge pimples. they’ll go away for a few days but come back every time and i don’t quit it. I have oily skin and acne prone. i also just started using twice a week"
    );

    assert!(coll1.add(doc1.dump()).ok());

    let mut results =
        search!(coll1, "pimples", ["title", "body"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    let mut highlight_doc = parse(
        r#"{
        "body": {
          "matched_tokens": [
            "pimples"
          ],
          "snippet": "i keep getting huge <mark>pimples</mark>. they’ll go away for"
        },
        "title": {
          "matched_tokens": [
            "pimples"
          ],
          "snippet": "<mark>pimples</mark> keep popping up on chin"
        }
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());

    // with full highlighting

    highlight_doc = parse(
        r#"{
        "body": {
          "matched_tokens": [
            "pimples"
          ],
          "snippet": "i keep getting huge <mark>pimples</mark>. they’ll go away for",
          "value": ""
        },
        "title": {
          "matched_tokens": [
            "pimples"
          ],
          "snippet": "<mark>pimples</mark> keep popping up on chin",
          "value": "<mark>pimples</mark> keep popping up on chin"
        }
    }"#,
    );

    highlight_doc["body"]["value"] = json!(
        "on left side of chin under the corner of my mouth i keep getting huge <mark>pimples</mark>. they’ll go away for a few days but come back every time and i don’t quit it. I have oily skin and acne prone. i also just started using twice a week"
    );

    results = search!(
        coll1,
        "pimples",
        ["title", "body"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title,body"
    )
    .get();

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());
}

#[test]
fn NestedObjecEnableSortOnString() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    let mut query_fields: Vec<String> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "status", "type": "object"},
          {"name": "status\\..*", "type": "string", "sort": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "status": {
            "1": "ACCEPTED"
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert!(coll1.get_schema()["status.1"].sort);
}
