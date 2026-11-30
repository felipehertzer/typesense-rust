"""Hand edits of the store_test draft."""
EDITS = [("Contains", None, r"""
#[test]
fn Contains() {
    let (primary_store, path) = fresh_store("primary_store_test_contains");
    // add some records, flush and try to query
    primary_store.insert("foo1", "bar1").unwrap();
    primary_store.insert("foo2", "bar2").unwrap();
    primary_store.flush().unwrap();
    assert_eq!(true, primary_store.contains("foo1").unwrap());
    assert_eq!(true, primary_store.contains("foo2").unwrap());
    assert_eq!(false, primary_store.contains("foo").unwrap());
    assert_eq!(false, primary_store.contains("foo3").unwrap());
    // add more records and query again
    primary_store.insert("foo3", "bar1").unwrap();
    primary_store.insert("foo4", "bar2").unwrap();
    primary_store.flush().unwrap();
    assert_eq!(true, primary_store.contains("foo1").unwrap());
    assert_eq!(true, primary_store.contains("foo3").unwrap());
    assert_eq!(true, primary_store.contains("foo4").unwrap());
    assert_eq!(false, primary_store.contains("foo").unwrap());
    assert_eq!(false, primary_store.contains("foo5").unwrap());
    drop(primary_store);
    let _ = std::fs::remove_dir_all(path);
}
""")]
