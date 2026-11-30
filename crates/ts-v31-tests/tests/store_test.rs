//! v31 `test/store_test.cpp`, ported (see `src/lib.rs`): v31's `Store` is `ts_store::Store`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

/// A fresh store at `<tmp>/ts-v31-tests/<name>` (`rm -rf` first, as the test does).
fn fresh_store(name: &str) -> (ts_store::Store, std::path::PathBuf) {
    let path = std::env::temp_dir().join("ts-v31-tests").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("store dir");
    (ts_store::Store::open(&path, &ts_store::StoreOptions::default()).expect("store"), path)
}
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
