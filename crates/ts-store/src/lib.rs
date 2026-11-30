//! Documents and metadata in RocksDB, with v31's options and key layout (src/store.cpp, include/store.h,
//! src/collection.cpp:6999–7113), so a v31 data dir (`<data_dir>/db`) opens as is.
//!
//! Keys:
//! - `$CI`: next collection id (decimal string)
//! - `$CM_<name>`: collection meta JSON
//! - `$CS_<name>`: next sequence id (4-byte big-endian)
//! - `<collection_id>_$SI_<seq_id as 4-byte big-endian>`: document JSON
//! - `<collection_id>_$DI_<doc id>`: sequence id (decimal string)
//! - `<collection_id>_$PI_<epoch>_<seq_id>`: a document's pre-image for the index snapshot (not in v31)

use anyhow::{Context, Result};
use rocksdb::{DB, Direction, IteratorMode, MergeOperands, Options, ReadOptions, WriteBatch, WriteOptions};
use std::path::Path;

pub mod keys {
    pub const NEXT_COLLECTION_ID_KEY: &str = "$CI";
    pub const SYMLINK_PREFIX: &str = "$SL";
    pub const PRESET_PREFIX: &str = "$PS";
    pub const COLLECTION_META_PREFIX: &str = "$CM";
    pub const COLLECTION_NEXT_SEQ_PREFIX: &str = "$CS";
    pub const SEQ_ID_PREFIX: &str = "$SI";
    pub const DOC_ID_PREFIX: &str = "$DI";

    /// v31 `StringUtils::serialize_uint32_t`: 4 bytes, big-endian, so keys sort by number.
    pub fn serialize_u32(n: u32) -> [u8; 4] {
        n.to_be_bytes()
    }

    pub fn deserialize_u32(b: &[u8]) -> u32 {
        let mut a = [0u8; 4];
        let n = b.len().min(4);
        a[..n].copy_from_slice(&b[..n]);
        u32::from_be_bytes(a)
    }

    pub fn meta_key(collection: &str) -> String {
        format!("{COLLECTION_META_PREFIX}_{collection}")
    }

    pub fn next_seq_id_key(collection: &str) -> String {
        format!("{COLLECTION_NEXT_SEQ_PREFIX}_{collection}")
    }

    pub fn seq_id_prefix(collection_id: u32) -> String {
        format!("{collection_id}_{SEQ_ID_PREFIX}")
    }

    pub fn seq_id_key(collection_id: u32, seq_id: u32) -> Vec<u8> {
        let mut k = format!("{}_", seq_id_prefix(collection_id)).into_bytes();
        k.extend_from_slice(&serialize_u32(seq_id));
        k
    }

    pub fn doc_id_key(collection_id: u32, doc_id: &str) -> String {
        format!("{collection_id}_{DOC_ID_PREFIX}_{doc_id}")
    }

    pub fn preset_key(name: &str) -> String {
        format!("{PRESET_PREFIX}_{name}")
    }

    pub fn symlink_key(name: &str) -> String {
        format!("{SYMLINK_PREFIX}_{name}")
    }

    /// Not in v31: a document's `store: false` values the index needs to take out again (its fields that are not
    /// vectors or geo shapes), next to the document, never returned (typesense#2434).
    pub const UNSTORED_PREFIX: &str = "$NS";

    /// `<collection_id>_$NS_`: every kept `store: false` record of a collection.
    pub fn unstored_prefix(collection_id: u32) -> String {
        format!("{collection_id}_{UNSTORED_PREFIX}_")
    }

    /// `<collection_id>_$NS_<seq_id, 4 bytes BE>`.
    pub fn unstored_key(collection_id: u32, seq_id: u32) -> Vec<u8> {
        let mut k = unstored_prefix(collection_id).into_bytes();
        k.extend_from_slice(&serialize_u32(seq_id));
        k
    }

    /// Not in v31: the sequence ids of a collection's stored documents left out of its index because they no longer
    /// validate (a serialized roaring bitmap; absent when there are none: typesense#3066).
    pub const UNINDEXED_PREFIX: &str = "$UX";

    /// `<collection_id>_$UX`.
    pub fn unindexed_key(collection_id: u32) -> String {
        format!("{collection_id}_{UNINDEXED_PREFIX}")
    }

