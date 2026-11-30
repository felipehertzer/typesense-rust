//! v31 `test/store_test.cpp`, ported (see `src/lib.rs`): v31's `Store` is `ts_store::Store`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

/// A fresh store at `<tmp>/ts-v31-tests/<name>` (`rm -rf` first, as the test does).
fn fresh_store(name: &str) -> (ts_store::Store, std::path::PathBuf) {
    let path = std::env::temp_dir().join("ts-v31-tests").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("store dir");
    (ts_store::Store::open(&path, &ts_store::StoreOptions::default()).expect("store"), path)
}
