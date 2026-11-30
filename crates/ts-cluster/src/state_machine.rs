//! The state machine (v31 `ReplicationState::on_apply`, `on_snapshot_save`, `on_snapshot_load`): each committed
//! write applied by the server, and the raft state (the last entry applied, the membership) stored with the data
//! it describes.
//!
//! As v31's `BatchedIndexer` (per-collection queues), writes that cannot interact run side by side: each write
//! names its [`Scope`]; a document write waits only for the earlier writes sharing a collection with it (in
//! this batch or an earlier one), any other write waits for every earlier one and goes alone. The raft state
//! stored is the last entry of the longest run of finished writes, so a restart applies again only what had
//! not finished.

use crate::snapshot::{self, DATA, SnapshotFiles};
use crate::types::{LogId, SnapshotMeta, StoredMembership, TypeConfig, WriteRequest, WriteResponse};
use futures_util::future::{BoxFuture, Shared as SharedFuture};
use futures_util::{FutureExt, Stream, TryStreamExt};
use openraft::storage::{EntryResponder, RaftStateMachine};
use openraft::{EntryPayload, OptionalSend, RaftSnapshotBuilder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub type Snapshot = openraft::type_config::alias::SnapshotOf<TypeConfig, SnapshotFiles>;

/// What a replicated write can touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Anything (a schema, keys, aliases, presets…): applied alone, after every earlier write.
    All,
    /// Only these collections: applied after the earlier writes sharing one of them, beside the others.
    Collections(BTreeSet<String>),
}

/// What the server provides the state machine.
pub trait Machine: Send + Sync + 'static {
    /// Applies one replicated write (blocking); every node applies every write in an order that keeps writes
    /// sharing data in log order.
    fn apply(&self, req: WriteRequest) -> WriteResponse;
    /// What `req` touches (by default anything, so writes are applied one after another).
    fn scope(&self, _req: &WriteRequest) -> Scope {
        Scope::All
    }
    /// The raft state kept with the data, as [`Machine::save_raft_state`] last stored it.
    fn load_raft_state(&self) -> io::Result<Option<Vec<u8>>>;
    /// Stores the raft state with the data, after the effects of the entry it names (same store, so a crash
    /// never leaves the data behind what it says).
    fn save_raft_state(&self, state: &[u8]) -> io::Result<()>;
    /// A copy of the data into `dir` (new), matching the applied state: no write is applied meanwhile. What can
    /// go on with writes applied is returned, to run after.
    fn checkpoint(&self, dir: &Path) -> io::Result<Box<dyn FnOnce() -> io::Result<()> + Send>>;
    /// Replaces the data with a snapshot's (`snapshot_dir/data`, its raft state included): a follower behind the
    /// leader's log. The server restarts on it (this does not return); an in-process machine loads it.
    fn install(&self, state_dir: &Path, snapshot_dir: &Path) -> io::Result<()>;
}

/// v31's snapshot-load gate (`snapshot_load_mutex`, `snapshot_load_blocks_readiness`): while a snapshot is
/// installed the node is neither read nor write caught up, and the catch-up refresh waits for the install; a
/// failed install keeps it closed.
#[derive(Default)]
pub struct LoadGate {
    pub lock: tokio::sync::RwLock<()>,
    pub blocks: std::sync::atomic::AtomicBool,
    /// Writes committed and handed to the server, not finished yet (v31's batched indexer queue).
    pub queued: std::sync::atomic::AtomicI64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Applied {
    pub last: Option<LogId>,
    pub membership: StoredMembership,
}

#[derive(Clone)]
struct Shared {
    machine: Arc<dyn Machine>,
    state_dir: PathBuf,
    applied: Arc<Mutex<Applied>>,
    /// Read-held by every write being applied, write-held while a snapshot copies the data or one is installed
    /// (so a snapshot always matches the applied state it names).
    batch: Arc<tokio::sync::RwLock<()>>,
    gate: Arc<LoadGate>,
    /// The entries handed out, in log order, and whether each is finished.
    progress: Arc<Mutex<VecDeque<(u64, LogId, bool)>>>,
}

/// One write being applied, awaitable by the writes after it.
type Done = SharedFuture<BoxFuture<'static, Result<(), String>>>;

fn internal_error() -> WriteResponse {
    WriteResponse {
        status: 500,
        content_type: "application/json; charset=utf-8".into(),
        body: br#"{"message": "Internal error."}"#.to_vec(),
    }
}

/// A handler that panics answers 500 on every node alike (as a request outside raft does).
fn apply_one(machine: &Arc<dyn Machine>, req: WriteRequest) -> WriteResponse {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| machine.apply(req))).unwrap_or_else(|_| internal_error())
}

