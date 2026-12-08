//! v31 `ReplicationState` (src/raft_server.cpp) and `start_raft_server`'s loop (typesense_server_utils.cpp:380):
//! the node, its writes through the leader, the nodes configuration refreshed every 10 seconds, the catch-up
//! status every 3, the timed snapshot.

use crate::log_store::LogStore;
use crate::network::NetworkFactory;
use crate::nodes::{fetch_nodes_config, parse_nodes, to_nodes_config};
use crate::snapshot;
use crate::state_machine::{Applied, LoadGate, Machine, StateMachine};
use crate::types::{Entry, LogId, Membership, Node, NodeId, Peer, Raft, WriteRequest, WriteResponse};
use openraft::async_runtime::WatchReceiver;
use openraft::errors::{ClientWriteError, RaftError};
use openraft::{ChangeMembers, EntryPayload, ServerState, SnapshotPolicy};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct ClusterOptions {
    /// `<data-dir>/state`: the raft log and the snapshots.
    pub state_dir: PathBuf,
    pub peering_ip: String,
    pub peering_port: u16,
    pub api_port: u16,
    /// `--nodes`: the file with the nodes configuration ("" for this node alone).
    pub nodes_path: String,
    /// v31: 5000.
    pub election_timeout_ms: u64,
    pub healthy_read_lag: i64,
    pub healthy_write_lag: i64,
    pub snapshot_interval_s: u64,
    /// v31 `reset_peers_on_error` (`--reset-peers-on-error`).
    pub reset_peers_on_error: bool,
    /// The API is served over TLS (calls to peers' APIs use https without checking their certificates, as
    /// v31's internal calls do).
    pub api_https: bool,
    /// Entries kept in the log behind a snapshot, so a follower that lags by fewer catches up from the log
    /// (braft keeps none and sends such a follower the whole snapshot).
    pub logs_kept_after_snapshot: u64,
    /// The bootstrap API key, for the leader's `/status` in the catch-up check. Deviation: v31 calls it without a
    /// key, so the leader always answers 401 and a lagging follower never learns it lags.
    pub api_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// v31 "Could not find a leader."
    NoLeader,
    /// Another node leads: the write goes to it.
    NotLeader(Peer),
    /// v31 "Shutting down."
    ShuttingDown,
    Failed(String),
}

struct NodeHandle {
    raft: Raft,
    log: LogStore,
    /// The last entry whose write has finished (the state machine's).
    applied: Arc<Mutex<Applied>>,
}

pub struct Cluster {
    opts: ClusterOptions,
    me: Peer,
    node: RwLock<Option<NodeHandle>>,
    machine: Mutex<Option<Arc<dyn Machine>>>,
    read_caught_up: AtomicBool,
    write_caught_up: AtomicBool,
    gate: Arc<LoadGate>,
    last_snapshot: Mutex<Instant>,
    changing_peers: Arc<AtomicBool>,
    pending_writes: AtomicI64,
    shutting_down: AtomicBool,
    agent: ureq::Agent,
    nodes_hook: Mutex<Option<NodesHook>>,
    /// The term and vote last written to `state/meta/raft_meta`.
    braft_meta: Mutex<Option<(u64, String)>>,
    /// A `trigger_vote` campaign of this node is under way.
    voting: AtomicBool,
}

/// Called with every resolved nodes configuration (v31 `update_proxy_src_ips`).
pub type NodesHook = Arc<dyn Fn(&[Peer]) + Send + Sync>;

/// braft `State` (what `/debug` answers as `state`) and `state2str`.
fn braft_state(s: ServerState) -> (u64, &'static str) {
    match s {
        ServerState::Leader => (1, "LEADER"),
        ServerState::Candidate => (3, "CANDIDATE"),
        ServerState::Follower | ServerState::Learner => (4, "FOLLOWER"),
        ServerState::Shutdown => (8, "SHUTDOWN"),
    }
}

/// v31 `has_completed_snapshot`: a snapshot with its meta (an unfinished one is no snapshot).
pub fn has_completed_snapshot(state_dir: &Path) -> bool {
    snapshot::latest(state_dir).ok().flatten().is_some()
}

/// v31 `has_persisted_raft_state`: a completed snapshot or a log.
pub fn has_persisted_raft_state(state_dir: &Path) -> bool {
    has_completed_snapshot(state_dir) || LogStore::has_persisted_state(&state_dir.join("log"))
}

