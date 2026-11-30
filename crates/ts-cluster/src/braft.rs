//! v31's (and v29's) raft snapshots on disk, as braft writes them, so a data dir moves either way between this
//! server and a C++ Typesense: `state/snapshot/snapshot_<index, 20 digits>/` holding `__raft_snapshot_meta`
//! (braft `LocalSnapshotPbMeta`: last index, term, peers, the files), `db_snapshot/` (the store's RocksDB
//! checkpoint) and `analytics_db_snapshot/` (the analytics events store's), next to `state/meta/raft_meta` (braft
//! `StablePBMeta`: term and vote). Both meta files are braft `ProtoBufFile`s: a 4-byte big-endian length, then the
//! message.
//!
//! What v31 does with them: an on-demand snapshot with `snapshot_path` copies `state/snapshot` and `state/meta` there
//! (raft_server.cpp:1367); a server started on such a dir loads the newest snapshot into its stores
//! (`on_snapshot_load`, raft_server.cpp:828).

use std::io;
use std::path::{Path, PathBuf};

const META_FILE: &str = "__raft_snapshot_meta";
pub const DB_SNAPSHOT: &str = "db_snapshot";
pub const ANALYTICS_DB_SNAPSHOT: &str = "analytics_db_snapshot";
/// This server's index snapshots and vectors that go with `db_snapshot` (left out of braft's file list, so v31
/// neither sends nor needs them).
pub const INDEX: &str = "index";
pub const VECTORS: &str = "vectors";

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn field_varint(out: &mut Vec<u8>, field: u32, v: u64) {
    varint(out, u64::from(field << 3));
    varint(out, v);
}

fn field_bytes(out: &mut Vec<u8>, field: u32, b: &[u8]) {
    varint(out, u64::from(field << 3 | 2));
    varint(out, b.len() as u64);
    out.extend_from_slice(b);
}

/// braft `ProtoBufFile::save`: the length, big-endian, then the message.
fn write_pb_file(path: &Path, msg: &[u8]) -> io::Result<()> {
    let mut data = (msg.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(msg);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &data)?;
    std::fs::rename(&tmp, path)
}

