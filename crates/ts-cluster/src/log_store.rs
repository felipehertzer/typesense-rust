//! The raft log and vote (v31 braft's `local://<state>/log` and `/meta`), in their own RocksDB under
//! `<data-dir>/state/log`, every write synced before it is acknowledged.

use crate::types::{Entry, LogId, TypeConfig, Vote};
use openraft::storage::{IOFlushed, LogState, RaftLogStorage};
use openraft::{OptionalSend, RaftLogReader};
use rocksdb::{DB, Direction, IteratorMode, Options, WriteBatch, WriteOptions};
use std::fmt::Debug;
use std::io;
use std::ops::{Bound, RangeBounds};
use std::path::Path;
use std::sync::Arc;

const LOG: u8 = b'l';
const VOTE: &[u8] = b"m:vote";
const COMMITTED: &[u8] = b"m:committed";
const PURGED: &[u8] = b"m:purged";

fn log_key(index: u64) -> [u8; 9] {
    let mut k = [LOG; 9];
    k[1..].copy_from_slice(&index.to_be_bytes());
    k
}

fn io_err(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

#[derive(Clone)]
pub struct LogStore {
    db: Arc<DB>,
}

impl LogStore {
    pub fn open(dir: &Path) -> io::Result<LogStore> {
        std::fs::create_dir_all(dir)?;
        let mut opts = Options::default();
        opts.create_if_missing(true);
        opts.set_keep_log_file_num(5);
        let db = DB::open(&opts, dir).map_err(io_err)?;
        Ok(LogStore { db: Arc::new(db) })
    }

    /// v31 `has_persisted_raft_state` (raft_server.cpp:176): the node has a log or a vote, so it recovers its
    /// membership from them and needs no resolved nodes configuration to start.
    pub fn has_persisted_state(dir: &Path) -> bool {
        if !dir.join("CURRENT").exists() {
            return false;
        }
        let Ok(db) = DB::open_for_read_only(&Options::default(), dir, false) else { return false };
        let has_log = db
            .iterator(IteratorMode::From(&[LOG], Direction::Forward))
            .next()
            .is_some_and(|r| r.is_ok_and(|(k, _)| k.first() == Some(&LOG)));
        has_log || db.get(PURGED).ok().flatten().is_some()
    }

    fn get_json<T: serde::de::DeserializeOwned>(&self, key: &[u8]) -> io::Result<Option<T>> {
        match self.db.get(key).map_err(io_err)? {
            None => Ok(None),
            Some(v) => serde_json::from_slice(&v).map(Some).map_err(io_err),
        }
    }

    async fn write(&self, batch: WriteBatch) -> io::Result<()> {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            let mut wo = WriteOptions::default();
            wo.set_sync(true);
            db.write_opt(batch, &wo).map_err(io_err)
        })
        .await
        .map_err(io_err)?
    }

    fn last_entry_log_id(&self) -> io::Result<Option<LogId>> {
        let end = log_key(u64::MAX);
        let mut it = self.db.iterator(IteratorMode::From(&end, Direction::Reverse));
        match it.next() {
            Some(Ok((k, v))) if k.first() == Some(&LOG) => {
                let e: Entry = serde_json::from_slice(&v).map_err(io_err)?;
                Ok(Some(e.log_id))
            }
            Some(Err(e)) => Err(io_err(e)),
            _ => Ok(None),
        }
    }

    /// After a snapshot up to `last` was installed: the entries it covers go (all of them when the entry at its
    /// index is another one, since what follows came from another history), as openraft does on install.
    pub fn drop_covered(&self, last: &LogId) -> io::Result<()> {
        let same = match self.db.get(log_key(last.index)).map_err(io_err)? {
            Some(v) => serde_json::from_slice::<Entry>(&v).map_err(io_err)?.log_id == *last,
            None => false,
        };
        let mut b = WriteBatch::default();
        b.put(PURGED, serde_json::to_vec(last).map_err(io_err)?);
        let to = if same { log_key(last.index + 1) } else { log_key(u64::MAX) };
        b.delete_range(log_key(0), to);
        if !same {
            b.delete(log_key(u64::MAX));
        }
        let mut wo = WriteOptions::default();
        wo.set_sync(true);
        self.db.write_opt(b, &wo).map_err(io_err)
    }

    /// Appends a membership entry after the last one (braft `reset_peers`): with raft stopped, so the node
    /// starts again with `peers` as its configuration whatever the others say.
    pub fn force_membership(&self, entry: &Entry) -> io::Result<()> {
        let mut wo = WriteOptions::default();
        wo.set_sync(true);
        self.db.put_opt(log_key(entry.log_id.index), serde_json::to_vec(entry).map_err(io_err)?, &wo).map_err(io_err)
    }

    pub fn last_log_id(&self) -> io::Result<Option<LogId>> {
        Ok(self.last_entry_log_id()?.or(self.get_json(PURGED)?))
    }

    pub fn vote(&self) -> io::Result<Option<Vote>> {
        self.get_json(VOTE)
    }

    /// Raises the stored vote to `term` (for `node`, not committed) when it is below: a node whose log,
    /// snapshot or data come from a term its vote never saw (a data dir restored without its raft state) would
    /// otherwise elect itself in a term that already has a leader and entries.
    pub fn raise_vote_term(&self, term: u64, node: u64) -> io::Result<()> {
        if self.vote()?.is_some_and(|v| v.leader_id.term >= term) || term == 0 {
            return Ok(());
        }
        let mut wo = WriteOptions::default();
        wo.set_sync(true);
        self.db.put_opt(VOTE, serde_json::to_vec(&Vote::new(term, node)).map_err(io_err)?, &wo).map_err(io_err)
    }

    /// The index of the last entry, for `/status` (`last_index`).
    pub fn last_index(&self) -> u64 {
        self.last_entry_log_id().ok().flatten().map_or(0, |l| l.index)
    }
}

