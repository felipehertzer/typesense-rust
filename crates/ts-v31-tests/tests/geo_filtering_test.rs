//! v31 `test/geo_filtering_test.cpp`, ported (see `src/lib.rs`).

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

/// v31 `GeoPolygonIndex` on its own.
#[derive(Default)]
struct GeoPolygonIndex(ts_index::geo::PolygonIndex);

impl GeoPolygonIndex {
    fn addPolygon(&mut self, coords: impl AsRef<[f64]>, seq_id: impl TryInto<u32>) -> Op<bool> {
        match self.0.add(coords.as_ref(), seq_id.try_into().unwrap_or(u32::MAX)) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(400, e),
        }
    }
    fn removePolygon(&mut self, seq_id: impl TryInto<u32>) {
        self.0.remove(seq_id.try_into().unwrap_or(u32::MAX));
    }
    /// `findContainingPolygonsRecords(lat, lng[, &num_candidates])`.
    fn findContainingPolygonsRecords(&self, lat: f64, lng: f64) -> Vec<u32> {
        self.0.find(lat, lng).0
    }
    fn findContainingPolygonsRecords_n(&self, lat: f64, lng: f64, num_candidates: &mut usize) -> Vec<u32> {
        let (hits, n) = self.0.find(lat, lng);
        *num_candidates = n;
        hits
    }
}

