//! Index snapshots, so a restart loads the index instead of rebuilding it from every stored document
//! (v31 rebuilds on every start: 48 minutes for 8.85M documents).
//!
//! - `<data-dir>/index/<collection id>.idx` holds the whole index of a collection (`Index::save`) as of a
//!   snapshot epoch, with the next sequence id at that moment. Vector fields keep their f32 vectors in
//!   `<data-dir>/vectors`; the snapshot records how many of them it covers.
//! - After a snapshot, the first change to a document the snapshot holds (update, upsert, delete) also
//!   writes the stored version as it was, its pre-image (`<id>_$PI_<epoch>_<seq_id>`), in the same RocksDB
//!   batch as the change.
//! - At start: the snapshot is loaded; each pre-image is taken out of the index and the document's current
//!   version (if any) indexed; documents created after the snapshot are indexed. This holds after a crash
//!   too, since pre-images and documents are written together.
//! - A snapshot is written at shutdown and, checked every minute (`CollectionManager::snapshot_if_needed`), once
//!   something changed and either `snapshot-interval-seconds` passed since the last one (v31's raft snapshot timer,
//!   default an hour) or the changes reached a fixed count: a restart replays at most that, whatever the collection's
//!   size. The old epoch's pre-images are then deleted.
//! - A snapshot from another schema (`fingerprint`) or index format (`FORMAT`) is ignored and the index is
//!   rebuilt.

use roaring::RoaringBitmap;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};
use ts_index::Index;

/// Bump when the index layout or what gets indexed changes: older snapshots are then rebuilt.
pub const FORMAT: u32 = 11;
const MAGIC: &[u8; 8] = b"TSRSNAP1";
const END: &[u8; 8] = b"TSRSNEND";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub fingerprint: u64,
    pub epoch: u64,
    /// The collection's next sequence id when the snapshot was taken.
    pub next_seq: u32,
    pub num_documents: u64,
}

