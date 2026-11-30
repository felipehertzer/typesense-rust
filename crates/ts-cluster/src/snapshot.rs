//! Raft snapshots on disk (v31 braft's `<state>/snapshot/snapshot_<index>`): a directory with the data
//! (`data/`: the store's checkpoint, the index snapshots, the vectors) and `meta.json`, sent to a follower as one
//! stream of files.
//!
//! A follower installs a snapshot by restarting on it: the snapshot is marked in `<state>/install`, the process
//! starts again, and before anything opens the data dir [`finish_install`] puts the snapshot's data in place
//! (v31 swaps its store and reloads every collection in the running process).

use crate::types::{LogId, SnapshotMeta};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

pub const SNAPSHOT_DIR: &str = "snapshot";
pub const META: &str = "meta.json";
pub const DATA: &str = "data";
const INSTALL_MARKER: &str = "install";

/// A snapshot's files: what the state machine builds and installs, and the network sends.
#[derive(Debug, Clone)]
pub struct SnapshotFiles {
    pub dir: PathBuf,
}

impl SnapshotFiles {
    pub fn data(&self) -> PathBuf {
        self.dir.join(DATA)
    }
}

pub fn snapshot_name(last: Option<&LogId>) -> String {
    format!("snapshot_{:020}", last.map_or(0, |l| l.index))
}

/// The latest complete snapshot under `<state>/snapshot` (one with its `meta.json`).
pub fn latest(state_dir: &Path) -> io::Result<Option<(SnapshotMeta, SnapshotFiles)>> {
    let root = state_dir.join(SNAPSHOT_DIR);
    let mut names: Vec<String> = match std::fs::read_dir(&root) {
        Ok(rd) => rd
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.starts_with("snapshot_"))
            .collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    names.sort();
    for name in names.iter().rev() {
        let dir = root.join(name);
        if let Ok(text) = std::fs::read(dir.join(META)) {
            let meta: SnapshotMeta = serde_json::from_slice(&text).map_err(io::Error::other)?;
            return Ok(Some((meta, SnapshotFiles { dir })));
        }
    }
    Ok(None)
}