/// Waits for every write still being applied (the last one of each collection covers the earlier ones).
async fn wait_all(lanes: &mut HashMap<String, Done>) {
    for (_, d) in lanes.drain() {
        if let Err(e) = d.await {
            eprintln!("A replicated write failed: {e}");
        }
    }
}

impl Shared {
    fn dispatched(&self, log_id: &LogId) {
        self.progress.lock().expect("progress").push_back((log_id.index, *log_id, false));
        self.gate.queued.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// `index` is applied: the raft state moves to the end of the run of finished entries (stored under the
    /// lock, so the stored states only move forward).
    fn finished(&self, index: u64) -> io::Result<()> {
        self.gate.queued.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        let mut p = self.progress.lock().expect("progress");
        let at = p.partition_point(|e| e.0 < index);
        if let Some(e) = p.get_mut(at).filter(|e| e.0 == index) {
            e.2 = true;
        }
        let mut last = None;
        while p.front().is_some_and(|e| e.2) {
            last = p.pop_front().map(|e| e.1);
        }
        if let Some(l) = last {
            let mut a = self.applied.lock().expect("applied");
            a.last = Some(l);
            self.machine.save_raft_state(&serde_json::to_vec(&*a).map_err(io::Error::other)?)?;
        }
        Ok(())
    }
}

pub struct StateMachine {
    s: Shared,
    /// The last write handed out per collection.
    lanes: HashMap<String, Done>,
}

impl StateMachine {
    pub fn new(machine: Arc<dyn Machine>, state_dir: &Path, gate: Arc<LoadGate>) -> io::Result<StateMachine> {
        let applied = match machine.load_raft_state()? {
            Some(b) => serde_json::from_slice(&b).map_err(io::Error::other)?,
            None => Applied::default(),
        };
        snapshot::clean_temp(state_dir);
        Ok(StateMachine {
            s: Shared {
                machine,
                state_dir: state_dir.to_path_buf(),
                applied: Arc::new(Mutex::new(applied)),
                batch: Arc::new(tokio::sync::RwLock::new(())),
                gate,
                progress: Arc::new(Mutex::new(VecDeque::new())),
            },
            lanes: HashMap::new(),
        })
    }

    /// The last entry applied (`known_applied_index`).
    pub fn applied_handle(&self) -> Arc<Mutex<Applied>> {
        self.s.applied.clone()
    }
}

fn blocking_err(e: tokio::task::JoinError) -> io::Error {
    io::Error::other(e.to_string())
}

impl RaftStateMachine<TypeConfig> for StateMachine {
    type SnapshotData = SnapshotFiles;
    type SnapshotBuilder = SnapshotBuilder;

    async fn applied_state(&mut self) -> io::Result<(Option<LogId>, StoredMembership)> {
        let a = self.s.applied.lock().expect("applied").clone();
        Ok((a.last, a.membership))
    }

    async fn apply<Strm>(&mut self, mut entries: Strm) -> io::Result<()>
    where
        Strm: Stream<Item = io::Result<EntryResponder<TypeConfig>>> + Unpin + OptionalSend,
    {
        while let Some((entry, responder)) = entries.try_next().await? {
            let log_id = entry.log_id;
            let guard = self.s.batch.clone().read_owned().await;
            self.s.dispatched(&log_id);
            match entry.payload {
                EntryPayload::Normal(req) => match self.s.machine.scope(&req) {
                    Scope::Collections(set) => {
                        let deps: Vec<Done> = set.iter().filter_map(|c| self.lanes.get(c).cloned()).collect();
                        let s = self.s.clone();
                        let done: Done = async move {
                            for d in deps {
                                if let Err(e) = d.await {
                                    eprintln!("A replicated write failed: {e}");
                                }
                            }
                            let machine = s.machine.clone();
                            let resp = tokio::task::spawn_blocking(move || apply_one(&machine, req))
                                .await
                                .unwrap_or_else(|_| internal_error());
                            let index = log_id.index;
                            let r = tokio::task::spawn_blocking(move || s.finished(index)).await;
                            drop(guard);
                            if let Some(r) = responder {
                                r.send(resp);
                            }
                            match r {
                                Ok(Ok(())) => Ok(()),
                                Ok(Err(e)) => Err(e.to_string()),
                                Err(e) => Err(e.to_string()),
                            }
                        }
                        .boxed()
                        .shared();
                        tokio::spawn(done.clone());
                        // Drop the lanes whose last write is done (they hold nothing to wait for).
                        if self.lanes.len() > 1024 {
                            self.lanes.retain(|_, d| d.peek().is_none());
                        }
                        for c in set {
                            self.lanes.insert(c, done.clone());
                        }
                    }
                    Scope::All => {
                        wait_all(&mut self.lanes).await;
                        let s = self.s.clone();
                        let index = log_id.index;
                        let resp = tokio::task::spawn_blocking(move || -> io::Result<WriteResponse> {
                            let resp = apply_one(&s.machine, req);
                            s.finished(index)?;
                            Ok(resp)
                        })
                        .await
                        .map_err(blocking_err)??;
                        drop(guard);
                        if let Some(r) = responder {
                            r.send(resp);
                        }
                    }
                },
                EntryPayload::Membership(m) => {
                    wait_all(&mut self.lanes).await;
                    // v31 `on_configuration_committed`: the peers as `ip:peering_port:api_port`, comma-separated.
                    let peers: Vec<String> =
                        m.voter_ids().filter_map(|id| m.get_node(&id).map(|n| n.addr.clone())).collect();
                    eprintln!("Configuration of this group is {}", peers.join(","));
                    self.s.applied.lock().expect("applied").membership = StoredMembership::new(Some(log_id), m);
                    let s = self.s.clone();
                    let index = log_id.index;
                    tokio::task::spawn_blocking(move || s.finished(index)).await.map_err(blocking_err)??;
                    drop(guard);
                    if let Some(r) = responder {
                        r.send(WriteResponse::default());
                    }
                }
                EntryPayload::Blank => {
                    let s = self.s.clone();
                    let index = log_id.index;
                    tokio::task::spawn_blocking(move || s.finished(index)).await.map_err(blocking_err)??;
                    drop(guard);
                    if let Some(r) = responder {
                        r.send(WriteResponse::default());
                    }
                }
            }
        }
        Ok(())
    }

