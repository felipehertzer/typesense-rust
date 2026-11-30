"""Hand edits of the collection_sorting_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = [
    # `std::map<std::string, std::vector<size_t>>`, structured bindings and `std::cout` reports.
    ("BucketingWithGroupByNoDuplicates", None, r"""
#[test]
fn BucketingWithGroupByNoDuplicates() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    // non-deterministic sorting after bucketing causes the same group to appear on different pages across different requests
    let fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("group_key", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];
    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    // More than 250 unique groups, so bucketing (first DEFAULT_TOPSTER_SIZE = 250 results) spans pages.
    let num_groups = 500;
    let docs_per_group = 2;
    for group_idx in 0..num_groups {
        let group_key = format!("GROUP_{group_idx}");
        for doc_idx in 0..docs_per_group {
            let doc_id = group_idx * docs_per_group + doc_idx;
            let doc = json!({"id": doc_id.to_string(), "title": format!("Test Document {group_idx} Item {doc_idx}"),
                             "group_key": group_key, "points": 100});
            assert!(coll1.add(doc.dump()).ok());
        }
    }
    sort_fields = vec![sort_by("_text_match(buckets: 20)", "DESC"), sort_by("points", "DESC")];
    let per_page = 30;
    let group_limit = 10;
    let num_test_iterations = 10;
    // `static` in the C++ test: kept across iterations.
    let mut expected_group_to_page: std::collections::BTreeMap<String, usize> = Default::default();
    for iteration in 0..num_test_iterations {
        let mut group_to_pages: std::collections::BTreeMap<String, Vec<usize>> = Default::default();
        for page in 1..=20 {
            let results = search!(coll1, "test", ["title"], "", EMPTY, sort_fields, [0], per_page, page, FREQUENCY, [true],
                                  10, EMPTY, EMPTY, 10, "", 30, 4, "title", 20, EMPTY, EMPTY, ["group_key"], group_limit,
                                  "<mark>", "</mark>", EMPTY, 1000, true).get();
            if !results.contains("grouped_hits") || results["grouped_hits"].size() == 0 {
                break;
            }
            for group_hit in results["grouped_hits"].iter() {
                if !group_hit.contains("group_key") || group_hit["group_key"].size() == 0 {
                    continue;
                }
                group_to_pages.entry(group_hit["group_key"][0].s()).or_default().push(page);
            }
        }
        for (group_key, pages) in &group_to_pages {
            assert_eq!(1, pages.len(), "Group key '{group_key}' appears on multiple pages {pages:?} in iteration {iteration}");
        }
        if iteration == 0 {
            for (group_key, pages) in &group_to_pages {
                expected_group_to_page.insert(group_key.clone(), pages[0]);
            }
        } else {
            for (group_key, pages) in &group_to_pages {
                if let Some(expected_page) = expected_group_to_page.get(group_key) {
                    assert_eq!(*expected_page, pages[0], "Group key '{group_key}' appears on different pages across requests");
                }
            }
        }
    }
    env.drop_collection("coll1");
}
"""),
    # Exact floats of a model's output: v31's x86 build (ONNX Runtime kernels, hnswlib's SIMD sums). The first
    # matches here bit for bit, the second is 8 float ULPs away.
    ("TestVectorQueryDistanceThresholdSorting", 'assert_eq!(0.08472149819135666, res["hits"][1]["vector_distance"].f());',
     'assert_near(0.08472149819135666, res["hits"][1]["vector_distance"].f(), 1e-6);'),
]