/// The test's `geopolygon_box(lat, lng)`: a half-degree square.
fn geopolygon_box(lat: f64, lng: f64) -> Vec<f64> {
    vec![lat, lng, lat + 0.5, lng, lat + 0.5, lng + 0.5, lat, lng + 0.5]
}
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
        "loc: ([48.90615915923891, 2.3435897727061175], radius: 3 km)",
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

    // Multiple queries can be clubbed using square brackets [ filterA, filterB, ... ]
    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: [([48.90615, 2.34358], radius: 1 km), ([48.8462, 2.34515], radius: 1 km)]",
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
        "loc: [([48.910544830985785, 2.337218333651177], radius: 2 km)]",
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
        "loc: ([48.910544830985785, 2.337218333651177], radius: 20 km)",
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
        "loc: ([48.85825332869331, 2.303816427653377], radius: 1 mi)",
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
    let mut gop = search!(coll1, "*", EMPTY, "loc: ([NaN, nan], radius: 1 mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY);

    assert!(!gop.ok());
    assert_eq!(
        "Value of filter field `loc`: must be in the `([-44.50, 170.29], radius: 0.75 km, exact_filter_radius: 5 km)` or ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7 km) format.",
        gop.error()
    );

    // when geo query does not send radius key
    gop = search!(
        coll1,
        "*",
        EMPTY,
        "loc: ([48.85825332869331, 2.303816427653377])",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    );

    assert!(!gop.ok());
    assert_eq!(
        "Value of filter field `loc`: must be in the `([-44.50, 170.29], radius: 0.75 km, exact_filter_radius: 5 km)` or ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7 km) format.",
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
    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: ([13.12631, 80.20252], radius: 100km, exact_filter_radius: 100km)",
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

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // Default value of exact_filter_radius is 10km, exact filtering is not performed.
    results =
        search!(coll1, "*", EMPTY, "loc: ([13.12631, 80.20252], radius: 100km,)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();

    // Deviation: exact (v31: 3, document 2 lies outside the 100 km).
    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // pick location close to none of the spots
    results =
        search!(coll1, "*", EMPTY, "loc: ([13.62601, 79.39559], radius: 10 km)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(0, results["found"].i());

    // pick a large radius covering all points

    results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: ([21.20714729927276, 78.99153966917213], radius: 1000 km)",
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

    results =
        search!(coll1, "*", EMPTY, "loc: ([12.98941, 80.23073], radius: 1mi)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY)
            .get();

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
        "loc1: ([48.87491151802846, 2.343945883701618], radius: 1 km)",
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
        "loc2: ([48.87491151802846, 2.343945883701618], radius: 10 km)",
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
        "loc1: ([48.87491151802846, 2.343945883701618], radius: 1 km)",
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
        "loc2: ([48.87491151802846, 2.343945883701618], radius: 10 km)",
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
                                 EMPTY, "loc: ([48.875223042424125,2.323509661928681, 48.85745408145392, 2.3267084486160856, 48.859636574404355,2.351469427048221, 48.87756059389807, 2.3443610121873206])",
                                 EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("8", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    // should work even if points of polygon are clockwise

    results = search!(coll1, "*",
                            EMPTY, "loc: ([48.87756059389807, 2.3443610121873206, 48.859636574404355,2.351469427048221, 48.85745408145392, 2.3267084486160856, 48.875223042424125,2.323509661928681])",
                            EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    // when geo query had NaN
    let mut gop = search!(
        coll1,
        "*",
        EMPTY,
        "loc: ([48.87756059389807, 2.3443610121873206, NaN, nan])",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    );

    assert!(!gop.ok());
    assert_eq!(
        "Value of filter field `loc`: must be in the `([-44.50, 170.29], radius: 0.75 km, exact_filter_radius: 5 km)` or ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7 km) format.",
        gop.error()
    );

    gop = search!(
        coll1,
        "*",
        EMPTY,
        "loc: ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7k)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    );

    assert!(!gop.ok());
    assert_eq!("Unit must be either `km` or `mi`.", gop.error());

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

    search_op = search!(
        coll1,
        "*",
        EMPTY,
        "loc: [([10, 20, 30, 40, 50, 30]), ([10, 20, 11, 12, 14, 16, 10, 20])]",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    );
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

    let mut records: Vec<Vec<String>> = vec![
        strs(&["North of Equator", "4.48615, -71.38049"]),
        strs(&["South of Equator", "-8.48587, -71.02892"]),
        strs(&["North of Equator, outside polygon", "4.13377, -56.00459"]),
        strs(&["South of Equator, outside polygon", "-4.5041, -57.34523"]),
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

    // polygon only covers 2 points but all points are returned since exact filtering is not performed.
    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: ([13.3163, -82.3585, -29.134, -82.3585, -29.134, -59.8528, 13.3163, -59.8528])",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    // Deviation: exact (v31: all 4, the polygon holds 2).
    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    results = search!(coll1, "*",
                            EMPTY, "loc: ([13.3163, -82.3585, -29.134, -82.3585, -29.134, -59.8528, 13.3163, -59.8528], exact_filter_radius: 2703km)",
                            EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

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
        "loc: ([48.90615915923891, 2.3435897727061175], radius:3 km)",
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
fn DeleteOptionalGeoPointArrayDoc() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "title", "type": "string", "sort": false},
            {"name": "locations.coordinates", "type": "geopoint[]", "sort": true, "optional": true}
        ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll1 = coll_op.get();

    let mut doc = parse(
        r#"{
        "id": "0",
        "title": "Foo",
        "locations.coordinate": [ [ 57.58662607, 9.97988325 ] ]
    }"#,
    );

    assert!(coll1.add(doc.dump()).ok());

    doc = parse(
        r#"{
        "id": "1",
        "title": "Foo",
        "locations.coordinate": [[]]
    }"#,
    );
    assert!(coll1.add(doc.dump()).ok());

    let mut del_op = coll1.remove("1");
    assert!(del_op.ok(), "{}", del_op.error());
}

#[test]
fn GeoPolygonTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll_geopolygon",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "area", "type": "geopolygon"}
        ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll1 = coll_op.get();

    //should be in ccw order to avoid any issues while forming polygon
    let mut records: Vec<Vec<String>> = vec![
        strs(&["square", "0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0"]),
        strs(&["rectangle", "2.0, 2.0, 5.0, 2.0, 5.0, 4.0, 2.0, 4.0"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});
        let mut lat_lng: Vec<f64> = vec![];
        let mut lat_lng_str: Vec<String> = vec![];

        lat_lng_str.extend(split(&records[i][1], ", "));

        doc["id"] = json!((i).to_string());
        doc["name"] = json!(records[i][0]);

        for val in lat_lng_str.iter() {
            lat_lng.push_back((val).parse::<f64>().unwrap());
        }

        doc["area"] = json!(lat_lng);

        let mut op = coll1.add(doc.dump());
        if !op.ok() {}
    }

    //search point in square
    let mut results = search!(coll1, "*", EMPTY, "area:(0.5, 0.5)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "*", EMPTY, "area:(2.5, 3.5)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    //add another shape intersecting with existing shape
    let mut doc = json!({});
    let mut lat_lng: Vec<f64> = vec![];
    let mut lat_lng_str: Vec<String> = vec![];

    let mut record: Vec<String> = strs(&["square2", "0.0, 0.0, 2.0, 0.0, 2.0, 2.0, 0.0, 2.0"]);
    lat_lng_str.extend(split(&record[1], ", "));

    doc["id"] = json!("2");
    doc["name"] = json!(record[0]);

    for val in lat_lng_str.iter() {
        lat_lng.push_back((val).parse::<f64>().unwrap());
    }

    doc["area"] = json!(lat_lng);

    let mut op = coll1.add(doc.dump());
    if !op.ok() {}

    //search same point
    results = search!(coll1, "*", EMPTY, "area:(0.5, 0.5)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    //remove a document
    coll1.remove("0");
    results = search!(coll1, "*", EMPTY, "area:(0.5, 0.5)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    //coordinates should be in ccw or cw loop. otherwise it throws error to form polygon
    let mut record2: Vec<String> = strs(&["rectangle2", "5.0, 4.0, 5.0, 2.0, 2.0, 2.0, 2.0, 4.0"]);
    lat_lng_str.extend(split(&record2[1], ", "));

    doc["id"] = json!("3");
    doc["name"] = json!(record[0]);

    for val in lat_lng_str.iter() {
        lat_lng.push_back((val).parse::<f64>().unwrap());
    }

    doc["area"] = json!(lat_lng);

    op = coll1.add(doc.dump());
    assert!(!op.ok());
    assert_eq!("Geopolygon for seq_id 3 is invalid: Edge 0 has duplicate vertex with edge 4", op.error());
}

#[test]
fn GeoPolygonTestRealCoordinates() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // 1) Create a collection schema with a geopolygon field.
    let mut schema = parse(
        r#"{
        "name": "coll_geopolygon",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "area", "type": "geopolygon"}
        ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();

    // We'll store {name, polygon-coordinates} in a 2D vector of strings:
    // Each polygon is lat/lon pairs in either CW or CCW order (both can be made valid
    // by S2, as long as no self-intersection occurs).
    // Each entry is { name, "lat1, lon1, lat2, lon2, ... "}

    let mut records: Vec<Vec<String>> = vec![
        strs(&["central_park", "40.8003, -73.9582, 40.7682, -73.9817, 40.7642, -73.9728, 40.7968, -73.9492"]),
        strs(&["times_square", "40.7586, -73.9855, 40.7550, -73.9855, 40.7550, -73.9810, 40.7586, -73.9810"]),
    ];

    // 2) Insert these polygons into the collection
    for i in 0..records.size() {
        let mut doc = json!({});
        let mut lat_lng_str: Vec<String> = vec![];
        let mut lat_lng: Vec<f64> = vec![];

        // Extract the comma-separated lat/lng pairs
        lat_lng_str.extend(split(&records[i][1], ", "));

        // Build a JSON doc with "id", "name", and the numeric array "area"
        doc["id"] = json!((i).to_string());
        doc["name"] = json!(records[i][0]);

        for val in lat_lng_str.iter() {
            lat_lng.push_back((val).parse::<f64>().unwrap());
        }
        doc["area"] = json!(lat_lng);

        let mut op = coll.add(doc.dump());
        assert!(op.ok(), "{}", op.error());
    }

    // 3) Query a point that should be inside "central_park"
    // A rough center point: (40.7812, -73.9665)
    {
        let mut results = search!(
            coll,
            "*",
            EMPTY,
            "area:(40.7812, -73.9665)", // lat, lon
            EMPTY,
            EMPTY,
            [0],
            10,
            1,
            FREQUENCY
        )
        .get();

        assert_eq!(1 as usize, results["hits"].size());
        // Expect doc "0" => "central_park"
        assert_eq!("0", results["hits"][0]["document"]["id"].s());
    }

    // 4) Query a point that should be inside "times_square"
    // A rough center point: (40.7573, -73.9851)
    {
        let mut results =
            search!(coll, "*", EMPTY, "area:(40.7573, -73.9851)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

        assert_eq!(1 as usize, results["hits"].size());
        // Expect doc "1" => "times_square"
        assert_eq!("1", results["hits"][0]["document"]["id"].s());
    }

    // 5) Add another shape that intersects with Central Park bounding box (a bigger Manhattan bounding box).
    //    This bounding box extends well beyond Central Park, so it should contain that same test point.
    {
        let mut doc = json!({});
        doc["id"] = json!("2");
        doc["name"] = json!("manhattan_big");

        let mut bigger_box_coords = ("40.88, -74.02, 40.7, -74.02, 40.7, -73.93, 40.88, -73.93").to_string();

        let mut lat_lng_str: Vec<String> = vec![];
        let mut lat_lng: Vec<f64> = vec![];
        lat_lng_str.extend(split(&bigger_box_coords, ", "));
        for val in lat_lng_str.iter() {
            lat_lng.push_back((val).parse::<f64>().unwrap());
        }
        doc["area"] = json!(lat_lng);

        let mut op = coll.add(doc.dump());
        assert!(op.ok(), "{}", op.error());
    }

    // 6) Query the same Central Park point again. Now it should return *both*
    //    "central_park" (id=0) and "manhattan_big" (id=2).
    {
        let mut results =
            search!(coll, "*", EMPTY, "area:(40.7812, -73.9665)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();
        assert_eq!(2 as usize, results["hits"].size());

        // We expect two hits, but order can vary. Let's just confirm we have ID 0 and ID 2.
        let mut ids = std::collections::BTreeSet::<String>::new();
        for hit in results["hits"].iter() {
            ids.insert(hit["document"]["id"].s());
        }
        assert!(ids.contains("0"));
        assert!(ids.contains("2"));
    }

    // 7) Remove the "central_park" doc (id=0). Then query the same point again
    //    to confirm we only get the bigger bounding box (id=2).
    {
        coll.remove("0");
        let mut results =
            search!(coll, "*", EMPTY, "area:(40.7812, -73.9665)", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

        assert_eq!(1 as usize, results["hits"].size());
        assert_eq!("2", results["hits"][0]["document"]["id"].s());
    }

    // 8) Insert an invalid polygon
    {
        let mut invalid_polygon_coords = ("40.7565, -73.9845").to_string();

        let mut doc = json!({});
        doc["id"] = json!("3");
        doc["name"] = json!("times_square_invalid");

        let mut lat_lng_str: Vec<String> = vec![];
        let mut lat_lng: Vec<f64> = vec![];
        lat_lng_str.extend(split(&invalid_polygon_coords, ", "));
        for val in lat_lng_str.iter() {
            lat_lng.push_back((val).parse::<f64>().unwrap());
        }
        doc["area"] = json!(lat_lng);

        let mut op = coll.add(doc.dump());
        assert!(!op.ok()); // We expect it to fail
        assert_eq!("Geopolygon for seq_id 3 is invalid: Loop 0: empty loops are not allowed", op.error());
    }
}

#[test]
fn CandidatesAreSelective() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // regression guard for [#3056](https://github.com/typesense/typesense/issues/3056)
    // every query used to shortlist every indexed polygon
    let mut index = GeoPolygonIndex::default();

    let mut num_polygons = 0;
    for i in 0..20 {
        for j in 0..20 {
            let mut op = index.addPolygon(geopolygon_box(10.0 + i as f64, 10.0 + j as f64), num_polygons);
            assert!(op.ok(), "{}", op.error());
            num_polygons += 1;
        }
    }

    assert_eq!(400, num_polygons);

    let mut num_candidates = 0;
    let mut hits = index.findContainingPolygonsRecords_n(10.25, 10.25, &mut num_candidates);

    assert_eq!(1 as usize, hits.size());
    assert_eq!(0, hits[0]);
    assert!((num_candidates) < (10));

    // a point far away from every indexed polygon must not shortlist anything
    hits = index.findContainingPolygonsRecords_n(-40.0, -140.0, &mut num_candidates);

    assert!(hits.empty());
    assert_eq!(0, num_candidates);
}

#[test]
fn SharedPostingsSurviveDeletion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut index = GeoPolygonIndex::default();
    let mut polygon = geopolygon_box(10.0, 10.0);
    let mut expected: Vec<u32> = vec![];

    // Exceed the compact posting-list threshold so deletion also exercises
    // conversion from full posting lists back to compact storage.
    for id in 0..200u32 {
        assert!(index.addPolygon(&polygon, id).ok());
        expected.push_back(id);
    }

    let mut num_candidates = 0;
    assert_eq!(expected, index.findContainingPolygonsRecords_n(10.25, 10.25, &mut num_candidates));
    assert_eq!(expected.size(), num_candidates);

    for id in 0..200u32 {
        index.removePolygon(id);
        expected.remove(0);

        // Removing one document must preserve every other document sharing
        // its terms. Candidate counts also detect stale posting-list entries.
        assert_eq!(expected, index.findContainingPolygonsRecords_n(10.25, 10.25, &mut num_candidates));
        assert_eq!(expected.size(), num_candidates);
    }

    // The emptied term entries must support insertion again.
    assert!(index.addPolygon(&polygon, 0).ok());
    assert_eq!(vec![0], index.findContainingPolygonsRecords_n(10.25, 10.25, &mut num_candidates));
    assert_eq!(1, num_candidates);
}

#[test]
fn RemoveAndReAddPolygon() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut index = GeoPolygonIndex::default();

    assert!(index.addPolygon(geopolygon_box(10.0, 10.0), 0).ok());
    assert!(index.addPolygon(geopolygon_box(20.0, 20.0), 1).ok());
    assert!(index.addPolygon(geopolygon_box(30.0, 30.0), 2).ok());

    assert_eq!(vec![1], index.findContainingPolygonsRecords(20.25, 20.25));

    let mut num_candidates = 0;
    index.removePolygon(1);

    let mut hits = index.findContainingPolygonsRecords_n(20.25, 20.25, &mut num_candidates);
    assert!(hits.empty());
    assert_eq!(0, num_candidates);

    // the other polygons are untouched
    assert_eq!(vec![0], index.findContainingPolygonsRecords(10.25, 10.25));
    assert_eq!(vec![2], index.findContainingPolygonsRecords(30.25, 30.25));

    // re-adding under the same seq_id restores the match
    assert!(index.addPolygon(geopolygon_box(20.0, 20.0), 1).ok());
    assert_eq!(vec![1], index.findContainingPolygonsRecords(20.25, 20.25));

    // removing a seq_id that was never indexed is a no-op
    index.removePolygon(99);
    assert_eq!(vec![1], index.findContainingPolygonsRecords(20.25, 20.25));
}