/// FNV-1a 64 of the collection meta (fields, settings) and the index format: a snapshot only loads into the schema
/// and index format that wrote it. The release does not count (it did: any version bump rebuilt every collection from
/// the store at start); a change of what the index holds bumps `FORMAT`.
pub fn fingerprint(meta_json: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in FORMAT.to_le_bytes().iter().chain(meta_json.as_bytes()) {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// What a collection's index started from and what changed since.
#[derive(Debug, Default)]
pub struct SnapshotState {
    /// 0 until the first snapshot.
    pub epoch: u64,
    pub base_next_seq: u32,
    /// Documents whose pre-image this epoch already has.
    pub pre_imaged: RoaringBitmap,
    /// Documents written or deleted since the snapshot.
    pub changes: u64,
    /// When the snapshot was cut (as of a restart: when its file was written); None until the first.
    pub taken: Option<SystemTime>,
    /// The snapshot being written, while it is: writes go on meanwhile, and each first change to a document it
    /// holds saves that document's pre-image for it too.
    pub window: Option<Window>,
}

/// A snapshot being written (`SnapshotState::window`): its epoch, the next sequence id at its cut, and the documents
/// whose pre-image it already has.
#[derive(Debug)]
pub struct Window {
    pub epoch: u64,
    pub base_next_seq: u32,
    pub pre_imaged: RoaringBitmap,
    pub taken: SystemTime,
}

impl SnapshotState {
    /// Which pre-images a change to the stored document `seq_id` must also save: the current snapshot's, and the one
    /// being written's.
    pub fn pre_images_needed(&self, seq_id: u32) -> (bool, bool) {
        let current = self.epoch > 0 && seq_id < self.base_next_seq && !self.pre_imaged.contains(seq_id);
        let window = self.window.as_ref().is_some_and(|w| seq_id < w.base_next_seq && !w.pre_imaged.contains(seq_id));
        (current, window)
    }

    /// How long ago the snapshot was cut; None without one. A clock set back reads as just now.
    pub fn age(&self) -> Option<Duration> {
        self.taken.map(|t| t.elapsed().unwrap_or_default())
    }
}

/// The directory of a snapshot's text segment files (`<collection id>.seg` next to `<collection id>.idx`).
pub fn seg_dir(path: &Path) -> std::path::PathBuf {
    path.with_extension("seg")
}

/// Writes the snapshot through a temporary file, synced, then renamed over `path`. The sealed text segments go to
/// files of their own in `seg_dir(path)` (those not in one yet; the others are referred to), and the files no
/// snapshot refers to any more are removed. Answers the segment files it wrote (`SegFiles::map_written`).
pub fn write(path: &Path, header: &Header, ix: &Index) -> io::Result<ts_index::text::SegFiles> {
    use ts_index::persist::*;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut files = ts_index::text::SegFiles::new(seg_dir(path), format!("{:x}-", header.epoch));
    let tmp = path.with_extension("idx.tmp");
    let file = std::fs::File::create(&tmp)?;
    let mut w = BufWriter::with_capacity(8 << 20, file);
    w.write_all(MAGIC)?;
    put_u32(&mut w, FORMAT)?;
    put_u64(&mut w, header.fingerprint)?;
    put_u64(&mut w, header.epoch)?;
    put_u32(&mut w, header.next_seq)?;
    put_u64(&mut w, header.num_documents)?;
    ix.save_with_files(&mut w, &mut files)?;
    w.write_all(END)?;
    let file = w.into_inner().map_err(std::io::IntoInnerError::into_error)?;
    file.sync_all()?;
    drop(file);
    files.sync_dir()?;
    std::fs::rename(&tmp, path)?;
    if let Some(dir) = path.parent() {
        std::fs::File::open(dir)?.sync_all()?;
    }
    files.remove_unreferenced()?;
    Ok(files)
}

/// The header of the snapshot at `path`, if it is one of this format.
pub fn read_header(path: &Path) -> io::Result<Header> {
    let mut r = BufReader::new(std::fs::File::open(path)?);
    read_header_from(&mut r)
}

fn read_header_from(r: &mut dyn Read) -> io::Result<Header> {
    use ts_index::persist::*;
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic)?;
    if &magic != MAGIC || get_u32(r)? != FORMAT {
        return Err(bad("not an index snapshot of this format"));
    }
    Ok(Header { fingerprint: get_u64(r)?, epoch: get_u64(r)?, next_seq: get_u32(r)?, num_documents: get_u64(r)? })
}

/// Reads the snapshot at `path`, mapped: the posting blocks stay in the mapping (D1: in the page cache rather than
/// the heap); its vector fields map their f32 files from `vector_dir`.
pub fn read(path: &Path, vector_dir: Option<std::path::PathBuf>) -> io::Result<(Header, Index)> {
    let mut r = ts_index::persist::Source::map_file(path)?;
    let header = read_header_from(&mut r)?;
    let ix = Index::load(&mut r, vector_dir, Some(&seg_dir(path)))?;
    let mut end = [0u8; 8];
    r.read_exact(&mut end)?;
    if &end != END {
        return Err(ts_index::persist::bad("the snapshot does not end where it should"));
    }
    Ok((header, ix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_round_trip_and_rejects() {
        let dir = std::env::temp_dir().join(format!("ts-engine-snap-{}", std::process::id()));
        let path = dir.join("3.idx");
        let h = Header { fingerprint: fingerprint("{}"), epoch: 4, next_seq: 99, num_documents: 7 };
        write(&path, &h, &Index::new()).expect("write");
        assert_eq!(read_header(&path).expect("header"), h);
        let (h2, ix) = read(&path, None).expect("read");
        assert_eq!((h2, ix.num_docs()), (h, 0));
        std::fs::write(&path, b"garbage!").expect("overwrite");
        assert!(read(&path, None).is_err());
        assert_ne!(fingerprint("{\"a\":1}"), fingerprint("{\"a\":2}"));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_restart_after_a_crash_matches_a_rebuild() {
        use crate::{CollectionManager, ImportOptions, IndexOperation};
        use serde_json::json;
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("ts-engine-replay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = || {
            let store =
                Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(&dir)).expect("open")
        };
        let doc = |i: u32, title: &str| {
            json!({"id": i.to_string(), "title": title, "n": i % 9, "tags": [format!("t{}", i % 5), "all"], "v": [f64::from(i % 4), 1.0, f64::from(i % 3)]})
                .to_string()
        };
        let canonical = |m: &CollectionManager| {
            let c = m.get("c").expect("collection");
            (c.num_documents(), c.index().canonical())
        };
        {
            let m = open();
            m.create(json!({"name": "c", "fields": [
                {"name": "title", "type": "string"},
                {"name": "n", "type": "int32", "facet": true},
                {"name": "tags", "type": "string[]", "facet": true},
                {"name": "v", "type": "float[]", "num_dim": 3}]}))
                .expect("create");
            let c = m.get("c").expect("collection");
            let import = |lines: Vec<String>, action: &str| {
                let mut lines = lines;
                let opts = ImportOptions::new(IndexOperation::parse(action));
                c.add_many(&mut lines, "", &opts, &m);
                for l in &lines {
                    assert!(l.contains("\"success\":true"), "{l}");
                }
            };
            import((0..500).map(|i| doc(i, &format!("story {i} about rates"))).collect(), "create");
            m.snapshot_all();
            // After the snapshot: updates, upserts, deletes, new documents, one document changed twice.
            import(
                (0..500)
                    .step_by(7)
                    .map(|i| json!({"id": i.to_string(), "title": format!("revised {i} pears")}).to_string())
                    .collect(),
                "update",
            );
            import((0..500).step_by(11).map(|i| doc(i, &format!("upserted {i} plums"))).collect(), "upsert");
            for i in (0..500).step_by(13) {
                c.remove(&i.to_string(), &m).expect("remove");
            }
            import((500..560).map(|i| doc(i, &format!("new {i} after the snapshot"))).collect(), "create");
            import(vec![json!({"id": "3", "title": "third change"}).to_string()], "update");
            import(vec![json!({"id": "3", "title": "fourth change", "tags": ["x"]}).to_string()], "update");
            assert!(c.changes_since_snapshot() > 100);
            // A crash: no snapshot at the end.
        }
        let replayed = canonical(&open());
        // The same store indexed from scratch.
        std::fs::remove_dir_all(dir.join("index")).expect("drop the snapshot");
        let rebuilt = canonical(&open());
        assert_eq!(replayed.0, 500 - 39 + 60);
        assert_eq!(replayed.0, rebuilt.0);
        let (a, b) = (&replayed.1, &rebuilt.1);
        let diff: Vec<&String> =
            a.iter().filter(|l| !b.contains(l)).chain(b.iter().filter(|l| !a.contains(l))).take(10).collect();
        assert!(diff.is_empty(), "replayed vs rebuilt differ: {diff:?}");
        // And a clean restart from the snapshot the rebuild wrote.
        assert_eq!(canonical(&open()), rebuilt);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A restart replays the changes since the last snapshot, and the snapshot is written again once
    /// `snapshot-interval-seconds` passed since it: its age goes on from its file across restarts, so changes replayed at
    /// one start are not replayed again at every later one (they were, until 2% of the documents had changed).
    #[test]
    fn a_restart_replays_only_the_changes_since_the_interval() {
        use crate::{CollectionManager, ImportOptions, IndexOperation};
        use serde_json::json;
        use std::sync::Arc;
        use std::time::{Duration, SystemTime};
        let dir = std::env::temp_dir().join(format!("ts-engine-interval-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = || {
            let store =
                Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(&dir)).expect("open")
        };
        let import = |m: &CollectionManager, from: u32, to: u32| {
            let c = m.get("c").expect("collection");
            let mut lines: Vec<String> = (from..to)
                .map(|i| json!({"id": i.to_string(), "title": format!("story {i}"), "n": i}).to_string())
                .collect();
            c.add_many(&mut lines, "", &ImportOptions::new(IndexOperation::parse("upsert")), m);
            for l in &lines {
                assert!(l.contains("\"success\":true"), "{l}");
            }
        };
        let idx = dir.join("index").join("0.idx");
        let epoch = || read_header(&idx).expect("snapshot").epoch;
        let age_file = |by: Duration| {
            let f = std::fs::File::options().write(true).open(&idx).expect("snapshot file");
            f.set_modified(SystemTime::now() - by).expect("mtime");
        };
        let (hour, min) = (Duration::from_secs(3600), Duration::from_secs(60));
        let canonical = |m: &CollectionManager| {
            let c = m.get("c").expect("collection");
            (c.num_documents(), c.index().canonical())
        };
        let live = {
            let m = open();
            m.create(json!({"name": "c", "fields": [
                {"name": "title", "type": "string"},
                {"name": "n", "type": "int32", "facet": true}]}))
                .expect("create");
            // A collection with no snapshot yet gets one at the first check after a change.
            import(&m, 0, 200);
            m.snapshot_if_needed(hour);
            assert_eq!(epoch(), 1);
            import(&m, 150, 230);
            // Within the interval: no snapshot.
            m.snapshot_if_needed(hour);
            assert_eq!((epoch(), m.get("c").expect("collection").changes_since_snapshot()), (1, 80));
            canonical(&m)
            // A crash (SIGKILL before the shutdown snapshot is written).
        };
        // The snapshot was written 59 minutes before the restart: the restart replays the 80 changes, and the
        // first check after it does not snapshot.
        age_file(59 * min);
        {
            let m = open();
            assert_eq!(canonical(&m), live);
            let c = m.get("c").expect("collection");
            assert_eq!(c.changes_since_snapshot(), 80);
            assert!(c.snapshot_age().expect("age") >= 59 * min);
            m.snapshot_if_needed(hour);
            assert_eq!(epoch(), 1);
            import(&m, 300, 310);
        }
        // Two minutes later (the snapshot now 61 minutes old): the next restart replays both restarts' changes,
        // and the first check snapshots them.
        age_file(61 * min);
        {
            let m = open();
            let c = m.get("c").expect("collection");
            assert_eq!(c.changes_since_snapshot(), 90);
            m.snapshot_if_needed(hour);
            assert_eq!((epoch(), c.changes_since_snapshot()), (2, 0));
            assert!(c.snapshot_age().expect("age") < min);
            import(&m, 400, 405);
        }
        // So the restart after that replays only what changed since.
        let m = open();
        assert_eq!(m.get("c").expect("collection").changes_since_snapshot(), 5);
        assert_eq!(m.get("c").expect("collection").num_documents(), 230 + 10 + 5);
        drop(m);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A delete by filter (the documents' text postings taken out together, their vectors not read, their
    /// pre-images written with zero vectors) leaves the index a rebuild of the store makes, before and after a crash.
    #[test]
    fn a_delete_by_filter_after_a_crash_matches_a_rebuild() {
        use crate::{CollectionManager, ImportOptions, IndexOperation};
        use serde_json::json;
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("ts-engine-delete-replay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = || {
            let store =
                Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(&dir)).expect("open")
        };
        let doc = |i: u32, title: &str| {
            json!({"id": i.to_string(), "title": title, "secret": format!("hidden {} words words", i % 7), "n": i % 9,
                "tags": [format!("t{}", i % 5), "all"], "meta": {"kind": format!("k{}", i % 3)},
                "v": [f64::from(i % 4), 1.0, f64::from(i % 3)]})
            .to_string()
        };
        let canonical = |m: &CollectionManager| {
            let c = m.get("c").expect("collection");
            let ix = c.index();
            // Each term's count (its deleted entries taken off) is the number of its live entries.
            for (name, tf) in &ix.text {
                for (term, p) in tf.iter() {
                    let mut live = 0;
                    p.for_each(|_, _| live += 1);
                    assert_eq!(p.len(), live, "{name} {term}");
                }
            }
            (c.num_documents(), ix.canonical())
        };
        let import = |m: &CollectionManager, lines: Vec<String>, action: &str| {
            let c = m.get("c").expect("collection");
            let mut lines = lines;
            c.add_many(&mut lines, "", &ImportOptions::new(IndexOperation::parse(action)), m);
            for l in &lines {
                assert!(l.contains("\"success\":true"), "{l}");
            }
        };
        let live = {
            let m = open();
            m.create(json!({"name": "c", "enable_nested_fields": true, "fields": [
                {"name": "title", "type": "string"},
                {"name": "secret", "type": "string", "store": false},
                {"name": "n", "type": "int32", "facet": true},
                {"name": "tags", "type": "string[]", "facet": true},
                {"name": "meta", "type": "object"},
                {"name": "meta.kind", "type": "string", "facet": true},
                {"name": "v", "type": "float[]", "num_dim": 3}]}))
                .expect("create");
            import(&m, (0..500).map(|i| doc(i, &format!("rates story {i} about rates and rates"))).collect(), "create");
            m.snapshot_all();
            // Some of the documents to delete changed since the snapshot (their pre-images already written).
            import(&m, (0..500).step_by(10).map(|i| doc(i, &format!("revised {i} pears pears"))).collect(), "upsert");
            let c = m.get("c").expect("collection");
            let ids = c.filter_ids("n:<4", &m, true).expect("filter");
            let mut st = crate::deletion::DeletionState::new(&ids);
            while !crate::deletion::stateful_remove_docs(&c, &mut st, 37, &m).expect("delete") {}
            assert_eq!(st.num_removed, ids.len() as usize);
            assert_eq!(c.num_documents(), 500 - ids.len());
            canonical(&m)
            // A crash: no snapshot at the end.
        };
        let replayed = canonical(&open());
        assert_eq!(replayed, live);
        std::fs::remove_dir_all(dir.join("index")).expect("drop the snapshot");
        let rebuilt = canonical(&open());
        let (a, b) = (&replayed.1, &rebuilt.1);
        let diff: Vec<&String> =
            a.iter().filter(|l| !b.contains(l)).chain(b.iter().filter(|l| !a.contains(l))).take(10).collect();
        assert!(diff.is_empty(), "replayed vs rebuilt differ: {diff:?}");
        assert_eq!(replayed.0, rebuilt.0);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A truncate (the index's next version an empty one, the store emptied without parsing a document) leaves what
    /// an empty collection holds: every stored document counted, their ids free again (vectors too), and a restart
    /// after a crash (the snapshot from before, the pre-images) matches a rebuild.
    #[test]
    fn a_truncate_leaves_an_empty_collection_across_a_restart() {
        use crate::{CollectionManager, ImportOptions, IndexOperation};
        use serde_json::json;
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("ts-engine-truncate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = || {
            let store =
                Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
            CollectionManager::open(store, Some(&dir)).expect("open")
        };
        let doc = |i: u32, title: &str| {
            json!({"id": i.to_string(), "title": title, "n": i % 9, "tags": [format!("t{}", i % 5), "all"], "v": [f64::from(i % 4), 1.0, f64::from(i % 3)]})
                .to_string()
        };
        let canonical = |m: &CollectionManager| {
            let c = m.get("c").expect("collection");
            (c.num_documents(), c.index().canonical())
        };
        let import = |m: &CollectionManager, lines: Vec<String>| {
            let c = m.get("c").expect("collection");
            let mut lines = lines;
            c.add_many(&mut lines, "", &ImportOptions::new(IndexOperation::parse("create")), m);
            for l in &lines {
                assert!(l.contains("\"success\":true"), "{l}");
            }
        };
        let empty = {
            let m = open();
            m.create(json!({"name": "c", "fields": [
                {"name": "title", "type": "string"},
                {"name": "n", "type": "int32", "facet": true},
                {"name": "tags", "type": "string[]", "facet": true},
                {"name": "v", "type": "float[]", "num_dim": 3}]}))
                .expect("create");
            let empty = canonical(&m);
            import(&m, (0..500).map(|i| doc(i, &format!("story {i} about rates"))).collect());
            m.snapshot_all();
            import(&m, (500..560).map(|i| doc(i, &format!("new {i} after the snapshot"))).collect());
            let c = m.get("c").expect("collection");
            assert_eq!(c.remove_all_docs(&m), 560);
            assert_eq!(canonical(&m), empty);
            assert_eq!(c.remove_all_docs(&m), 0);
            // The ids are free: the same ones go in again, with their vectors.
            import(&m, (0..50).map(|i| doc(i, &format!("again {i}"))).collect());
            assert_eq!(c.num_documents(), 50);
            empty
            // A crash: no snapshot at the end.
        };
        let replayed = canonical(&open());
        assert_eq!(replayed.0, 50);
        std::fs::remove_dir_all(dir.join("index")).expect("drop the snapshot");
        let rebuilt = canonical(&open());
        assert_eq!(replayed, rebuilt);
        // Truncated again after the restart: as empty as before the first import.
        {
            let m = open();
            assert_eq!(m.get("c").expect("collection").remove_all_docs(&m), 50);
            assert_eq!(canonical(&m), empty);
        }
        assert_eq!(canonical(&open()), empty);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