/// A new empty directory under `<state>/snapshot` for a snapshot being built or received.
pub fn temp_dir(state_dir: &Path) -> io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let root = state_dir.join(SNAPSHOT_DIR);
    std::fs::create_dir_all(&root)?;
    loop {
        let dir = root.join(format!("temp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Makes `tmp` the snapshot `meta` names (its `meta.json` written last), the older snapshots and leftovers
/// removed.
pub fn commit(state_dir: &Path, tmp: &Path, meta: &SnapshotMeta) -> io::Result<SnapshotFiles> {
    let root = state_dir.join(SNAPSHOT_DIR);
    let name = snapshot_name(meta.last_log_id.as_ref());
    let dir = root.join(&name);
    // The snapshot in place already (openraft installs the current one again at start).
    if tmp == dir && dir.join(META).exists() {
        return Ok(SnapshotFiles { dir });
    }
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::rename(tmp, &dir)?;
    let mut f = File::create(dir.join(META))?;
    f.write_all(&serde_json::to_vec(meta).map_err(io::Error::other)?)?;
    f.sync_all()?;
    for e in std::fs::read_dir(&root)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let in_use = n.starts_with("temp-") && e.path() != dir;
        if n != name && !in_use {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    Ok(SnapshotFiles { dir })
}

/// Removes the temporary directories a stopped process left behind.
pub fn clean_temp(state_dir: &Path) {
    if let Ok(rd) = std::fs::read_dir(state_dir.join(SNAPSHOT_DIR)) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("temp-") {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

/// Every file under `dir`, relative, in order.
fn files_under(dir: &Path) -> io::Result<Vec<(String, PathBuf, u64)>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)? {
            let e = e?;
            let ft = e.file_type()?;
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                let rel = e.path().strip_prefix(dir).map_err(io::Error::other)?.to_string_lossy().replace('\\', "/");
                out.push((rel, e.path(), e.metadata()?.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The stream a snapshot is sent as: for each file, its relative path (u16 length, UTF-8), its size (u64), its
/// bytes; then a zero length. Files are opened one at a time.
pub struct ArchiveReader {
    files: VecDeque<(String, PathBuf, u64)>,
    header: io::Cursor<Vec<u8>>,
    current: Option<io::Take<File>>,
    done: bool,
}

impl ArchiveReader {
    pub fn new(dir: &Path, prelude: Vec<u8>) -> io::Result<ArchiveReader> {
        let mut header = (prelude.len() as u32).to_be_bytes().to_vec();
        header.extend_from_slice(&prelude);
        Ok(ArchiveReader {
            files: files_under(dir)?.into(),
            header: io::Cursor::new(header),
            current: None,
            done: false,
        })
    }
}

impl Read for ArchiveReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let n = self.header.read(buf)?;
            if n > 0 {
                return Ok(n);
            }
            if let Some(f) = &mut self.current {
                let n = f.read(buf)?;
                if n > 0 {
                    return Ok(n);
                }
                if f.limit() > 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "a snapshot file shrank while it was sent",
                    ));
                }
                self.current = None;
            }
            match self.files.pop_front() {
                Some((rel, path, size)) => {
                    let mut h = Vec::with_capacity(rel.len() + 10);
                    h.extend_from_slice(&(rel.len() as u16).to_be_bytes());
                    h.extend_from_slice(rel.as_bytes());
                    h.extend_from_slice(&size.to_be_bytes());
                    self.header = io::Cursor::new(h);
                    self.current = Some(File::open(path)?.take(size));
                }
                None if !self.done => {
                    self.done = true;
                    self.header = io::Cursor::new(vec![0, 0]);
                }
                None => return Ok(0),
            }
        }
    }
}

enum UnpackState {
    Prelude,
    Header,
    File { file: File, remaining: u64 },
    Done,
}

/// The receiving side of [`ArchiveReader`]: fed the stream in pieces, writes the files under `dir` and keeps
/// the prelude.
pub struct Unpacker {
    dir: PathBuf,
    buf: Vec<u8>,
    state: UnpackState,
    pub prelude: Vec<u8>,
}

impl Unpacker {
    pub fn new(dir: &Path) -> Unpacker {
        Unpacker { dir: dir.to_path_buf(), buf: Vec::new(), state: UnpackState::Prelude, prelude: Vec::new() }
    }

    pub fn is_done(&self) -> bool {
        matches!(self.state, UnpackState::Done)
    }

    fn safe_path(&self, rel: &str) -> io::Result<PathBuf> {
        let p = Path::new(rel);
        if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("bad path in snapshot: {rel}")));
        }
        Ok(self.dir.join(p))
    }

    pub fn push(&mut self, data: &[u8]) -> io::Result<()> {
        let mut data = data;
        loop {
            if let UnpackState::File { file, remaining } = &mut self.state {
                let take = (*remaining).min(data.len() as u64) as usize;
                file.write_all(&data[..take])?;
                *remaining -= take as u64;
                data = &data[take..];
                if *remaining > 0 {
                    return Ok(());
                }
                file.sync_all()?;
                self.state = UnpackState::Header;
                continue;
            }
            if matches!(self.state, UnpackState::Done) {
                return if data.is_empty() && self.buf.is_empty() {
                    Ok(())
                } else {
                    Err(io::Error::new(io::ErrorKind::InvalidData, "data after the snapshot's end"))
                };
            }
            // The prelude and the headers are gathered in `buf` until whole.
            self.buf.extend_from_slice(data);
            let consumed = match self.state {
                UnpackState::Prelude => {
                    if self.buf.len() < 4 {
                        return Ok(());
                    }
                    let n = u32::from_be_bytes(self.buf[..4].try_into().expect("4 bytes")) as usize;
                    if self.buf.len() < 4 + n {
                        return Ok(());
                    }
                    self.prelude = self.buf[4..4 + n].to_vec();
                    self.state = UnpackState::Header;
                    4 + n
                }
                _ => {
                    if self.buf.len() < 2 {
                        return Ok(());
                    }
                    let n = u16::from_be_bytes([self.buf[0], self.buf[1]]) as usize;
                    if n == 0 {
                        self.state = UnpackState::Done;
                        2
                    } else {
                        if self.buf.len() < 2 + n + 8 {
                            return Ok(());
                        }
                        let rel = std::str::from_utf8(&self.buf[2..2 + n])
                            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                        let size = u64::from_be_bytes(self.buf[2 + n..2 + n + 8].try_into().expect("8 bytes"));
                        let path = self.safe_path(rel)?;
                        if let Some(parent) = path.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let file = File::create(&path)?;
                        self.state =
                            if size == 0 { UnpackState::Header } else { UnpackState::File { file, remaining: size } };
                        2 + n + 8
                    }
                }
            };
            let rest = self.buf.split_off(consumed);
            self.buf.clear();
            if rest.is_empty() {
                return Ok(());
            }
            // What followed the header goes round again (file bytes, or the next header).
            return self.push(&rest);
        }
    }
}

