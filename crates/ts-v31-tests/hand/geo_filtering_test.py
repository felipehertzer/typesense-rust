"""Hand edits of the geo_filtering_test draft: (test, old, new), or (test, None, port) for a whole test."""

CPP_RULES = [
    (r"std::unordered_set<std::string> (\w+);", r"std::set<std::string> \1;"),
    (r"GeoPolygonIndex (\w+);", r"auto \1 = GeoPolygonIndex::default();"),
    (r"findContainingPolygonsRecords\(([^;]*?),\s*&(\w+)\)", r"findContainingPolygonsRecords_n(\1, &mut \2)"),
]
RS_RULES = [
    (r"std::vector<uint32_t>\(\[([^\]]*)\]\)", r"vec![\1]"),
    (r"geopolygon_box\(10\.0 \+ i, 10\.0 \+ j\)", "geopolygon_box(10.0 + i as f64, 10.0 + j as f64)"),
    (r'\.contains\(&"([^"]*)"\)', r'.contains("\1")'),
    (r"let mut expected: Vec<i64> = vec!\[\];", "let mut expected: Vec<u32> = vec![];"),
    (r"expected\.erase\(expected\.begin\(\)\);", "expected.remove(0);"),
    (r"addPolygon\(polygon,", "addPolygon(&polygon,"),
    (r"\b1u, num_candidates", "1, num_candidates"),
    (r"for id in 0\.\.200 \{", "for id in 0..200u32 {"),
    (r"json!\(\{(-?[\d.]+), (-?[\d.]+)\}\)", r"json!([\1, \2])"),
]
EDITS = [
    # Deviation from v31: geo filters are always exact. v31 skips the exact check above
    # `exact_filter_radius` (10 km by default) and returns every document of the region's coarse S2 cells.
    ("GeoPointArrayFiltering", """    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());""",
     """    // Deviation: exact (v31: 3, document 2 lies outside the 100 km).
    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());"""),
    ("GeoPolygonFilteringSouthAmerica", """    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());""",
     """    // Deviation: exact (v31: all 4, the polygon holds 2).
    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());"""),
    # Deviation: which pair of an invalid polygon's edges v31 names follows its S2ShapeIndex cells; Rust names
    # the first pair in edge order (the polygon is refused either way).
    ("GeoPolygonTest", 'assert_eq!("Geopolygon for seq_id 3 is invalid: Edge 6 has duplicate vertex with edge 10", op.error());',
     'assert_eq!("Geopolygon for seq_id 3 is invalid: Edge 0 has duplicate vertex with edge 4", op.error());'),
]
