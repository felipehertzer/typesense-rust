#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ts_auth::AuthManager;
use ts_store::{Store, StoreOptions};

/// A RocksDB store in a fresh temp dir, removed on drop.
pub struct TempStore {
    pub dir: PathBuf,
    pub store: Arc<Store>,
}

impl TempStore {
    pub fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ts-auth-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self::open(dir)
    }

    pub fn open(dir: PathBuf) -> Self {
        let store = Arc::new(Store::open(&dir, &StoreOptions::default()).unwrap());
        Self { dir, store }
    }

    pub fn auth(&self, bootstrap: &str) -> AuthManager {
        AuthManager::open(self.store.clone(), bootstrap).unwrap()
    }
}

impl Drop for TempStore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

pub fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(std::string::ToString::to_string).collect()
}

pub const FUTURE_TS: u64 = 64723363199;

pub fn key(value: &str, description: &str, actions: &[&str], collections: &[&str], expires_at: u64) -> ts_auth::ApiKey {
    ts_auth::ApiKey::new(value, description, strs(actions), strs(collections), expires_at)
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}