/// The files of a snapshot's sub-directories, as braft lists them (`<dir>/<file>`, files only, sorted).
fn snapshot_files(snapshot_dir: &Path) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    for dir in [DB_SNAPSHOT, ANALYTICS_DB_SNAPSHOT] {
        let Ok(rd) = std::fs::read_dir(snapshot_dir.join(dir)) else { continue };
        for e in rd {
            let e = e?;
            if e.file_type()?.is_file() {
                files.push(format!("{dir}/{}", e.file_name().to_string_lossy()));
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Writes `__raft_snapshot_meta` for the snapshot at `snapshot_dir` (its `db_snapshot` and `analytics_db_snapshot`
/// already in place).
pub fn write_snapshot_meta(snapshot_dir: &Path, index: u64, term: u64, peers: &[String]) -> io::Result<()> {
    let mut meta = Vec::new();
    field_varint(&mut meta, 1, index);
    field_varint(&mut meta, 2, term);
    for p in peers {
        field_bytes(&mut meta, 3, p.as_bytes());
    }
    let mut msg = Vec::new();
    field_bytes(&mut msg, 1, &meta);
    for f in snapshot_files(snapshot_dir)? {
        let mut file = Vec::new();
        field_bytes(&mut file, 1, f.as_bytes());
        // `LocalFileMeta`, empty (no checksum, as v31 adds its files).
        field_bytes(&mut file, 2, &[]);
        field_bytes(&mut msg, 2, &file);
    }
    write_pb_file(&snapshot_dir.join(META_FILE), &msg)
}

/// Writes `state/meta/raft_meta`: the term and the vote.
pub fn write_raft_meta(state_dir: &Path, term: u64, voted_for: &str) -> io::Result<()> {
    let dir = state_dir.join("meta");
    std::fs::create_dir_all(&dir)?;
    let mut msg = Vec::new();
    field_varint(&mut msg, 1, term);
    field_bytes(&mut msg, 2, voted_for.as_bytes());
    write_pb_file(&dir.join("raft_meta"), &msg)
}

/// The directory a braft snapshot of `index` goes in under `state_dir`.
pub fn snapshot_dir(state_dir: &Path, index: u64) -> PathBuf {
    state_dir.join("snapshot").join(format!("snapshot_{index:020}"))
}

/// The newest braft snapshot under `state_dir` (one with `__raft_snapshot_meta`; this server's own raft
/// snapshots, laid out otherwise, are not one).
pub fn latest_snapshot(state_dir: &Path) -> Option<(u64, PathBuf)> {
    let rd = std::fs::read_dir(state_dir.join("snapshot")).ok()?;
    rd.flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let index: u64 = name.strip_prefix("snapshot_")?.parse().ok()?;
            e.path().join(META_FILE).is_file().then(|| (index, e.path()))
        })
        .max_by_key(|(i, _)| *i)
}

/// The other snapshots under `state_dir` removed, so the one at `keep` is the one a server loads, whatever its
/// index (braft keeps the newest by index).
pub fn remove_other_snapshots(state_dir: &Path, keep: &Path) -> io::Result<()> {
    for e in std::fs::read_dir(state_dir.join("snapshot"))? {
        let e = e?;
        if e.path() != keep && e.file_name().to_string_lossy().starts_with("snapshot_") {
            std::fs::remove_dir_all(e.path())?;
        }
    }
    Ok(())
}

/// A data dir without its store but with a braft snapshot (what v31's `snapshot_path` gets, from v31, v29 or this
/// server): the newest snapshot's stores put in place — `db_snapshot` as `<data_dir>/db`, `analytics_db_snapshot`
/// as `analytics_db` when one is configured, and the index snapshots and vectors this server adds (`index/`,
/// `vectors/`) — so the server starts on them (v31 `on_snapshot_load`). The snapshot stays as it was: files
/// RocksDB and the index snapshots never change are hard-linked, the rest copied. Nothing happens when the data
/// dir has a store. True when it installed one.
pub fn install_into_empty(data_dir: &Path, analytics_db: Option<&Path>) -> io::Result<bool> {
    let db = data_dir.join("db");
    if db.join("CURRENT").exists() {
        return Ok(false);
    }
    let Some((index, snap)) = latest_snapshot(&data_dir.join("state")) else { return Ok(false) };
    if !snap.join(DB_SNAPSHOT).join("CURRENT").exists() {
        return Ok(false);
    }
    let mut parts: Vec<(PathBuf, PathBuf)> = [(DB_SNAPSHOT, "db"), (INDEX, INDEX), (VECTORS, VECTORS)]
        .iter()
        .map(|(from, to)| (snap.join(from), data_dir.join(to)))
        .collect();
    if let Some(target) = analytics_db {
        parts.push((snap.join(ANALYTICS_DB_SNAPSHOT), target.to_path_buf()));
    }
    for (from, to) in parts {
        // A part the snapshot lacks leaves none behind either (stale index snapshots would not match the store).
        if to.exists() && (from.exists() || to.parent() == Some(data_dir)) {
            std::fs::remove_dir_all(&to)?;
        }
        if from.exists() {
            crate::snapshot::link_or_copy_tree(&from, &to)?;
        }
    }
    eprintln!("Loaded the raft snapshot at {} (index {index}) into the data dir.", snap.display());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_files_like_braft() {
        let d = tempfile::tempdir().unwrap();
        let snap = snapshot_dir(&d.path().join("state"), 26);
        std::fs::create_dir_all(snap.join(DB_SNAPSHOT)).unwrap();
        std::fs::write(snap.join(DB_SNAPSHOT).join("CURRENT"), b"MANIFEST-1\n").unwrap();
        std::fs::write(snap.join(DB_SNAPSHOT).join("000009.sst"), b"x").unwrap();
        write_snapshot_meta(&snap, 26, 4, &["10.10.168.250:8106:8109".into()]).unwrap();
        let b = std::fs::read(snap.join(META_FILE)).unwrap();
        // As v29 wrote it: length, then meta {index 26, term 4, peer}, then the files sorted, each with an empty meta.
        let mut want = vec![0x0a, 0x1d, 0x08, 0x1a, 0x10, 0x04, 0x1a, 0x17];
        want.extend_from_slice(b"10.10.168.250:8106:8109");
        want.extend_from_slice(&[0x12, 0x1a, 0x0a, 0x16]);
        want.extend_from_slice(b"db_snapshot/000009.sst");
        want.extend_from_slice(&[0x12, 0x00, 0x12, 0x17, 0x0a, 0x13]);
        want.extend_from_slice(b"db_snapshot/CURRENT");
        want.extend_from_slice(&[0x12, 0x00]);
        assert_eq!(&b[..4], &(want.len() as u32).to_be_bytes());
        assert_eq!(&b[4..], &want[..]);
        write_raft_meta(&d.path().join("state"), 4, "10.10.168.250:8106:8109").unwrap();
        let m = std::fs::read(d.path().join("state/meta/raft_meta")).unwrap();
        let mut want = vec![0, 0, 0, 0x1b, 0x08, 0x04, 0x12, 0x17];
        want.extend_from_slice(b"10.10.168.250:8106:8109");
        assert_eq!(m, want);
        assert_eq!(latest_snapshot(&d.path().join("state")).map(|(i, _)| i), Some(26));
    }

    #[test]
    fn a_data_dir_without_a_store_starts_on_the_newest_snapshot() {
        let d = tempfile::tempdir().unwrap();
        let state = d.path().join("state");
        let analytics = d.path().join("analytics_db/db");
        for (index, tag) in [(9u64, "old"), (26, "new")] {
            let snap = snapshot_dir(&state, index);
            for part in [DB_SNAPSHOT, ANALYTICS_DB_SNAPSHOT, INDEX] {
                std::fs::create_dir_all(snap.join(part)).unwrap();
                std::fs::write(snap.join(part).join("CURRENT"), tag).unwrap();
            }
            std::fs::write(snap.join(DB_SNAPSHOT).join("000009.sst"), tag).unwrap();
            write_snapshot_meta(&snap, index, 4, &[]).unwrap();
        }
        // A dir named like one but without braft's meta (this server's own raft snapshots) is not one.
        std::fs::create_dir_all(state.join("snapshot/snapshot_00000000000000000099/data")).unwrap();
        std::fs::create_dir_all(d.path().join("vectors/3")).unwrap();
        assert!(install_into_empty(d.path(), Some(&analytics)).unwrap());
        for f in ["db/CURRENT", "db/000009.sst", "analytics_db/db/CURRENT", "index/CURRENT"] {
            assert_eq!(std::fs::read_to_string(d.path().join(f)).unwrap(), "new", "{f}");
        }
        assert!(!d.path().join("vectors").exists(), "vectors the snapshot lacks do not stay");
        // The snapshot stays as it was when the server writes to its store.
        std::fs::write(d.path().join("db/CURRENT"), "changed").unwrap();
        assert_eq!(std::fs::read_to_string(snapshot_dir(&state, 26).join(DB_SNAPSHOT).join("CURRENT")).unwrap(), "new");
        assert!(!install_into_empty(d.path(), Some(&analytics)).unwrap(), "a data dir with a store is left alone");
        remove_other_snapshots(&state, &snapshot_dir(&state, 26)).unwrap();
        let left: Vec<_> = std::fs::read_dir(state.join("snapshot")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, vec![std::ffi::OsString::from("snapshot_00000000000000000026")]);
    }
}