/// Copies `from` to `to` (which must not exist): the files RocksDB and the index snapshots never change after
/// writing them (`.sst`, `.idx`, `.tseg`, `.nseg`) are hard-linked, the rest copied.
pub fn link_or_copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_dir() {
            link_or_copy_tree(&src, &dst)?;
            continue;
        }
        let immutable = matches!(src.extension().and_then(|x| x.to_str()), Some("sst" | "idx" | "tseg" | "nseg"));
        if !(immutable && std::fs::hard_link(&src, &dst).is_ok()) {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Marks the snapshot at `dir` (under `<state>/snapshot`) to be installed when the process starts again.
pub fn mark_install(state_dir: &Path, dir: &Path) -> io::Result<()> {
    let name = dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let tmp = state_dir.join(format!("{INSTALL_MARKER}.tmp"));
    let mut f = File::create(&tmp)?;
    f.write_all(name.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(tmp, state_dir.join(INSTALL_MARKER))
}

/// At start, before the data dir is opened: a snapshot marked by [`mark_install`] replaces `parts` of
/// `data_dir` (each removed, then taken from the snapshot when it has it), and the raft log drops what the
/// snapshot covers (all of it when its entry at the snapshot's index is another one). Done again after a crash
/// half-way (the marker goes last).
pub fn finish_install(
    data_dir: &Path,
    state_dir: &Path,
    parts: &[&str],
    elsewhere: &[(&str, PathBuf)],
) -> io::Result<bool> {
    let marker = state_dir.join(INSTALL_MARKER);
    let name = match std::fs::read_to_string(&marker) {
        Ok(n) => n,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    let dir = state_dir.join(SNAPSHOT_DIR).join(name.trim());
    let meta: SnapshotMeta = serde_json::from_slice(&std::fs::read(dir.join(META))?).map_err(io::Error::other)?;
    eprintln!("Installing the snapshot at {} (last log {:?})", dir.display(), meta.last_log_id);
    for part in parts {
        let target = data_dir.join(part);
        if target.exists() {
            std::fs::remove_dir_all(&target)?;
        }
        let src = dir.join(DATA).join(part);
        if src.exists() {
            link_or_copy_tree(&src, &target)?;
        }
    }
    // Parts kept outside the data dir (the analytics events store); one the snapshot lacks stays as it is
    // (v31: "analytics db snapshot could be missing").
    for (part, target) in elsewhere {
        let src = dir.join(DATA).join(part);
        if src.exists() {
            if target.exists() {
                std::fs::remove_dir_all(target)?;
            }
            link_or_copy_tree(&src, target)?;
        }
    }
    if let Some(last) = &meta.last_log_id {
        crate::log_store::LogStore::open(&state_dir.join("log"))?.drop_covered(last)?;
    }
    std::fs::remove_file(&marker)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archives_round_trip_in_any_pieces() {
        let src = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(src.path().join("db/sub")).unwrap();
        std::fs::write(src.path().join("db/000001.sst"), vec![7u8; 100_000]).unwrap();
        std::fs::write(src.path().join("db/sub/empty"), b"").unwrap();
        std::fs::write(src.path().join("CURRENT"), b"MANIFEST-1\n").unwrap();
        let mut stream = Vec::new();
        ArchiveReader::new(src.path(), b"{\"x\":1}".to_vec()).unwrap().read_to_end(&mut stream).unwrap();
        for piece in [1usize, 3, 4096, stream.len()] {
            let dst = tempfile::tempdir().unwrap();
            let mut u = Unpacker::new(dst.path());
            for c in stream.chunks(piece) {
                u.push(c).unwrap();
            }
            assert!(u.is_done());
            assert_eq!(u.prelude, b"{\"x\":1}");
            assert_eq!(std::fs::read(dst.path().join("db/000001.sst")).unwrap(), vec![7u8; 100_000]);
            assert_eq!(std::fs::read(dst.path().join("db/sub/empty")).unwrap(), b"");
            assert_eq!(std::fs::read(dst.path().join("CURRENT")).unwrap(), b"MANIFEST-1\n");
        }
    }

    #[test]
    fn unpacking_refuses_paths_out_of_the_dir() {
        let dst = tempfile::tempdir().unwrap();
        let mut s = 0u32.to_be_bytes().to_vec();
        let rel = b"../escape";
        s.extend_from_slice(&(rel.len() as u16).to_be_bytes());
        s.extend_from_slice(rel);
        s.extend_from_slice(&1u64.to_be_bytes());
        s.push(b'x');
        assert!(Unpacker::new(dst.path()).push(&s).is_err());
    }
}
