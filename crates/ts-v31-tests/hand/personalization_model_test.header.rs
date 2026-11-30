//! v31 `test/personalization_model_test.cpp`, ported (see `src/lib.rs`): `PersonalizationModel::…` is
//! `personalization_model(&env)`, the tyrec archive is `get_onnx_model_archive()`.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// The fixture's `SetUp`: the `companies` collection; one personalization test at a time.
fn setup(env: &Env) -> std::sync::MutexGuard<'static, ()> {
    let serial = personalization_test_lock();
    env.use_fresh_model_dir();
    let op = env.create_collection_json(json!({"name": "companies", "fields": [{"name": "name", "type": "string"}]}));
    assert!(op.ok(), "{}", op.error());
    serial
}

/// The fixture's `get_invalid_onnx_model_archive()`: `tar -czf` of a `model.txt`.
fn get_invalid_onnx_model_archive() -> Vec<u8> {
    let dir = std::path::PathBuf::from(test_tmp_path(&format!("/personalization_model_test/invalid-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("model.txt"), "This is an invalid ONNX model content").expect("model.txt");
    let st = std::process::Command::new("tar").arg("-czf").arg(dir.join("model.tar.gz")).arg("-C").arg(&dir).arg("model.txt").status().expect("tar");
    assert!(st.success());
    let data = std::fs::read(dir.join("model.tar.gz")).expect("archive");
    let _ = std::fs::remove_dir_all(&dir);
    data
}