    /// Pre-images (not in v31): the stored version of a document as the index snapshot holds it, saved on
    /// its first change after that snapshot, so a restart can take it out of the loaded index.
    pub const PRE_IMAGE_PREFIX: &str = "$PI";

    /// `<collection_id>_$PI_`: every pre-image of a collection.
    pub fn pre_image_prefix(collection_id: u32) -> String {
        format!("{collection_id}_{PRE_IMAGE_PREFIX}_")
    }

    /// `<collection_id>_$PI_<epoch, 8 bytes BE>_`: the pre-images of one snapshot epoch.
    pub fn pre_image_epoch_prefix(collection_id: u32, epoch: u64) -> Vec<u8> {
        let mut k = pre_image_prefix(collection_id).into_bytes();
        k.extend_from_slice(&epoch.to_be_bytes());
        k.push(b'_');
        k
    }

    pub fn pre_image_key(collection_id: u32, epoch: u64, seq_id: u32) -> Vec<u8> {
        let mut k = pre_image_epoch_prefix(collection_id, epoch);
        k.extend_from_slice(&serialize_u32(seq_id));
        k
    }
}

/// One stored key and its value.
pub type KeyValue = (Box<[u8]>, Box<[u8]>);

pub struct StoreOptions {
    pub write_buffer_size: usize,
    pub max_write_buffer_number: i32,
    pub max_log_file_size: usize,
    pub keep_log_file_num: usize,
    pub wal_ttl_secs: u64,
    pub wal_size_mb: u64,
    pub disable_wal: bool,
}

impl Default for StoreOptions {
    /// v31 defaults (src/tsconfig: `db-write-buffer-size` 4 MB, `db-max-write-buffer-number` 2,
    /// `db-max-log-file-size` 4 MB, `db-keep-log-file-num` 5; WAL ttl/size from the raft config).
    fn default() -> Self {
        Self {
            write_buffer_size: 4 * 1024 * 1024,
            max_write_buffer_number: 2,
            max_log_file_size: 4 * 1024 * 1024,
            keep_log_file_num: 5,
            wal_ttl_secs: 0,
            wal_size_mb: 0,
            disable_wal: false,
        }
    }
}

/// v31 `UInt64AddOperator` (include/store.h:28): despite the name, values are 4-byte big-endian u32 counters.
fn uint64_add(_key: &[u8], existing: Option<&[u8]>, operands: &MergeOperands) -> Option<Vec<u8>> {
    let mut total = existing.map_or(0, keys::deserialize_u32);
    for op in operands {
        total = total.wrapping_add(keys::deserialize_u32(op));
    }
    Some(keys::serialize_u32(total).to_vec())
}

pub struct Store {
    db: DB,
    write_opts: WriteOptions,
    /// Fault injection for tests (`refuse_writes`): every write fails, as when the disk or the open-file limit
    /// is exhausted.
    refuse_writes: std::sync::atomic::AtomicBool,
}

impl Store {
    pub fn open(path: &Path, o: &StoreOptions) -> Result<Self> {
        Self::open_inner(path, o, None)
    }

    /// v31's `Store(dir, …, ttl)` with a TTL: entries older than `ttl_secs` go at compaction (RocksDB
    /// `DBWithTTL`, whose value format this keeps: v31's analytics events read back).
    pub fn open_with_ttl(path: &Path, o: &StoreOptions, ttl_secs: u64) -> Result<Self> {
        Self::open_inner(path, o, Some(std::time::Duration::from_secs(ttl_secs)))
    }

