//! Nodes in one process, each with a key-value machine and its peering server: leader election, writes through
//! the leader, a follower's refusal naming the leader, a node added from the nodes file catching up from a
//! snapshot, and a new leader after the old one stops.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_cluster::{Cluster, ClusterOptions, Machine, WriteError, WriteRequest, WriteResponse};

#[derive(Default)]
struct Kv {
    data: Mutex<BTreeMap<String, String>>,
    raft: Mutex<Option<Vec<u8>>>,
    installs: Mutex<usize>,
}

impl Machine for Kv {
    fn apply(&self, req: WriteRequest) -> WriteResponse {
        let text = String::from_utf8(req.body.to_vec()).unwrap();
        let (k, v) = text.split_once('=').unwrap();
        self.data.lock().unwrap().insert(k.to_string(), v.to_string());
        WriteResponse { status: 201, content_type: "text/plain".into(), body: format!("{k} set").into_bytes() }
    }
    fn load_raft_state(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.raft.lock().unwrap().clone())
    }
    fn save_raft_state(&self, state: &[u8]) -> io::Result<()> {
        *self.raft.lock().unwrap() = Some(state.to_vec());
        Ok(())
    }
    fn checkpoint(&self, dir: &Path) -> io::Result<Box<dyn FnOnce() -> io::Result<()> + Send>> {
        std::fs::create_dir_all(dir.join("db"))?;
        std::fs::write(dir.join("db/kv.json"), serde_json::to_vec(&*self.data.lock().unwrap())?)?;
        std::fs::write(dir.join("db/raft.json"), self.raft.lock().unwrap().clone().unwrap_or_default())?;
        Ok(Box::new(|| Ok(())))
    }
    fn install(&self, _state_dir: &Path, snapshot_dir: &Path) -> io::Result<()> {
        let kv = std::fs::read(snapshot_dir.join("data/db/kv.json"))?;
        *self.data.lock().unwrap() = serde_json::from_slice(&kv)?;
        *self.installs.lock().unwrap() += 1;
        Ok(())
    }
}

struct TestNode {
    cluster: Arc<Cluster>,
    kv: Arc<Kv>,
    server: tokio::task::JoinHandle<()>,
}

fn options(dir: &Path, port: u16, nodes: &Path) -> ClusterOptions {
    ClusterOptions {
        state_dir: dir.to_path_buf(),
        peering_ip: "127.0.0.1".into(),
        peering_port: port,
        api_port: port + 1,
        nodes_path: nodes.to_string_lossy().into_owned(),
        election_timeout_ms: 300,
        healthy_read_lag: 1000,
        healthy_write_lag: 500,
        snapshot_interval_s: 3600,
        reset_peers_on_error: false,
        logs_kept_after_snapshot: 0,
        api_https: false,
        api_key: String::new(),
    }
}

async fn start(dir: PathBuf, listener: tokio::net::TcpListener, nodes: &Path) -> TestNode {
    let port = listener.local_addr().unwrap().port();
    let cluster = Cluster::new(options(&dir, port, nodes));
    let kv = Arc::new(Kv::default());
    cluster.start(kv.clone(), &AtomicBool::new(false)).await.unwrap();
    let app = ts_cluster::network::router(cluster.clone());
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    TestNode { cluster, kv, server }
}

async fn wait_for<F: Fn() -> bool>(what: &str, f: F) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(20), "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn write(body: &str) -> WriteRequest {
    WriteRequest { method: "POST".into(), path: "/kv".into(), body: body.as_bytes().into(), ..Default::default() }
}

/// The node leading now. With 300 ms elections a loaded machine can move the leadership between any two steps of
/// a test, so each step asks again rather than keeping the first leader.
async fn leader_of(nodes: &[TestNode]) -> usize {
    wait_for("a leader", || nodes.iter().any(|n| n.cluster.is_leader())).await;
    nodes.iter().position(|n| n.cluster.is_leader()).unwrap()
}