impl RaftLogReader<TypeConfig> for LogStore {
    async fn try_get_log_entries<RB: RangeBounds<u64> + Clone + Debug + OptionalSend>(
        &mut self,
        range: RB,
    ) -> io::Result<Vec<Entry>> {
        let start = match range.start_bound() {
            Bound::Included(s) => *s,
            Bound::Excluded(s) => s + 1,
            Bound::Unbounded => 0,
        };
        let mut out = Vec::new();
        for kv in self.db.iterator(IteratorMode::From(&log_key(start), Direction::Forward)) {
            let (k, v) = kv.map_err(io_err)?;
            if k.first() != Some(&LOG) || k.len() != 9 {
                break;
            }
            let index = u64::from_be_bytes(k[1..9].try_into().expect("8 bytes"));
            if !range.contains(&index) {
                break;
            }
            out.push(serde_json::from_slice(&v).map_err(io_err)?);
        }
        Ok(out)
    }

    async fn read_vote(&mut self) -> io::Result<Option<Vote>> {
        self.get_json(VOTE)
    }
}

impl RaftLogStorage<TypeConfig> for LogStore {
    type LogReader = LogStore;

    async fn get_log_state(&mut self) -> io::Result<LogState<TypeConfig>> {
        let last_purged_log_id: Option<LogId> = self.get_json(PURGED)?;
        let last_log_id = self.last_entry_log_id()?.or(last_purged_log_id);
        Ok(LogState { last_purged_log_id, last_log_id })
    }

    async fn get_log_reader(&mut self) -> Self::LogReader {
        self.clone()
    }

    async fn save_vote(&mut self, vote: &Vote) -> io::Result<()> {
        let mut b = WriteBatch::default();
        b.put(VOTE, serde_json::to_vec(vote).map_err(io_err)?);
        self.write(b).await
    }

    async fn save_committed(&mut self, committed: Option<LogId>) -> io::Result<()> {
        let mut b = WriteBatch::default();
        b.put(COMMITTED, serde_json::to_vec(&committed).map_err(io_err)?);
        self.write(b).await
    }

    async fn read_committed(&mut self) -> io::Result<Option<LogId>> {
        Ok(self.get_json::<Option<LogId>>(COMMITTED)?.flatten())
    }

    async fn append<I>(&mut self, entries: I, callback: IOFlushed<TypeConfig>) -> io::Result<()>
    where
        I: IntoIterator<Item = Entry> + OptionalSend,
        I::IntoIter: OptionalSend,
    {
        let mut b = WriteBatch::default();
        for e in entries {
            b.put(log_key(e.log_id.index), serde_json::to_vec(&e).map_err(io_err)?);
        }
        let r = self.write(b).await;
        let ok = match &r {
            Ok(()) => Ok(()),
            Err(e) => Err(io::Error::new(e.kind(), e.to_string())),
        };
        callback.io_completed(ok);
        r
    }

    async fn truncate_after(&mut self, last_log_id: Option<LogId>) -> io::Result<()> {
        let from = last_log_id.map_or(0, |l| l.index + 1);
        let mut b = WriteBatch::default();
        b.delete_range(log_key(from), log_key(u64::MAX));
        b.delete(log_key(u64::MAX));
        self.write(b).await
    }

    async fn purge(&mut self, log_id: LogId) -> io::Result<()> {
        let mut b = WriteBatch::default();
        b.put(PURGED, serde_json::to_vec(&log_id).map_err(io_err)?);
        b.delete_range(log_key(0), log_key(log_id.index + 1));
        self.write(b).await
    }
}