    fn open_inner(path: &Path, o: &StoreOptions, ttl: Option<std::time::Duration>) -> Result<Self> {
        let mut opts = Options::default();
        opts.increase_parallelism(std::thread::available_parallelism().map_or(16, |n| n.get() as i32));
        opts.optimize_level_style_compaction(512 * 1024 * 1024);
        opts.create_if_missing(true);
        opts.set_write_buffer_size(o.write_buffer_size);
        opts.set_max_write_buffer_number(o.max_write_buffer_number);
        opts.set_merge_operator_associative("UInt64AddOperator", uint64_add);
        opts.set_compression_type(rocksdb::DBCompressionType::Snappy);
        // Whole-key bloom filters, 10 bits a key (~1% false positives, ~50 MB for 40M keys, held with
        // the open files): a point read skips the files that cannot hold its key instead of reading a data block of
        // each. v31's store has none, so a document read that missed the page cache could cost a disk read on
        // several levels (a 73 GB store on a 31 GB machine). Files written from now on (flushes,
        // compactions) carry them; v31's files get them as compactions rewrite them.
        let mut table = rocksdb::BlockBasedOptions::default();
        table.set_bloom_filter(10.0, false);
        opts.set_block_based_table_factory(&table);
        opts.set_max_log_file_size(o.max_log_file_size);
        opts.set_keep_log_file_num(o.keep_log_file_num);
        opts.set_wal_ttl_seconds(o.wal_ttl_secs);
        opts.set_wal_size_limit_mb(o.wal_size_mb);
        // The default column family opened by name, with the same options, so it has a handle (`get_many`).
        let default_cf = || rocksdb::ColumnFamilyDescriptor::new(rocksdb::DEFAULT_COLUMN_FAMILY_NAME, opts.clone());
        let db = match ttl {
            Some(ttl) => DB::open_cf_descriptors_with_ttl(&opts, path, [default_cf()], ttl),
            None => DB::open_cf_descriptors(&opts, path, [default_cf()]),
        }
        .with_context(|| format!("open rocksdb at {}", path.display()))?;
        let mut write_opts = WriteOptions::default();
        write_opts.disable_wal(o.disable_wal);
        Ok(Self { db, write_opts, refuse_writes: std::sync::atomic::AtomicBool::new(false) })
    }

    pub fn get(&self, key: impl AsRef<[u8]>) -> Result<Option<Vec<u8>>> {
        Ok(self.db.get(key)?)
    }

    /// What `get` gives for each of `keys` (ascending), read as one batch (RocksDB's batched `MultiGet`: the keys
    /// that fall in one file share its index search and block reads); each value is handed to `f` where it was read,
    /// without a copy. `f` gets each key's index.
    pub fn get_many(&self, keys: &[Vec<u8>], mut f: impl FnMut(usize, Option<&[u8]>)) -> Result<()> {
        let cf = self.db.cf_handle(rocksdb::DEFAULT_COLUMN_FAMILY_NAME).context("the default column family")?;
        for (i, r) in self.db.batched_multi_get_cf(cf, keys.iter(), true).into_iter().enumerate() {
            f(i, r?.as_deref());
        }
        Ok(())
    }

    /// v31 `Store::get_last_N_values`: up to `n` values whose keys start with `prefix`, the last key first
    /// (`SeekForPrev(prefix + "~")`, then backwards).
    pub fn last_n_values(&self, prefix: &str, n: usize) -> Result<Vec<Vec<u8>>> {
        let start = format!("{prefix}~");
        let mut out = Vec::new();
        for kv in self.db.iterator(IteratorMode::From(start.as_bytes(), Direction::Reverse)) {
            if out.len() >= n {
                break;
            }
            let (k, v) = kv?;
            if !k.starts_with(prefix.as_bytes()) {
                break;
            }
            out.push(v.to_vec());
        }
        Ok(out)
    }

    pub fn get_string(&self, key: impl AsRef<[u8]>) -> Result<Option<String>> {
        Ok(self.get(key)?.map(|v| String::from_utf8_lossy(&v).into_owned()))
    }

    pub fn contains(&self, key: impl AsRef<[u8]>) -> Result<bool> {
        Ok(self.db.get_pinned(key)?.is_some())
    }

    pub fn insert(&self, key: impl AsRef<[u8]>, value: impl AsRef<[u8]>) -> Result<()> {
        self.writable()?;
        Ok(self.db.put_opt(key, value, &self.write_opts)?)
    }

    pub fn remove(&self, key: impl AsRef<[u8]>) -> Result<()> {
        self.writable()?;
        Ok(self.db.delete_opt(key, &self.write_opts)?)
    }

    pub fn write(&self, batch: WriteBatch) -> Result<()> {
        self.writable()?;
        Ok(self.db.write_opt(batch, &self.write_opts)?)
    }