impl Cluster {
    /// v31 `ReplicationState`'s constructor: no node until [`Cluster::start`].
    pub fn new(opts: ClusterOptions) -> Arc<Cluster> {
        let me = Peer { ip: opts.peering_ip.clone(), peering_port: opts.peering_port, api_port: opts.api_port };
        crate::types::API_HTTPS.store(opts.api_https, Ordering::Relaxed);
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_millis(2000)))
            .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
            .build()
            .into();
        Arc::new(Cluster {
            opts,
            me,
            node: RwLock::new(None),
            machine: Mutex::new(None),
            read_caught_up: AtomicBool::new(false),
            write_caught_up: AtomicBool::new(false),
            gate: Arc::new(LoadGate::default()),
            last_snapshot: Mutex::new(Instant::now()),
            changing_peers: Arc::new(AtomicBool::new(false)),
            pending_writes: AtomicI64::new(0),
            shutting_down: AtomicBool::new(false),
            voting: AtomicBool::new(false),
            agent,
            nodes_hook: Mutex::new(None),
            braft_meta: Mutex::new(None),
        })
    }

    /// v31 updates the proxy's allowed source addresses with every resolved nodes configuration.
    pub fn set_nodes_hook(&self, hook: NodesHook) {
        *self.nodes_hook.lock().expect("nodes hook") = Some(hook);
    }

    fn nodes_resolved(&self, peers: &[Peer]) {
        let hook = self.nodes_hook.lock().expect("nodes hook").clone();
        if let Some(h) = hook {
            h(peers);
        }
    }

    pub fn me(&self) -> &Peer {
        &self.me
    }

    pub fn state_dir(&self) -> &Path {
        &self.opts.state_dir
    }

    pub fn options(&self) -> &ClusterOptions {
        &self.opts
    }

    pub fn gate(&self) -> &Arc<LoadGate> {
        &self.gate
    }

    pub fn raft(&self) -> Option<Raft> {
        self.node.read().expect("node").as_ref().map(|n| n.raft.clone())
    }

    /// `known_applied_index`: the last entry whose write has finished, everything before it too. openraft's
    /// `last_applied` counts an entry once the state machine has taken it, and a document write taken then may
    /// still be running beside the others (v31's batched indexer queue), so a read of that node would not see it
    /// yet (v31 reports braft's index, which has the same gap). 0 without a node.
    pub fn known_applied_index(&self) -> u64 {
        let applied = self.node.read().expect("node").as_ref().map(|n| n.applied.clone());
        applied.and_then(|a| a.lock().expect("applied").last).map_or(0, |l| l.index)
    }

    fn raft_config(&self) -> Result<Arc<openraft::Config>, String> {
        let t = self.opts.election_timeout_ms.max(10);
        let c = openraft::Config {
            cluster_name: "typesense".into(),
            election_timeout_min: t,
            // braft draws its election timeout from [t, 2t).
            election_timeout_max: 2 * t,
            heartbeat_interval: (t / 10).max(1),
            install_snapshot_timeout: 24 * 3600 * 1000,
            // v31 turns braft's automatic snapshots off and takes them on its timer (`do_snapshot`).
            snapshot_policy: SnapshotPolicy::Never,
            max_in_snapshot_log_to_keep: self.opts.logs_kept_after_snapshot,
            // braft's pre-vote: a node that could not win (a new node not yet in the configuration, one back from
            // a partition) does not raise the term and depose a working leader.
            enable_pre_vote: Some(true),
            ..Default::default()
        };
        c.validate().map(Arc::new).map_err(|e| e.to_string())
    }

    async fn open_node(&self, machine: Arc<dyn Machine>) -> Result<NodeHandle, String> {
        let log = LogStore::open(&self.opts.state_dir.join("log")).map_err(|e| format!("raft log: {e}"))?;
        let sm = StateMachine::new(machine, &self.opts.state_dir, self.gate.clone())
            .map_err(|e| format!("state machine: {e}"))?;
        let applied = sm.applied_handle();
        let term = [
            log.last_log_id().ok().flatten(),
            snapshot::latest(&self.opts.state_dir).ok().flatten().and_then(|(m, _)| m.last_log_id),
            applied.lock().expect("applied").last,
        ]
        .into_iter()
        .flatten()
        .map(|l| l.leader_id.term)
        .max()
        .unwrap_or(0);
        log.raise_vote_term(term, self.me.id()).map_err(|e| format!("raft log: {e}"))?;
        let raft = Raft::new(self.me.id(), self.raft_config()?, NetworkFactory::new(), log.clone(), sm)
            .await
            .map_err(|e| e.to_string())?;
        Ok(NodeHandle { raft, log, applied })
    }

    /// v31 `ReplicationState::start`: the nodes configuration resolved (a fresh node waits until every host
    /// resolves, rechecking the file every 10 seconds, and gives up when `quit` is set; a node with a log or a
    /// snapshot starts on the membership they hold), then the node, initialized with that configuration when
    /// it has none.
    pub async fn start(&self, machine: Arc<dyn Machine>, quit: &AtomicBool) -> Result<(), String> {
        let persisted = has_persisted_raft_state(&self.opts.state_dir);
        let mut nodes_config = fetch_nodes_config(&self.opts.nodes_path)?;
        let initial = loop {
            let actual = to_nodes_config(&self.me.ip, self.me.peering_port, self.me.api_port, &nodes_config);
            if !actual.is_empty() {
                match parse_nodes(&actual) {
                    Some(p) => {
                        eprintln!("Nodes configuration: {actual}");
                        self.nodes_resolved(&p);
                        break Some(p);
                    }
                    None => return Err(format!("Failed to parse nodes configuration: `{actual}`")),
                }
            }
            if persisted {
                eprintln!(
                    "Unable to resolve all hosts in nodes configuration: `{nodes_config}`, starting with persisted cluster membership."
                );
                break None;
            }
            eprintln!("Unable to resolve all hosts in nodes configuration: `{nodes_config}`, will retry shortly...");
            for _ in 0..10 {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if quit.load(Ordering::Acquire) {
                    return Err("Quit while waiting for the nodes configuration to resolve.".into());
                }
            }
            if let Ok(c) = fetch_nodes_config(&self.opts.nodes_path) {
                nodes_config = c;
            }
        };
        self.start_with(machine, initial).await
    }

    /// The node started (braft `Node::init`): initialized with `initial` when it has no membership yet (a node
    /// with a log or a snapshot recovers its membership from them; none recovers nothing and waits).
    pub async fn start_with(&self, machine: Arc<dyn Machine>, initial: Option<Vec<Peer>>) -> Result<(), String> {
        self.read_caught_up.store(false, Ordering::Release);
        self.write_caught_up.store(false, Ordering::Release);
        *self.machine.lock().expect("machine") = Some(machine.clone());
        let handle = self.open_node(machine).await?;
        if let Some(peers) = initial
            && !handle.raft.is_initialized().await.map_err(|e| e.to_string())?
        {
            let members: BTreeMap<NodeId, Node> = peers.iter().map(|p| (p.id(), p.node())).collect();
            if let Err(e) = handle.raft.initialize(members).await {
                eprintln!("Raft initialization: {e}");
            }
        }
        let status = handle.raft.metrics().borrow_watched().clone();
        eprintln!("Node last_index: {}", status.last_log_index.unwrap_or(0));
        *self.node.write().expect("node") = Some(handle);
        Ok(())
    }

    /// v31's peering service loop (typesense_server_utils.cpp:444), one second a turn, until `quit`.
    pub async fn run(self: Arc<Self>, quit: Arc<AtomicBool>) {
        let mut counter: u64 = 0;
        while !quit.load(Ordering::Acquire) {
            self.tick(counter).await;
            counter += 1;
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    /// One turn of the loop: the peers refreshed every 10 turns (and a timed snapshot considered every 60), the
    /// catch-up status every 3.
    pub async fn tick(&self, counter: u64) {
        if counter.is_multiple_of(10) {
            match fetch_nodes_config(&self.opts.nodes_path) {
                Err(e) => eprintln!("Error while refreshing peer configuration: {e}"),
                Ok(c) => {
                    let nodes = to_nodes_config(&self.me.ip, self.me.peering_port, self.me.api_port, &c);
                    if nodes.is_empty() {
                        eprintln!("Unable to resolve all nodes in peer configuration.");
                    } else {
                        self.refresh_nodes(&nodes, counter, self.opts.reset_peers_on_error).await;
                        if counter.is_multiple_of(60) {
                            self.do_timed_snapshot(&nodes).await;
                        }
                    }
                }
            }
        }
        if counter.is_multiple_of(3) {
            self.refresh_catchup_status(counter.is_multiple_of(9)).await;
        }
        self.write_braft_meta();
    }

    /// braft's `state/meta/raft_meta` (term and vote, `StablePBMeta`) kept as v31 keeps it, so the state dir has
    /// v31's layout (`log`, `meta`, `snapshot`): v31's way of seeding a node, copying a leader's `state/snapshot`
    /// and `state/meta` into it, works here too. This server keeps its own term and vote in the raft log store;
    /// the file follows them (written when either changes).
    fn write_braft_meta(&self) {
        let Some(raft) = self.raft() else { return };
        let m = raft.metrics().borrow_watched().clone();
        let id = m.vote.leader_id.node_id;
        let voted_for = if id == self.me.id() {
            self.me.to_string()
        } else {
            m.membership_config.get_node(&id).map_or_default(|n| n.addr.clone())
        };
        let now = (m.current_term, voted_for);
        let mut last = self.braft_meta.lock().expect("braft meta");
        if last.as_ref() == Some(&now) {
            return;
        }
        match crate::braft::write_raft_meta(&self.opts.state_dir, now.0, &now.1) {
            Ok(()) => *last = Some(now),
            Err(e) => eprintln!("Writing {}: {e}", self.opts.state_dir.join("meta/raft_meta").display()),
        }
    }

    pub fn is_leader(&self) -> bool {
        self.raft().is_some_and(|r| r.metrics().borrow_watched().state == ServerState::Leader)
    }

    /// The leader's address, when there is one.
    pub fn leader(&self) -> Option<Peer> {
        let raft = self.raft()?;
        let m = raft.metrics().borrow_watched().clone();
        let id = m.current_leader?;
        if id == self.me.id() {
            return Some(self.me.clone());
        }
        m.membership_config.get_node(&id).and_then(|n| Peer::parse(&n.addr))
    }

    pub fn is_alive(&self) -> bool {
        self.is_read_caught_up()
    }

    pub fn is_read_caught_up(&self) -> bool {
        !self.gate.blocks.load(Ordering::Acquire) && self.read_caught_up.load(Ordering::Acquire)
    }

    pub fn is_write_caught_up(&self) -> bool {
        !self.gate.blocks.load(Ordering::Acquire) && self.write_caught_up.load(Ordering::Acquire)
    }

    /// For tests (v31's tests set the flags directly).
    pub fn set_caught_up(&self, read: bool, write: bool) {
        self.read_caught_up.store(read, Ordering::Release);
        self.write_caught_up.store(write, Ordering::Release);
    }

    pub fn pending_writes(&self) -> i64 {
        self.pending_writes.load(Ordering::Relaxed)
    }

    /// v31 `ReplicationState::write` on the leader: the request through the log, answered once applied here.
    pub async fn write(&self, req: WriteRequest) -> Result<WriteResponse, WriteError> {
        if self.shutting_down.load(Ordering::Acquire) {
            return Err(WriteError::ShuttingDown);
        }
        let Some(raft) = self.raft() else { return Err(WriteError::NoLeader) };
        self.pending_writes.fetch_add(1, Ordering::Relaxed);
        // A node that has just won an election can refuse an entry for a moment (openraft answers
        // `ForwardToLeader` naming itself or no one, the entry not appended): it is sent again until the node
        // leads, for at most an election timeout.
        let deadline = Instant::now() + Duration::from_millis(self.opts.election_timeout_ms.max(10));
        let r = loop {
            let r = raft.client_write(req.clone()).await;
            let settling = matches!(&r, Err(RaftError::APIError(ClientWriteError::ForwardToLeader(f)))
                if f.leader_id.is_none_or(|id| id == self.me.id()));
            if settling && Instant::now() < deadline && self.is_leader() {
                tokio::time::sleep(Duration::from_millis((self.opts.election_timeout_ms / 20).max(5))).await;
                continue;
            }
            break r;
        };
        self.pending_writes.fetch_sub(1, Ordering::Relaxed);
        match r {
            Ok(r) => Ok(r.data),
            Err(RaftError::APIError(ClientWriteError::ForwardToLeader(f))) => {
                match f.leader_node.as_ref().and_then(|n| Peer::parse(&n.addr)) {
                    Some(p) if p != self.me => Err(WriteError::NotLeader(p)),
                    _ => Err(WriteError::NoLeader),
                }
            }
            Err(e) => Err(WriteError::Failed(e.to_string())),
        }
    }

    /// v31 `node_state` (braft's state number; 0 without a node).
    pub fn node_state(&self) -> u64 {
        self.raft().map_or(0, |r| braft_state(r.metrics().borrow_watched().state).0)
    }

    /// v31 `get_status`. `queued_writes` counts the writes committed and not finished yet (v31: its batched
    /// indexer's queue); `known_applied_index` is the last entry whose write has finished, so a client that waits
    /// for an index on a follower reads every write up to it.
    pub fn status(&self) -> serde_json::Value {
        let Some(raft) = self.raft() else {
            return serde_json::json!({"state": "NOT_READY", "committed_index": 0, "queued_writes": 0});
        };
        let m = raft.metrics().borrow_watched().clone();
        let committed = m.local_committed.as_ref().map_or(0, |l| l.index);
        let taken = m.last_applied.as_ref().map_or(0, |l| l.index);
        serde_json::json!({
            "state": braft_state(m.state).1,
            "last_index": m.last_log_index.unwrap_or(0),
            "committed_index": committed,
            "known_applied_index": self.known_applied_index(),
            "applying_index": 0,
            "queued_writes": committed.saturating_sub(taken) as i64 + self.gate.queued.load(Ordering::Relaxed).max(0),
        })
    }

    /// v31 `refresh_catchup_status`: caught up for reads (writes) while the entries not yet applied are within
    /// `healthy-read-lag` (`healthy-write-lag`); a follower also compares its commit index with the leader's.
    pub async fn refresh_catchup_status(&self, log_msg: bool) {
        let _gate = self.gate.lock.read().await;
        let not_ready = || {
            self.read_caught_up.store(false, Ordering::Release);
            self.write_caught_up.store(false, Ordering::Release);
        };
        if self.gate.blocks.load(Ordering::Acquire) {
            return not_ready();
        }
        let Some(raft) = self.raft() else { return not_ready() };
        let m = raft.metrics().borrow_watched().clone();
        let is_leader = m.state == ServerState::Leader;
        if !is_leader && m.current_leader.is_none() {
            return not_ready();
        }
        let Some(applied) = m.last_applied.as_ref().map(|l| l.index as i64) else {
            if log_msg {
                eprintln!("Node not ready yet (known_applied_index is 0).");
            }
            return not_ready();
        };
        let lag = m.last_log_index.unwrap_or(0) as i64 - applied;
        let (read_lag, write_lag) = (self.opts.healthy_read_lag, self.opts.healthy_write_lag);
        if lag > read_lag && log_msg {
            eprintln!("{lag} lagging entries > healthy read lag of {read_lag}");
        }
        if lag > write_lag && log_msg {
            eprintln!("{lag} lagging entries > healthy write lag of {write_lag}");
        }
        // v31 also counts the writes queued in its batched indexer.
        let queued = self.gate.queued.load(Ordering::Relaxed);
        if queued > read_lag && log_msg {
            eprintln!("{queued} queued writes > healthy read lag of {read_lag}");
        }
        if queued > write_lag && log_msg {
            eprintln!("{queued} queued writes > healthy write lag of {write_lag}");
        }
        self.read_caught_up.store(lag <= read_lag && queued <= read_lag, Ordering::Release);
        self.write_caught_up.store(lag <= write_lag && queued <= write_lag, Ordering::Release);
        if is_leader || lag > read_lag || queued > read_lag {
            return;
        }
        let Some(leader) = self.leader() else {
            eprintln!("Could not get leader status, as node does not have a leader!");
            return;
        };
        let mine = m.local_committed.as_ref().map_or(0, |l| l.index as i64);
        let url = leader.api_url("/status");
        let agent = self.agent.clone();
        let key = self.opts.api_key.clone();
        let fetched = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
            let mut res = agent
                .get(&url)
                .config()
                .timeout_global(Some(Duration::from_secs(5)))
                .build()
                .header("X-TYPESENSE-API-KEY", &key)
                .call()
                .map_err(|e| e.to_string())?;
            if res.status() != 200 {
                return Err(format!("/status end-point returned bad status code {}", res.status().as_u16()));
            }
            let body = res.body_mut().read_to_vec().map_err(|e| e.to_string())?;
            serde_json::from_slice(&body).map_err(|e| e.to_string())
        })
        .await;
        match fetched {
            Ok(Ok(status)) => match status.get("committed_index").and_then(serde_json::Value::as_i64) {
                // Network latency: the leader's answer can be older than what this node has.
                Some(theirs) if theirs <= mine => {}
                Some(theirs) => self.read_caught_up.store(theirs - mine < read_lag, Ordering::Release),
                None => eprintln!("Error, `committed_index` key not found in /status response from leader."),
            },
            Ok(Err(e)) => eprintln!("Error, {e}"),
            Err(e) => eprintln!("Error, {e}"),
        }
    }

    fn voters(raft: &Raft) -> (BTreeSet<NodeId>, bool) {
        let m = raft.metrics().borrow_watched().membership_config.clone();
        let joint = m.membership().get_joint_config().len() > 1;
        (m.voter_ids().collect(), joint)
    }

    /// v31 `refresh_nodes`: the leader makes the configuration the cluster's; a node without a leader resets its
    /// peers when it is a single node (its address changed) or when `reset_peers_on_error` allows it past the
    /// first turn. A configuration that does not parse changes nothing.
    pub async fn refresh_nodes(&self, nodes: &str, counter: u64, reset_peers_on_error: bool) {
        let Some(raft) = self.raft() else {
            eprintln!("Node state is not initialized: unable to refresh nodes.");
            return;
        };
        let Some(peers) = parse_nodes(nodes) else {
            eprintln!("Unable to parse nodes configuration: `{nodes}`, skipping refresh.");
            return;
        };
        self.nodes_resolved(&peers);
        let m = raft.metrics().borrow_watched().clone();
        eprintln!(
            "Term: {}, last_index: {}, committed: {}, known_applied: {}, pending_writes: {}",
            m.current_term,
            m.last_log_index.unwrap_or(0),
            m.local_committed.as_ref().map_or(0, |l| l.index),
            self.known_applied_index(),
            self.pending_writes()
        );
        let wanted: BTreeMap<NodeId, Node> = peers.iter().map(|p| (p.id(), p.node())).collect();
        let (voters, joint) = Self::voters(&raft);
        if voters == wanted.keys().copied().collect::<BTreeSet<_>>() && !joint {
            return;
        }
        if m.state == ServerState::Leader {
            if self.changing_peers.swap(true, Ordering::AcqRel) {
                return;
            }
            let busy = self.changing_peers.clone();
            tokio::spawn(async move {
                for (id, node) in &wanted {
                    if !voters.contains(id)
                        && let Err(e) = raft.add_learner(*id, node.clone(), false).await
                    {
                        eprintln!("Adding peer {}: {e}", node.addr);
                    }
                }
                match raft
                    .change_membership(ChangeMembers::ReplaceAllVoters(wanted.keys().copied().collect()), false)
                    .await
                {
                    Ok(_) => eprintln!(
                        "Peers changed to: {}",
                        wanted.values().map(|n| n.addr.as_str()).collect::<Vec<_>>().join(",")
                    ),
                    Err(e) => eprintln!("Changing peers: {e}"),
                }
                busy.store(false, Ordering::Release);
            });
        } else if m.current_leader.is_none() {
            // v31: unsafe (no consensus), only to bring back a single node whose address changed (a container's
            // new IP).
            if peers.len() == 1 || (counter > 0 && reset_peers_on_error) {
                eprintln!("Node with no leader. Resetting peers of size: {}", peers.len());
                if let Err(e) = self.force_peers(&peers).await {
                    eprintln!("Reset peers: {e}");
                }
            } else {
                eprintln!("Multi-node with no leader: refusing to reset peers.");
            }
        }
    }

    /// braft `reset_peers`: with the node stopped, a membership entry of `peers` goes after its last entry, and
    /// it starts again on it (a node with an empty log is initialized with it).
    pub async fn force_peers(&self, peers: &[Peer]) -> Result<(), String> {
        let machine = self.machine.lock().expect("machine").clone().ok_or("no node")?;
        let old = self.node.write().expect("node").take().ok_or("no node")?;
        if let Err(e) = old.raft.shutdown().await {
            eprintln!("Raft shutdown: {e}");
        }
        let nodes: BTreeMap<NodeId, Node> = peers.iter().map(|p| (p.id(), p.node())).collect();
        let membership =
            Membership::new(vec![nodes.keys().copied().collect()], nodes.clone()).map_err(|e| e.to_string())?;
        let last: Option<LogId> = old.log.last_log_id().map_err(|e| e.to_string())?;
        if let Some(last) = &last {
            let entry = Entry {
                log_id: LogId::new(last.leader_id, last.index + 1),
                payload: EntryPayload::Membership(membership),
            };
            old.log.force_membership(&entry).map_err(|e| e.to_string())?;
        }
        drop(old);
        let handle = self.open_node(machine).await?;
        if last.is_none()
            && let Err(e) = handle.raft.initialize(nodes).await
        {
            eprintln!("Raft initialization: {e}");
        }
        *self.node.write().expect("node") = Some(handle);
        Ok(())
    }

    /// v31 `reset_peers` (`POST /operations/reset_peers`): the nodes file read again and forced on this node.
    pub async fn reset_peers(&self) -> bool {
        if self.raft().is_none() {
            return false;
        }
        let config = match fetch_nodes_config(&self.opts.nodes_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error while fetching peer configuration: {e}");
                return false;
            }
        };
        let nodes = to_nodes_config(&self.me.ip, self.me.peering_port, self.me.api_port, &config);
        let Some(peers) = (!nodes.is_empty()).then(|| parse_nodes(&nodes)).flatten() else {
            eprintln!("Unable to resolve all nodes in peer configuration.");
            return false;
        };
        let ok = self.force_peers(&peers).await;
        eprintln!("Reset peers. Ok? {}", ok.is_ok());
        ok.is_ok()
    }

    /// v31 `trigger_vote` (`POST /operations/vote`, braft `Node::vote`): a follower campaigns and takes the
    /// leadership. braft's followers grant it; openraft's refuse a vote while the leader's lease holds unless the
    /// leader itself hands over, so this node asks the leader for the transfer (`/raft/transfer_leader`). With no
    /// leader yet (a cluster just starting) it campaigns and, if another node wins, asks that one. A leader
    /// refuses (braft: "not follower"). Answers once the campaign is started, as braft's `Node::vote` does: it goes
    /// on in the background and the client follows `/status`. Waiting for its outcome here kept the request past
    /// clients' timeouts on a loaded machine (an API test's 5-second requests failed for 20 s, and its cluster never
    /// started).
    pub fn trigger_vote(self: &Arc<Self>) -> bool {
        if self.raft().is_none() {
            return false;
        }
        if self.is_leader() {
            eprintln!("Triggered vote. Ok? false");
            return false;
        }
        // One campaign at a time: a client asking again meanwhile gets the one under way.
        if self.voting.swap(true, Ordering::AcqRel) {
            return true;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let ok = me.campaign().await;
            me.voting.store(false, Ordering::Release);
            eprintln!("Triggered vote. Ok? {ok}");
        });
        true
    }

    /// `trigger_vote`'s campaign: until this node leads, or `4 ×` the election timeout passes. While another node
    /// leads it is asked to hand over, again an election timeout later while it still leads: a node voted for just
    /// after a start can see another one win first, and that leader refuses while this node is not yet one of its
    /// voters (the cluster still forming) — one refused request used to end the campaign with the other leading.
    async fn campaign(&self) -> bool {
        let Some(r) = self.raft() else { return false };
        let timeout = Duration::from_millis(self.opts.election_timeout_ms.max(100));
        let deadline = Instant::now() + timeout * 4;
        let mut campaigned = false;
        let mut asked: Option<Instant> = None;
        loop {
            if self.is_leader() {
                break true;
            }
            match self.leader() {
                Some(leader) if leader.id() != self.me.id() => {
                    if asked.is_none_or(|at| at.elapsed() >= timeout) {
                        asked = Some(Instant::now());
                        self.ask_transfer(&leader).await;
                    }
                }
                _ if !campaigned => {
                    campaigned = true;
                    if r.trigger().elect(false).await.is_err() {
                        break false;
                    }
                }
                _ => {}
            }
            if Instant::now() >= deadline {
                break false;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Asks `leader` to hand the leadership to this node.
    async fn ask_transfer(&self, leader: &Peer) -> bool {
        let url = format!("http://{}/raft/transfer_leader", leader.peering_addr());
        let body = serde_json::to_vec(&self.me.id()).unwrap_or_default();
        let agent = self.agent.clone();
        tokio::task::spawn_blocking(move || {
            agent
                .post(&url)
                .config()
                .timeout_global(Some(Duration::from_secs(5)))
                .build()
                .header("content-type", "application/json")
                .send(&body[..])
                .is_ok_and(|r| r.status().as_u16() == 200)
        })
        .await
        .unwrap_or(false)
    }

    /// The leader's side of `trigger_vote`: hands the leadership to `to`, a voter of the configuration.
    pub async fn transfer_leader(&self, to: NodeId) -> bool {
        let Some(r) = self.raft() else { return false };
        if !self.is_leader() {
            return false;
        }
        let is_voter = r.metrics().borrow_watched().membership_config.voter_ids().any(|id| id == to);
        is_voter && r.trigger().transfer_leader(to).await.is_ok()
    }

    /// What braft records with a snapshot: the last applied entry's index and term, the current term (`raft_meta`)
    /// and the voters as `ip:peering_port:api_port`. None before the node starts.
    pub fn braft_position(&self) -> Option<(u64, u64, u64, Vec<String>)> {
        let raft = self.raft()?;
        let m = raft.metrics().borrow_watched().clone();
        let (index, term) = m.last_applied.as_ref().map_or((0, 0), |l| (l.index, l.leader_id.term));
        let c = &m.membership_config;
        let peers = c.voter_ids().filter_map(|id| c.get_node(&id).map(|n| n.addr.clone())).collect();
        Some((index, term, m.current_term.max(term), peers))
    }

    /// A snapshot now, waited for (v31 `do_snapshot` on demand).
    pub async fn snapshot_now(&self) -> Result<(), String> {
        let raft = self.raft().ok_or("Could not trigger a snapshot, as node is not initialized.")?;
        let applied = raft.metrics().borrow_watched().last_applied;
        raft.trigger().snapshot().await.map_err(|e| e.to_string())?;
        let mut rx = raft.metrics();
        let deadline = Instant::now() + Duration::from_secs(3600);
        loop {
            if rx.borrow_watched().snapshot >= applied {
                *self.last_snapshot.lock().expect("snapshot") = Instant::now();
                return Ok(());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || tokio::time::timeout(left, rx.changed()).await.is_err() {
                return Err("Snapshot timed out.".into());
            }
        }
    }

    /// v31 `do_snapshot(nodes)`: every `snapshot-interval-seconds`, a snapshot; the leader takes it only when
    /// every peer reports healthy (a recovering follower would have to start over).
    async fn do_timed_snapshot(&self, nodes: &str) {
        if self.last_snapshot.lock().expect("snapshot").elapsed() < Duration::from_secs(self.opts.snapshot_interval_s) {
            return;
        }
        let Some(raft) = self.raft() else { return };
        if self.is_leader() {
            let mut healthy = true;
            for peer in parse_nodes(nodes).unwrap_or_default().into_iter().filter(|p| *p != self.me) {
                let url = peer.api_url("/health");
                let agent = self.agent.clone();
                let ok = tokio::task::spawn_blocking(move || {
                    agent
                        .get(&url)
                        .config()
                        .timeout_global(Some(Duration::from_secs(5)))
                        .build()
                        .call()
                        .is_ok_and(|r| r.status() == 200)
                })
                .await
                .unwrap_or(false);
                if !ok {
                    eprintln!("Peer {peer} reported unhealthy during snapshot pre-check.");
                }
                healthy &= ok;
            }
            if !healthy {
                eprintln!("Unable to trigger snapshot as one or more of the peers reported unhealthy.");
                return;
            }
        }
        *self.last_snapshot.lock().expect("snapshot") = Instant::now();
        if let Err(e) = raft.trigger().snapshot().await {
            eprintln!("Timed snapshot failed, error: {e}");
        }
    }

    /// v31 `ReplicationState::shutdown`: writes refused, the ones in flight waited for, the node stopped.
    pub async fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::Release);
        while self.pending_writes() > 0 {
            eprintln!("pending_writes: {}", self.pending_writes());
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        let node = self.node.write().expect("node").take();
        if let Some(n) = node
            && let Err(e) = n.raft.shutdown().await
        {
            eprintln!("Raft shutdown: {e}");
        }
    }
}
