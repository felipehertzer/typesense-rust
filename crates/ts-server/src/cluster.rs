//! The server in a cluster (`--nodes`): the raft state machine over the routes, the writes a follower sends to
//! the leader (v31 `write_to_leader`), and the writes the server makes on its own sent to the leader as v31 does.

use crate::http;
use crate::routes;
use crate::state::AppState;
use axum::body::Body;
use axum::http::Response;
use std::io;
use std::path::Path;
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use ts_cluster::state_machine::Scope;
use ts_cluster::{Cluster, Machine, Peer, WriteRequest, WriteResponse};

/// Where the raft state lives in the store, next to the data it describes.
pub const RAFT_STATE_KEY: &str = "$RAFT_STATE";

/// The parts of the data dir a snapshot carries (and replaces on install).
pub const DATA_PARTS: [&str; 4] = ["db", "meta", "index", "vectors"];

/// Where a snapshot keeps the analytics events store (v31 `analytics_db_snapshot_name`).
pub const ANALYTICS_PART: &str = "analytics_db";

/// The state machine: a replicated write applied through its route, as the leader received it.
pub struct ServerMachine {
    st: OnceLock<Weak<AppState>>,
}

impl ServerMachine {
    pub fn new() -> Arc<ServerMachine> {
        Arc::new(ServerMachine { st: OnceLock::new() })
    }

    pub fn set_state(&self, st: &Arc<AppState>) {
        let _ = self.st.set(Arc::downgrade(st));
    }

    fn state(&self) -> io::Result<Arc<AppState>> {
        self.st.get().and_then(Weak::upgrade).ok_or_else(|| io::Error::other("the server is not up"))
    }
}

/// A response's parts, its body read whole (a write's response is never a stream).
pub fn response_parts(res: Response<Body>) -> (u16, String, Vec<u8>) {
    let status = res.status().as_u16();
    let content_type = res
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(http::JSON)
        .to_string();
    let body = tokio::runtime::Handle::current()
        .block_on(axum::body::to_bytes(res.into_body(), usize::MAX))
        .map_or_default(|b| b.to_vec());
    (status, content_type, body)
}

impl Machine for ServerMachine {
    fn apply(&self, w: WriteRequest) -> WriteResponse {
        let Ok(st) = self.state() else {
            return WriteResponse {
                status: 503,
                content_type: http::JSON.into(),
                body: br#"{"message": "Not Ready or Lagging"}"#.to_vec(),
            };
        };
        let parts = http::path_parts(&w.path);
        let Some(route) = routes::find(&st.routes, &w.method, &parts) else {
            return WriteResponse {
                status: 404,
                content_type: http::JSON.into(),
                body: br#"{ "message": "Not Found"}"#.to_vec(),
            };
        };
        let handler = route.handler;
        // v31 `skip-writes` (batched_indexer.cpp:312): the log's writes are not applied (to get a node past a
        // write that brings it down), `/config` excepted.
        if st.skip_writes.load(std::sync::atomic::Ordering::Relaxed) && handler != routes::H::Config {
            return WriteResponse {
                status: 422,
                content_type: http::JSON.into(),
                body: br#"{"message": "Skipping write."}"#.to_vec(),
            };
        }
        let r = http::Req {
            params: w.params,
            body: w.body.to_vec(),
            api_key: w.api_key,
            embedded_params: w.embedded_params,
            client_ip: w.client_ip,
            metadata: w.metadata,
        };
        let res = ts_engine::clock::with_time(w.start_ts, || routes::handle(&st, handler, r));
        st.applied_writes.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (status, content_type, body) = response_parts(res);
        WriteResponse { status, content_type, body }
    }

    /// A document write touches its collection's reference component (v31 queues it on the collection);
    /// anything else may touch anything.
    fn scope(&self, w: &WriteRequest) -> Scope {
        use routes::H;
        let Ok(st) = self.state() else { return Scope::All };
        let parts = http::path_parts(&w.path);
        let Some(route) = routes::find(&st.routes, &w.method, &parts) else { return Scope::All };
        match route.handler {
            H::AddDocument
            | H::UpdateDocument
            | H::DeleteDocument
            | H::ImportDocuments
            | H::DeleteDocuments
            | H::UpdateDocuments => match w.params.get("collection").and_then(|c| st.manager.reference_component(c)) {
                Some(set) => Scope::Collections(set),
                None => Scope::All,
            },
            _ => Scope::All,
        }
    }

    fn load_raft_state(&self) -> io::Result<Option<Vec<u8>>> {
        self.state()?.manager.store().get(RAFT_STATE_KEY).map_err(|e| io::Error::other(format!("{e:#}")))
    }

