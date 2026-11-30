//! v31 `test/archive_utils_test.cpp`, ported (see `src/lib.rs`): v31's `ArchiveUtils` is `ts_embed::archive` (the
//! personalization model archives).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use std::path::PathBuf;

/// The fixture's temp dir, its own per test.
struct Fixture {
    temp_dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let temp_dir = std::env::temp_dir().join("ts-v31-tests").join(format!("archive_utils_test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("temp dir");
        Fixture { temp_dir }
    }

    /// `create_test_tar_gz()`: `test.txt` packed with `tar -czf`.
    fn create_test_tar_gz(&self) -> PathBuf {
        std::fs::write(self.temp_dir.join("test.txt"), "This is a test file content.").expect("write");
        let archive = self.temp_dir.join("test.tar.gz");
        let ok = std::process::Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(&self.temp_dir).arg("test.txt").status().expect("tar");
        assert!(ok.success());
        archive
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp_dir);
    }
}

/// `ArchiveUtils::extract_tar_gz_from_file(archive, dest)`.
fn extract_tar_gz_from_file(archive: &std::path::Path, dest: &std::path::Path) -> bool {
    std::fs::read(archive).is_ok_and(|data| ts_embed::archive::extract(&data, dest).is_ok())
}
