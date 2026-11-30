//! v31 `test/raft_server_test.cpp`, ported (see `src/lib.rs`): v31's `ReplicationState` is `ts_cluster::Cluster`,
//! its braft node openraft's over `ts_cluster`'s log store and network, `handle_gzip` is the server's
//! `http::GzipStream`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use ts_cluster::cluster::{has_completed_snapshot, has_persisted_raft_state};
use ts_cluster::nodes::{hostname2ipstr, resolve_node_hosts, to_nodes_config};
use ts_cluster::types::{Entry, LogId, Membership, Peer, SnapshotMeta, StoredMembership};
use ts_cluster::{Cluster, ClusterOptions, Machine, WriteRequest, WriteResponse};
use ts_server::http::GzipStream;
use ts_v31_tests::*;

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
}

/// v31 `NoopStateMachine`.
#[derive(Default)]
struct NoopStateMachine {
    raft: Mutex<Option<Vec<u8>>>,
}

impl Machine for NoopStateMachine {
    fn apply(&self, _req: WriteRequest) -> WriteResponse {
        WriteResponse::default()
    }
    fn load_raft_state(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.raft.lock().unwrap().clone())
    }
    fn save_raft_state(&self, state: &[u8]) -> io::Result<()> {
        *self.raft.lock().unwrap() = Some(state.to_vec());
        Ok(())
    }
    fn checkpoint(&self, dir: &Path) -> io::Result<Box<dyn FnOnce() -> io::Result<()> + Send>> {
        std::fs::create_dir_all(dir)?;
        Ok(Box::new(|| Ok(())))
    }
    fn install(&self, _state_dir: &Path, _snapshot_dir: &Path) -> io::Result<()> {
        Ok(())
    }
}

/// v31's `Config` defaults for a `ReplicationState`, on `peer` with `raft_dir` as the state dir.
fn options(peer: &str, raft_dir: &str, nodes_path: &str) -> ClusterOptions {
    let p = Peer::parse(peer).unwrap();
    ClusterOptions {
        state_dir: PathBuf::from(raft_dir),
        peering_ip: p.ip,
        peering_port: p.peering_port,
        api_port: p.api_port,
        nodes_path: nodes_path.to_string(),
        election_timeout_ms: 300,
        healthy_read_lag: 1000,
        healthy_write_lag: 500,
        snapshot_interval_s: 3600,
        reset_peers_on_error: false,
        logs_kept_after_snapshot: 1000,
        api_https: false,
        api_key: String::new(),
    }
}

/// v31 `TestRaftNode`: a node with its peering server, started with no initial configuration (like a node
/// with unresolved peers).
struct TestRaftNode {
    rt: tokio::runtime::Runtime,
    cluster: Option<Arc<Cluster>>,
}

impl TestRaftNode {
    fn new() -> Self {
        TestRaftNode { rt: rt(), cluster: None }
    }

    fn start(&mut self, peer: &str, raft_dir: &str) -> i32 {
        let cluster = Cluster::new(options(peer, raft_dir, ""));
        let p = Peer::parse(peer).unwrap();
        let c = cluster.clone();
        let r = self.rt.block_on(async move {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", p.peering_port)).await.map_err(|e| e.to_string())?;
            let router = ts_cluster::network::router(c.clone());
            tokio::spawn(async move {
                let _ = axum::serve(listener, router).await;
            });
            c.start_with(Arc::new(NoopStateMachine::default()), None).await
        });
        self.cluster = Some(cluster);
        match r {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("Fail to init peering node: {e}");
                -1
            }
        }
    }

    fn node(&self) -> &Arc<Cluster> {
        self.cluster.as_ref().unwrap()
    }

    fn wait_for_leader(&self) -> bool {
        for _ in 0..100 {
            if self.node().is_leader() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.node().is_leader()
    }

    /// The voters, as braft `PeerId`s.
    fn peers(&self) -> Vec<String> {
        let raft = self.node().raft().unwrap();
        use openraft::async_runtime::WatchReceiver;
        let m = raft.metrics().borrow_watched().membership_config.clone();
        let mut out: Vec<String> = m.voter_ids().filter_map(|id| m.get_node(&id).map(|n| n.addr.clone())).collect();
        out.sort();
        out
    }
}

impl Drop for TestRaftNode {
    fn drop(&mut self) {
        if let Some(c) = &self.cluster {
            self.rt.block_on(c.shutdown());
        }
    }
}

fn membership_of(peer: &str) -> Membership {
    let p = Peer::parse(peer).unwrap();
    Membership::new(vec![[p.id()].into_iter().collect()], [(p.id(), p.node())].into_iter().collect::<std::collections::BTreeMap<_, _>>()).unwrap()
}

/// v31 `append_configuration_entry`: the first entry of the log at `log_dir`, a configuration of `peer`.
/// DEV: openraft's log starts at index 0 with term 0 (braft's at index 1, the test's term 1), as
/// `Raft::initialize` writes it.
fn append_configuration_entry(log_dir: &str, peer: &str) {
    let store = ts_cluster::log_store::LogStore::open(Path::new(log_dir)).unwrap();
    let id = Peer::parse(peer).unwrap().id();
    let entry = Entry { log_id: LogId::new(openraft::impls::leader_id_adv::LeaderId { term: 0, node_id: id }, 0), payload: openraft::EntryPayload::Membership(membership_of(peer)) };
    store.force_membership(&entry).unwrap();
}

/// v31 `save_snapshot`: a completed snapshot (term 1, index 5) whose configuration is `peer`. `raft_dir` is the
/// state dir (v31 passes its `snapshot` directory).
fn save_snapshot(raft_dir: &str, peer: &str) {
    let id = Peer::parse(peer).unwrap().id();
    let last = LogId::new(openraft::impls::leader_id_adv::LeaderId { term: 1, node_id: id }, 5);
    let meta = SnapshotMeta { last_log_id: Some(last.clone()), last_membership: StoredMembership::new(Some(last), membership_of(peer)) };
    let tmp = ts_cluster::snapshot::temp_dir(Path::new(raft_dir)).unwrap();
    ts_cluster::snapshot::commit(Path::new(raft_dir), &tmp, &meta).unwrap();
}

fn gzip_compress(payload: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(payload).unwrap();
    e.finish().unwrap()
}

fn matches_either_ip_version(result: &str, ipv4_version: &str, ipv6_version: &str) -> bool {
    result == ipv4_version || result == ipv6_version
}

fn is_ipv4(s: &str) -> bool {
    s.parse::<std::net::Ipv4Addr>().is_ok()
}

fn is_ipv6_with_brackets(s: &str) -> bool {
    s.len() >= 2 && s.starts_with('[') && s.ends_with(']') && s[1..s.len() - 1].parse::<std::net::Ipv6Addr>().is_ok()
}