    fn save_raft_state(&self, state: &[u8]) -> io::Result<()> {
        self.state()?.manager.store().insert(RAFT_STATE_KEY, state).map_err(|e| io::Error::other(format!("{e:#}")))
    }

    fn checkpoint(&self, dir: &Path) -> io::Result<Box<dyn FnOnce() -> io::Result<()> + Send>> {
        let st = self.state()?;
        let checkpoint = st.manager.checkpoint_into(dir).map_err(io::Error::other)?;
        // The rate limit rules (v31 leaves its meta store out of a snapshot, so a node that catches up from one
        // has none).
        st.ratelimits.store().checkpoint(&dir.join("meta")).map_err(|e| io::Error::other(format!("{e:#}")))?;
        // v31 `do_snapshot` (raft_server.cpp:657): the analytics events store goes with the data, so a node
        // installing the snapshot does not apply again the events it already holds.
        if let Some(events) = st.manager.analytics().events_store() {
            events.flush().map_err(|e| io::Error::other(format!("{e:#}")))?;
            events.checkpoint(&dir.join(ANALYTICS_PART)).map_err(|e| io::Error::other(format!("{e:#}")))?;
        }
        let dir = dir.to_path_buf();
        Ok(Box::new(move || st.manager.copy_vectors(checkpoint, &dir).map_err(io::Error::other)))
    }

    /// The snapshot marked, and the process started again on it: before anything opens the data dir,
    /// `finish_install` puts the snapshot's data in place (v31 swaps the store and reloads in the process).
    fn install(&self, state_dir: &Path, snapshot_dir: &Path) -> io::Result<()> {
        ts_cluster::snapshot::mark_install(state_dir, snapshot_dir)?;
        eprintln!("Restarting on the snapshot at {}.", snapshot_dir.display());
        restart()
    }
}

/// The process replaced by a new run of itself, with the same arguments and environment.
fn restart() -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe()?;
    let err = std::process::Command::new(exe).args(std::env::args_os().skip(1)).exec();
    Err(err)
}

/// v31 `write_to_leader`: a write received by a follower, sent to the leader's API as it came (the client's
/// key with it; v31 sends the node's bootstrap key instead), its answer passed back.
pub async fn forward(
    leader: &Peer,
    method: &str,
    path_and_query: &str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
) -> Response<Body> {
    let url = leader.api_url(path_and_query);
    let method = method.to_string();
    let r = tokio::task::spawn_blocking(move || -> Result<(u16, String, Vec<u8>), String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_millis(4000)))
            .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
            .build()
            .into();
        let req = ureq::http::Request::builder().method(method.as_str()).uri(&url);
        let req = headers.iter().fold(req, |r, (k, v)| r.header(k, v));
        let req = req.body(body).map_err(|e| e.to_string())?;
        let mut res = agent.run(req).map_err(|e| e.to_string())?;
        let status = res.status().as_u16();
        let content_type =
            res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or(http::JSON).to_string();
        let body = res.body_mut().with_config().limit(u64::MAX).read_to_vec().map_err(|e| e.to_string())?;
        Ok((status, content_type, body))
    })
    .await;
    match r {
        Ok(Ok((status, content_type, body))) => http::respond(status, &content_type, body),
        Ok(Err(e)) => {
            eprintln!("Forwarding the write to the leader at {}: {e}", leader.api_url(""));
            http::message(500, "Could not reach the leader.")
        }
        Err(_) => http::message(500, "Internal error."),
    }
}

/// The writes the server makes on its own (analytics, conversations), sent to the leader's API with the
/// bootstrap key, as v31 does (`get_leader_url()` and `HttpClient` with `send_ts_api_header`).
pub struct LeaderWrites {
    pub cluster: Arc<Cluster>,
    pub api_key: String,
}

impl ts_engine::manager::InternalWrites for LeaderWrites {
    fn send(&self, method: &str, path_and_query: &str, body: &[u8]) -> (u16, String) {
        let Some(leader) = self.cluster.leader() else { return (500, "Leader URL is empty".into()) };
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(10)))
            .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
            .build()
            .into();
        let req = ureq::http::Request::builder()
            .method(method)
            .uri(leader.api_url(path_and_query))
            .header("x-typesense-api-key", &self.api_key)
            .header("content-type", "application/json")
            .body(body.to_vec());
        let Ok(req) = req else { return (500, "bad request".into()) };
        match agent.run(req) {
            Ok(mut res) => {
                let status = res.status().as_u16();
                (status, res.body_mut().with_config().limit(u64::MAX).read_to_string().unwrap_or_default())
            }
            Err(e) => (500, e.to_string()),
        }
    }

    fn is_leader(&self) -> bool {
        self.cluster.is_leader()
    }
}
