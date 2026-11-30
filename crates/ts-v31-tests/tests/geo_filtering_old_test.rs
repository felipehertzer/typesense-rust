//! v31 `test/geo_filtering_old_test.cpp`, ported (see `src/lib.rs`).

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
fn GeoPointFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Palais Garnier", "48.872576479306765, 2.332291112241466"]),
        strs(&["Sacre Coeur", "48.888286721920934, 2.342340862419206"]),
        strs(&["Arc de Triomphe", "48.87538726829884, 2.296113163780903"]),
        strs(&["Place de la Concorde", "48.86536119187326, 2.321850747347093"]),
        strs(&["Louvre Musuem", "48.86065813197502, 2.3381285349616725"]),
        strs(&["Les Invalides", "48.856648379569904, 2.3118555692631357"]),
        strs(&["Eiffel Tower", "48.85821022164442, 2.294239067890161"]),
        strs(&["Notre-Dame de Paris", "48.852455825574495, 2.35071182406452"]),
        strs(&["Musee Grevin", "48.872370541246816, 2.3431536410008906"]),
        strs(&["Pantheon", "48.84620987789056, 2.345152755563131"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    // pick a location close to only the Sacre Coeur
    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.90615915923891, 2.3435897727061175, 3 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.90615, 2.34358, 1 km) || loc: (48.8462, 2.34515, 1 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(2, results["found"].i());

    // pick location close to none of the spots
    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.910544830985785, 2.337218333651177, 2 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(0, results["found"].i());

    // pick a large radius covering all points

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.910544830985785, 2.337218333651177, 20 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(10, results["found"].i());

    // 1 mile radius

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.85825332869331, 2.303816427653377, 1 mi)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(3, results["found"].i());

    assert_eq!("6", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["hits"][2]["document"]["id"].s());

    // when geo query had NaN
    let mut gop = search!(coll1, "*", EMPTY, "loc: (NaN, nan, 1 mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY);

    assert!(!gop.ok());
    assert_eq!(
        "Value of filter field `loc`: must be in the `(-44.50, 170.29, 0.75 km)` or (56.33, -65.97, 23.82, -127.82) format.",
        gop.error()
    );

    // when geo field is formatted as string, show meaningful error
    let mut bad_doc = json!({});
    bad_doc["id"] = json!("1000");
    bad_doc["title"] = json!("Test record");
    bad_doc["loc"] = json!(json!(["48.91", "2.33"]));
    bad_doc["points"] = json!(1000);

    let mut add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a geopoint.", add_op.error());

    bad_doc["loc"] = json!("foobar");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a 2 element array: [lat, lng].", add_op.error());

    bad_doc["loc"] = json!("loc: (48.910544830985785, 2.337218333651177, 2k)");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a 2 element array: [lat, lng].", add_op.error());

    bad_doc["loc"] = json!("loc: (48.910544830985785, 2.337218333651177, 2)");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a 2 element array: [lat, lng].", add_op.error());

    bad_doc["loc"] = json!(json!(["foo", "bar"]));
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a geopoint.", add_op.error());

    bad_doc["loc"] = json!(json!(["2.33", "bar"]));
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a geopoint.", add_op.error());

    bad_doc["loc"] = json!(json!(["foo", "2.33"]));
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be a geopoint.", add_op.error());

    // under coercion mode, it should work
    bad_doc["loc"] = json!(json!(["48.91", "2.33"]));
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn GeoPointArrayFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<Vec<&str>>> = vec![
        vec![vec!["Alpha Inc", "Ennore", "13.22112, 80.30511"], vec!["Alpha Inc", "Velachery", "12.98973, 80.23095"]],
        vec![vec!["Veera Inc", "Thiruvallur", "13.12752, 79.90136"]],
        vec![
            vec!["B1 Inc", "Bengaluru", "12.98246, 77.5847"],
            vec!["B1 Inc", "Hosur", "12.74147, 77.82915"],
            vec!["B1 Inc", "Vellore", "12.91866, 79.13075"],
        ],
        vec![vec!["M Inc", "Nashik", "20.11282, 73.79458"], vec!["M Inc", "Pune", "18.56309, 73.855"]],
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0][0]);
        doc["points"] = json!(i);

        let mut lat_lngs: Vec<Vec<f64>> = vec![];
        for k in 0..records[i].size() {
            let mut lat_lng_str: Vec<String> = vec![];
            lat_lng_str.extend(split(&records[i][k][2], ", "));

            let mut lat_lng: Vec<f64> =
                vec![(lat_lng_str[0]).parse::<f64>().unwrap(), (lat_lng_str[1]).parse::<f64>().unwrap()];

            lat_lngs.push_back(lat_lng);
        }

        doc["loc"] = json!(lat_lngs);
        let mut add_op = coll1.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // pick a location close to Chennai
    let mut results =
        search!(coll1, "*", EMPTY, "loc: (13.12631, 80.20252, 100km)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // pick location close to none of the spots
    results = search!(coll1, "*", EMPTY, "loc: (13.62601, 79.39559, 10 km)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(0, results["found"].i());

    // pick a large radius covering all points

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (21.20714729927276, 78.99153966917213, 1000 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(4, results["found"].i());

    // 1 mile radius

    results = search!(coll1, "*", EMPTY, "loc: (12.98941, 80.23073, 1mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // when geo field is formatted badly, show meaningful error
    let mut bad_doc = json!({});
    bad_doc["id"] = json!("1000");
    bad_doc["title"] = json!("Test record");
    bad_doc["loc"] = json!(json!(["48.91", "2.33"]));
    bad_doc["points"] = json!(1000);

    let mut add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must contain 2 element arrays: [ [lat, lng],... ].", add_op.error());

    bad_doc["loc"] = json!("foobar");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be an array.", add_op.error());

    bad_doc["loc"] = json!(json!([]));
    let mut points = json!([]);
    points.push_back("foo");
    points.push_back("bar");
    bad_doc["loc"].push_back(points);

    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be an array of geopoint.", add_op.error());

    cxx_at(&mut bad_doc["loc"], 0)[0] = json!("2.33");
    cxx_at(&mut bad_doc["loc"], 0)[1] = json!("bar");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be an array of geopoint.", add_op.error());

    cxx_at(&mut bad_doc["loc"], 0)[0] = json!("foo");
    cxx_at(&mut bad_doc["loc"], 0)[1] = json!("2.33");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `loc` must be an array of geopoint.", add_op.error());

    // under coercion mode, it should work
    cxx_at(&mut bad_doc["loc"], 0)[0] = json!("48.91");
    cxx_at(&mut bad_doc["loc"], 0)[1] = json!("2.33");
    add_op = coll1.add_with(bad_doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn GeoPointRemoval() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc1", field_types::GEOPOINT, false),
        field!("loc2", field_types::GEOPOINT_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Palais Garnier");
    doc["loc1"] = json!(json!([48.872576479306765, 2.332291112241466]));
    doc["loc2"] = json!(json!([]));
    *cxx_at(&mut doc["loc2"], 0) = json!([48.84620987789056, 2.345152755563131]);
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc1: (48.87491151802846, 2.343945883701618, 1 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc2: (48.87491151802846, 2.343945883701618, 10 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    // remove the document, index another document and try querying again
    coll1.remove("0");
    doc["id"] = json!("1");

    assert!(coll1.add(doc.dump()).ok());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc1: (48.87491151802846, 2.343945883701618, 1 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc2: (48.87491151802846, 2.343945883701618, 10 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn GeoPolygonFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Palais Garnier", "48.872576479306765, 2.332291112241466"]),
        strs(&["Sacre Coeur", "48.888286721920934, 2.342340862419206"]),
        strs(&["Arc de Triomphe", "48.87538726829884, 2.296113163780903"]),
        strs(&["Place de la Concorde", "48.86536119187326, 2.321850747347093"]),
        strs(&["Louvre Musuem", "48.86065813197502, 2.3381285349616725"]),
        strs(&["Les Invalides", "48.856648379569904, 2.3118555692631357"]),
        strs(&["Eiffel Tower", "48.85821022164442, 2.294239067890161"]),
        strs(&["Notre-Dame de Paris", "48.852455825574495, 2.35071182406452"]),
        strs(&["Musee Grevin", "48.872370541246816, 2.3431536410008906"]),
        strs(&["Pantheon", "48.84620987789056, 2.345152755563131"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    // pick a location close to only the Sacre Coeur
    let mut results = search!(coll1, "*",
                                 EMPTY, "loc: (48.875223042424125,2.323509661928681, 48.85745408145392, 2.3267084486160856, 48.859636574404355,2.351469427048221, 48.87756059389807, 2.3443610121873206)",
                                 EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("8", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    // should work even if points of polygon are clockwise

    results = search!(coll1, "*",
                            EMPTY, "loc: (48.87756059389807, 2.3443610121873206, 48.859636574404355,2.351469427048221, 48.85745408145392, 2.3267084486160856, 48.875223042424125,2.323509661928681)",
                            EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (10, 20, 11, 12, 14, 16, 10, 20, 11, 40)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    );
    assert!(!search_op.ok());
    assert_eq!("Polygon is invalid: Edge 2 has duplicate vertex with edge 4", search_op.error());

    search_op =
        search!(coll1, "*", EMPTY, "loc: (10, 20, 11, 12, 14, 16, 10, 20)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, search_op.get()["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn GeoPolygonFilteringSouthAmerica() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["North of Equator", "4.48615, -71.38049"]), strs(&["South of Equator", "-8.48587, -71.02892"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    // pick a polygon that covers both points

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (13.3163, -82.3585, -29.134, -82.3585, -29.134, -59.8528, 13.3163, -59.8528)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn GeoPointFilteringWithNonSortableLocationField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string", "sort": false},
            {"name": "loc", "type": "geopoint", "sort": true},
            {"name": "points", "type": "int32", "sort": false}
        ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll1 = coll_op.get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Palais Garnier", "48.872576479306765, 2.332291112241466"]),
        strs(&["Sacre Coeur", "48.888286721920934, 2.342340862419206"]),
        strs(&["Arc de Triomphe", "48.87538726829884, 2.296113163780903"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    // pick a location close to only the Sacre Coeur
    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.90615915923891, 2.3435897727061175, 3 km)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
}