/// Writes `body` through whichever node leads, again on the next leader when the leadership moved under the write
/// (the writes here set a key to a value, so a second apply changes nothing).
async fn write_on_leader(nodes: &[TestNode], body: &str) -> WriteResponse {
    let t = Instant::now();
    loop {
        let l = leader_of(nodes).await;
        match nodes[l].cluster.write(write(body)).await {
            Ok(r) => return r,
            Err(e) => {
                assert!(t.elapsed() < Duration::from_secs(20), "write {body}: {e:?}");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_nodes_replicate_through_the_leader() {
    let root = tempfile::tempdir().unwrap();
    let mut listeners = Vec::new();
    for _ in 0..4 {
        listeners.push(tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap());
    }
    let ports: Vec<u16> = listeners.iter().map(|l| l.local_addr().unwrap().port()).collect();
    let nodes_file = root.path().join("nodes");
    let config = |n: usize| ports[..n].iter().map(|p| format!("127.0.0.1:{p}:{}", p + 1)).collect::<Vec<_>>().join(",");
    std::fs::write(&nodes_file, config(3)).unwrap();

    let mut nodes = Vec::new();
    let mut ls = listeners.into_iter();
    for i in 0..3 {
        nodes.push(start(root.path().join(format!("n{i}")), ls.next().unwrap(), &nodes_file).await);
    }
    wait_for("a leader", || nodes.iter().filter(|n| n.cluster.is_leader()).count() == 1).await;
    let r = write_on_leader(&nodes, "a=1").await;
    assert_eq!((r.status, r.body.as_slice()), (201, b"a set".as_slice()));
    wait_for("the write everywhere", || {
        nodes.iter().all(|n| n.kv.data.lock().unwrap().get("a").is_some_and(|v| v == "1"))
    })
    .await;

    // A follower names the leader: another node of the cluster, the one it follows.
    let follower = (leader_of(&nodes).await + 1) % 3;
    match nodes[follower].cluster.write(write("b=2")).await {
        Err(WriteError::NotLeader(p)) => {
            assert_ne!(p, *nodes[follower].cluster.me());
            assert!(nodes.iter().any(|n| *n.cluster.me() == p), "{p:?} is not a node of the cluster");
        }
        other => panic!("expected the leader, got {other:?}"),
    }
    wait_for("the follower knows the leader", || {
        nodes[follower].cluster.leader().is_some_and(|l| l != *nodes[follower].cluster.me())
    })
    .await;
    wait_for("the leader's status", || {
        nodes.iter().any(|n| {
            let s = n.cluster.status();
            s["state"] == "LEADER" && s["committed_index"] == s["known_applied_index"]
        })
    })
    .await;

    // A snapshot on every node (the log up to it purged), then a fourth node in the nodes file: the leader adds it
    // and it catches up from the snapshot, then from the log. Every node, because the leadership can move meanwhile,
    // and a leader that still held the whole log would rightly send it the log instead.
    for i in 0..20 {
        write_on_leader(&nodes, &format!("k{i}={i}")).await;
    }
    for (n, node) in nodes.iter().enumerate() {
        node.cluster.snapshot_now().await.unwrap();
        // The log behind the snapshot is purged after it is built.
        wait_for("the log purged", || {
            use openraft::async_runtime::WatchReceiver;
            let m = node.cluster.raft().unwrap().metrics().borrow_watched().clone();
            m.purged.is_some() && m.purged == m.snapshot
        })
        .await;
        assert!(ts_cluster::cluster::has_completed_snapshot(&root.path().join(format!("n{n}"))));
    }
    std::fs::write(&nodes_file, config(4)).unwrap();
    nodes.push(start(root.path().join("n3"), ls.next().unwrap(), &nodes_file).await);
    // The leader adds it; a change discarded because the leadership moved is made again by the next leader.
    let t = Instant::now();
    loop {
        let l = leader_of(&nodes).await;
        nodes[l].cluster.refresh_nodes(&config(4), 10, false).await;
        write_on_leader(&nodes, "after=1").await;
        let caught_up = Instant::now();
        while nodes[3].kv.data.lock().unwrap().get("after").is_none() && caught_up.elapsed() < Duration::from_secs(5) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        if nodes[3].kv.data.lock().unwrap().get("after").is_some() {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(30), "timed out waiting for the new node to catch up");
    }
    assert_eq!(nodes[3].kv.data.lock().unwrap().get("k19").map(String::as_str), Some("19"));
    assert_eq!(*nodes[3].kv.installs.lock().unwrap(), 1, "caught up from the snapshot");
    wait_for("the new node follows a leader", || {
        nodes.iter().any(|n| n.cluster.status()["state"] == "LEADER") && nodes[3].cluster.leader().is_some()
    })
    .await;

    // The leader stops: another one is elected, and writes go on.
    let leader = leader_of(&nodes).await;
    nodes[leader].cluster.shutdown().await;
    nodes[leader].server.abort();
    wait_for("a new leader", || nodes.iter().enumerate().any(|(i, n)| i != leader && n.cluster.is_leader())).await;
    write_on_leader(&nodes, "c=3").await;
    wait_for("the write on the live nodes", || {
        nodes
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != leader)
            .all(|(_, n)| n.kv.data.lock().unwrap().get("c").is_some())
    })
    .await;
    for (i, n) in nodes.iter().enumerate() {
        if i != leader {
            n.cluster.shutdown().await;
        }
        n.server.abort();
    }
}

/// Writes in their own lanes: `lane/key=value`, `scope` = the lane; `slow` in the value sleeps 1.5 s.
#[derive(Default)]
struct Lanes {
    log: Mutex<Vec<String>>,
    raft: Mutex<Option<Vec<u8>>>,
}

impl Machine for Lanes {
    fn apply(&self, req: WriteRequest) -> WriteResponse {
        let text = String::from_utf8(req.body.to_vec()).unwrap();
        if text.contains("slow") {
            std::thread::sleep(Duration::from_millis(1500));
        }
        self.log.lock().unwrap().push(text);
        WriteResponse { status: 200, ..Default::default() }
    }
    fn scope(&self, req: &WriteRequest) -> ts_cluster::state_machine::Scope {
        let text = String::from_utf8_lossy(&req.body).into_owned();
        match text.split_once('/') {
            Some((lane, _)) => {
                ts_cluster::state_machine::Scope::Collections(std::iter::once(lane.to_string()).collect())
            }
            None => ts_cluster::state_machine::Scope::All,
        }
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn writes_on_other_collections_are_not_held_by_a_slow_one() {
    let root = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let cluster = Cluster::new(options(root.path(), port, Path::new("")));
    let m = Arc::new(Lanes::default());
    cluster.start(m.clone(), &AtomicBool::new(false)).await.unwrap();
    let app = ts_cluster::network::router(cluster.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    wait_for("leader", || cluster.is_leader()).await;

    let started = Instant::now();
    let (c1, c2, c3) = (cluster.clone(), cluster.clone(), cluster.clone());
    let slow = tokio::spawn(async move { c1.write(write("a/1=slow")).await.unwrap() });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let same_lane = tokio::spawn(async move { c2.write(write("a/2=after-slow")).await.unwrap() });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let other_lane = c3.write(write("b/1=fast")).await.unwrap();
    assert_eq!(200, other_lane.status);
    assert!(started.elapsed() < Duration::from_millis(1200), "the other collection waited for the slow write");
    slow.await.unwrap();
    same_lane.await.unwrap();
    let log = m.log.lock().unwrap().clone();
    let pos = |s: &str| log.iter().position(|x| x == s).unwrap();
    assert!(pos("b/1=fast") < pos("a/1=slow"));
    assert!(pos("a/1=slow") < pos("a/2=after-slow"), "a lane keeps log order");

    // A write of any scope waits for everything before it.
    let c4 = cluster.clone();
    let slow2 = tokio::spawn(async move { c4.write(write("c/1=slow")).await.unwrap() });
    tokio::time::sleep(Duration::from_millis(100)).await;
    cluster.write(write("global")).await.unwrap();
    slow2.await.unwrap();
    let log = m.log.lock().unwrap().clone();
    assert!(log.iter().position(|x| x == "c/1=slow") < log.iter().position(|x| x == "global"));
    cluster.shutdown().await;
    server.abort();
}

/// A document write runs in its collection's lane, still running after the state machine took it: the node counts
/// it applied (`known_applied_index`) only once it has finished, and in `queued_writes` meanwhile, so a client that
/// waits for a follower's applied index (the API tests' `waitForNodeSync`) then reads the write there.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_write_counts_as_applied_once_it_has_finished() {
    use openraft::async_runtime::WatchReceiver;
    let root = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let cluster = Cluster::new(options(root.path(), port, Path::new("")));
    let m = Arc::new(Lanes::default());
    cluster.start(m.clone(), &AtomicBool::new(false)).await.unwrap();
    let app = ts_cluster::network::router(cluster.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    wait_for("leader", || cluster.is_leader()).await;
    wait_for("the leader's first entry applied", || {
        let s = cluster.status();
        s["last_index"] != 0 && s["known_applied_index"] == s["last_index"] && s["queued_writes"] == 0
    })
    .await;
    let before = cluster.status()["last_index"].as_u64().unwrap();

    let c = cluster.clone();
    let slow = tokio::spawn(async move { c.write(write("a/1=slow")).await.unwrap() });
    wait_for("the write taken by the state machine", || {
        cluster.raft().unwrap().metrics().borrow_watched().last_applied.is_some_and(|l| l.index == before + 1)
    })
    .await;
    let s = cluster.status();
    assert!(!m.log.lock().unwrap().iter().any(|x| x == "a/1=slow"), "the slow write finished before the check");
    assert_eq!(s["last_index"], before + 1);
    assert_eq!(s["known_applied_index"], before, "a write still running counts as applied: {s}");
    assert_eq!(s["queued_writes"], 1);

    assert_eq!(200, slow.await.unwrap().status);
    let s = cluster.status();
    assert_eq!(s["known_applied_index"], before + 1, "{s}");
    assert_eq!(s["queued_writes"], 0);
    cluster.shutdown().await;
    server.abort();
}