    async fn get_snapshot_builder(&mut self) -> Self::SnapshotBuilder {
        SnapshotBuilder { s: self.s.clone() }
    }

    async fn install_snapshot(&mut self, meta: &SnapshotMeta, snapshot: SnapshotFiles) -> io::Result<()> {
        // Every write handed out finishes first (the install takes the batch lock), so no lane is left.
        self.lanes.clear();
        let s = self.s.clone();
        let meta = meta.clone();
        tokio::task::spawn_blocking(move || -> io::Result<()> {
            use std::sync::atomic::Ordering;
            let _load = s.gate.lock.blocking_write();
            s.gate.blocks.store(true, Ordering::Release);
            let files = snapshot::commit(&s.state_dir, &snapshot.dir, &meta)?;
            let _g = s.batch.blocking_write();
            s.machine.install(&s.state_dir, &files.dir)?;
            let mut a = s.applied.lock().expect("applied");
            *a = Applied { last: meta.last_log_id, membership: meta.last_membership.clone() };
            s.machine.save_raft_state(&serde_json::to_vec(&*a).map_err(io::Error::other)?)?;
            s.gate.blocks.store(false, Ordering::Release);
            Ok(())
        })
        .await
        .map_err(blocking_err)?
    }

    async fn get_current_snapshot(&mut self) -> io::Result<Option<Snapshot>> {
        let dir = self.s.state_dir.clone();
        let latest = tokio::task::spawn_blocking(move || snapshot::latest(&dir)).await.map_err(blocking_err)??;
        Ok(latest.map(|(meta, files)| Snapshot { meta, snapshot: files }))
    }
}

pub struct SnapshotBuilder {
    s: Shared,
}

impl RaftSnapshotBuilder<TypeConfig> for SnapshotBuilder {
    type SnapshotData = SnapshotFiles;

    /// v31 `on_snapshot_save`: the data copied with every write held back (here only while the store is
    /// checkpointed and the index snapshots linked; the vectors are copied after, with writes going on).
    async fn build_snapshot(&mut self) -> io::Result<Snapshot> {
        let s = self.s.clone();
        tokio::task::spawn_blocking(move || -> io::Result<Snapshot> {
            let tmp = snapshot::temp_dir(&s.state_dir)?;
            let built = (|| {
                let (meta, finish) = {
                    let _g = s.batch.blocking_write();
                    let a = s.applied.lock().expect("applied").clone();
                    let finish = s.machine.checkpoint(&tmp.join(DATA))?;
                    (SnapshotMeta { last_log_id: a.last, last_membership: a.membership }, finish)
                };
                finish()?;
                let files = snapshot::commit(&s.state_dir, &tmp, &meta)?;
                eprintln!("Snapshot built at {} (last log {:?})", files.dir.display(), meta.last_log_id);
                Ok(Snapshot { meta, snapshot: files })
            })();
            if built.is_err() {
                let _ = std::fs::remove_dir_all(&tmp);
            }
            built
        })
        .await
        .map_err(blocking_err)?
    }
}