    /// For tests: from now on every write fails (`on`), or writes work again, so a test can check what a write the
    /// store refuses leaves behind.
    pub fn refuse_writes(&self, on: bool) {
        self.refuse_writes.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    fn writable(&self) -> Result<()> {
        if self.refuse_writes.load(std::sync::atomic::Ordering::Relaxed) {
            anyhow::bail!("IO error: the store refuses writes (fault injection)");
        }
        Ok(())
    }

    /// Key/value pairs whose key starts with `prefix`, in key order.
    pub fn scan_prefix(&self, prefix: impl Into<Vec<u8>>) -> impl Iterator<Item = Result<KeyValue>> + '_ {
        let prefix: Vec<u8> = prefix.into();
        let ro = prefix_bounded(&prefix);
        let start = prefix.clone();
        self.db
            .iterator_opt(IteratorMode::From(&start, Direction::Forward), ro)
            .map(|r| r.map_err(anyhow::Error::from))
            .take_while(move |r| r.as_ref().map_or(true, |(k, _)| k.starts_with(&prefix)))
    }

    /// `scan_prefix` for a walk that reads its blocks once (a truncate): they are not kept in the block cache, where
    /// they would push out the blocks reads use and grow the process by the cache's size (a truncate of 10k
    /// documents: +10 to +14 MB).
    pub fn scan_prefix_once(&self, prefix: impl Into<Vec<u8>>) -> impl Iterator<Item = Result<KeyValue>> + '_ {
        let prefix: Vec<u8> = prefix.into();
        let mut ro = prefix_bounded(&prefix);
        ro.fill_cache(false);
        let start = prefix.clone();
        self.db
            .iterator_opt(IteratorMode::From(&start, Direction::Forward), ro)
            .map(|r| r.map_err(anyhow::Error::from))
            .take_while(move |r| r.as_ref().map_or(true, |(k, _)| k.starts_with(&prefix)))
    }

    /// Key/value pairs from `start` on whose key starts with `prefix`, in key order.
    pub fn scan_from(&self, start: &[u8], prefix: impl Into<Vec<u8>>) -> impl Iterator<Item = Result<KeyValue>> + '_ {
        let prefix: Vec<u8> = prefix.into();
        let ro = prefix_bounded(&prefix);
        let start = start.to_vec();
        self.db
            .iterator_opt(IteratorMode::From(&start, Direction::Forward), ro)
            .map(|r| r.map_err(anyhow::Error::from))
            .take_while(move |r| r.as_ref().map_or(true, |(k, _)| k.starts_with(&prefix)))
    }

    /// Removes keys in [from, to), as v31 `Store::delete_range`.
    pub fn delete_range(&self, from: &[u8], to: &[u8]) -> Result<()> {
        let mut b = WriteBatch::default();
        b.delete_range(from, to);
        self.write(b)
    }

    pub fn flush(&self) -> Result<()> {
        Ok(self.db.flush()?)
    }

    /// Compacts the keys in [from, to): a range a `delete_range` emptied gives its files back.
    pub fn compact_range(&self, from: &[u8], to: &[u8]) {
        self.db.compact_range(Some(from), Some(to));
    }

    /// Whether any key is in [from, to).
    pub fn any_in_range(&self, from: &[u8], to: &[u8]) -> bool {
        let mut ro = ReadOptions::default();
        ro.set_iterate_upper_bound(to.to_vec());
        self.db.iterator_opt(IteratorMode::From(from, Direction::Forward), ro).next().is_some_and(|r| r.is_ok())
    }

    /// Gives back the disk of [from, to) after a `delete_range` emptied it: the files wholly inside it are dropped
    /// (nothing rewritten). What is left sits in files that hold keys from either side too (the range's edges, and
    /// the newest files, which hold every recent write): a compaction rewrites those whole, so it runs only when they
    /// hold `RECLAIM_COMPACT_FROM` or more of the range; less goes with the compactions that come anyway. Compacting
    /// every drop cost more CPU than v31's whole drop: a freshly written 10k-document collection, 190 ms against 72.
    pub fn reclaim_range(&self, from: &[u8], to: &[u8]) {
        const RECLAIM_COMPACT_FROM: u64 = 32 << 20;
        let _ = self.db.delete_file_in_range(from, to);
        let left = self.db.get_approximate_sizes(&[rocksdb::Range::new(from, to)]).first().copied().unwrap_or(0);
        if left >= RECLAIM_COMPACT_FROM {
            self.db.compact_range(Some(from), Some(to));
        }
    }

    /// v31 `Store::compact_all`: compacts the whole key range.
    pub fn compact_all(&self) {
        self.db.compact_range::<&[u8], &[u8]>(None, None);
    }

    /// A consistent copy of the store at `dir` (which must not exist), as v31's raft snapshot makes
    /// (src/raft_server.cpp:632): files are hard-linked when `dir` is on the same file system.
    pub fn checkpoint(&self, dir: &Path) -> Result<()> {
        let cp = rocksdb::checkpoint::Checkpoint::new(&self.db)?;
        cp.create_checkpoint(dir).with_context(|| format!("checkpoint at {}", dir.display()))
    }

    pub fn db(&self) -> &DB {
        &self.db
    }
}

pub use rocksdb::WriteBatch as Batch;

/// Read options that end an iteration before the keys after `prefix`'s run: up to the next prefix, the last byte that
/// is not 0xFF incremented (none when every byte is 0xFF).
fn prefix_bounded(prefix: &[u8]) -> ReadOptions {
    let mut ro = ReadOptions::default();
    let mut upper = prefix.to_vec();
    while let Some(last) = upper.pop() {
        if last != 0xFF {
            upper.push(last + 1);
            break;
        }
    }
    if !upper.is_empty() {
        ro.set_iterate_upper_bound(upper);
    }
    ro
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_like_v31() {
        assert_eq!(keys::meta_key("books"), "$CM_books");
        assert_eq!(keys::next_seq_id_key("books"), "$CS_books");
        assert_eq!(keys::doc_id_key(7, "abc"), "7_$DI_abc");
        assert_eq!(keys::seq_id_key(7, 258), b"7_$SI_\x00\x00\x01\x02".to_vec());
    }

    #[test]
    fn put_get_scan_merge() {
        let dir = std::env::temp_dir().join(format!("ts-store-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = Store::open(&dir, &StoreOptions::default()).unwrap();
        s.insert(keys::seq_id_key(1, 2), "b").unwrap();
        s.insert(keys::seq_id_key(1, 1), "a").unwrap();
        s.insert(keys::seq_id_key(2, 1), "x").unwrap();
        let vals: Vec<String> =
            s.scan_prefix(keys::seq_id_prefix(1)).map(|r| String::from_utf8(r.unwrap().1.to_vec()).unwrap()).collect();
        assert_eq!(vals, ["a", "b"]);
        s.db().merge(b"cnt", keys::serialize_u32(3)).unwrap();
        s.db().merge(b"cnt", keys::serialize_u32(4)).unwrap();
        assert_eq!(keys::deserialize_u32(&s.get(b"cnt").unwrap().unwrap()), 7);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `get_many` gives what `get` gives key by key: keys in memtables and in flushed files, overwritten, deleted,
    /// missing, merged; and a store opened again (the default column family by name, with the same options: the
    /// merge operator and the bloom filters) reads and merges as before.
    #[test]
    fn a_batched_read_gets_what_point_reads_get() {
        let dir = std::env::temp_dir().join(format!("ts-store-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = Store::open(&dir, &StoreOptions::default()).unwrap();
        for n in 0..3000u32 {
            s.insert(keys::seq_id_key(1, n), format!("v{n}")).unwrap();
        }
        s.flush().unwrap();
        for n in (0..3000u32).step_by(7) {
            s.insert(keys::seq_id_key(1, n), format!("again {n}")).unwrap();
        }
        for n in (0..3000u32).step_by(11) {
            s.remove(keys::seq_id_key(1, n)).unwrap();
        }
        s.db().merge(keys::seq_id_key(1, 5000), keys::serialize_u32(2)).unwrap();
        s.db().merge(keys::seq_id_key(1, 5000), keys::serialize_u32(3)).unwrap();
        let check = |s: &Store| {
            let keys: Vec<Vec<u8>> = (0..3100u32).chain([5000]).map(|n| keys::seq_id_key(1, n)).collect();
            let mut got = vec![None; keys.len()];
            s.get_many(&keys, |i, v| got[i] = v.map(<[u8]>::to_vec)).unwrap();
            let want: Vec<Option<Vec<u8>>> = keys.iter().map(|k| s.get(k).unwrap()).collect();
            assert_eq!(got, want);
            assert_eq!(keys::deserialize_u32(got.last().unwrap().as_ref().unwrap()), 5);
        };
        check(&s);
        drop(s);
        let s = Store::open(&dir, &StoreOptions::default()).unwrap();
        check(&s);
        s.db().merge(keys::seq_id_key(1, 5000), keys::serialize_u32(1)).unwrap();
        assert_eq!(keys::deserialize_u32(&s.get(keys::seq_id_key(1, 5000)).unwrap().unwrap()), 6);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
