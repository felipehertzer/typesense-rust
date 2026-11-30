//! Raft between nodes (v31: braft over brpc on the peering port): JSON over HTTP on `--peering-port`, a
//! snapshot as one streamed request.

use crate::cluster::Cluster;
use crate::snapshot::{self, ArchiveReader, DATA, SnapshotFiles, Unpacker};
use crate::state_machine::Snapshot;
use crate::types::{Node, NodeId, Peer, SnapshotMeta, TypeConfig, Vote};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use futures_util::StreamExt;
use openraft::errors::{NetworkError, RPCError, ReplicationClosed, StreamingError, Unreachable};
use openraft::network::RPCOption;
use openraft::raft::{
    AppendEntriesRequest, AppendResult, SnapshotResponse, StreamAppendResult, TransferLeaderRequest,
    TransferLeaderResponse, VoteRequest, VoteResponse,
};
use openraft::{RaftNetworkFactory, RaftNetworkV2};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

type RpcErr = RPCError<TypeConfig>;

/// Connections to the peers (v31 `raft_rpc_channel_connect_timeout_ms` 2000).
#[derive(Clone)]
pub struct NetworkFactory {
    agent: ureq::Agent,
}

impl NetworkFactory {
    pub fn new() -> NetworkFactory {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_millis(2000)))
            .user_agent("typesense-rust-raft")
            .build()
            .into();
        NetworkFactory { agent }
    }
}

impl Default for NetworkFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl RaftNetworkFactory<TypeConfig> for NetworkFactory {
    type Network = Network;

    async fn new_client(&mut self, target: NodeId, node: &Node) -> Network {
        Network { target, peer: Peer::parse(&node.addr), addr: node.addr.clone(), agent: self.agent.clone() }
    }
}

pub struct Network {
    target: NodeId,
    peer: Option<Peer>,
    addr: String,
    agent: ureq::Agent,
}

#[derive(Serialize, Deserialize)]
struct SnapshotPrelude {
    vote: Vote,
    meta: SnapshotMeta,
}

fn unreachable(e: impl std::fmt::Display) -> Unreachable<TypeConfig> {
    Unreachable::from_string(e.to_string())
}

/// A failed call: no connection is the peer unreachable (openraft backs off), anything else a network error.
fn call_error(e: ureq::Error) -> RpcErr {
    match e {
        ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::Io(_) => {
            RPCError::Unreachable(unreachable(e))
        }
        e => RPCError::Network(NetworkError::from_string(e.to_string())),
    }
}

impl Network {
    fn url(&self, path: &str) -> Result<String, Unreachable<TypeConfig>> {
        match &self.peer {
            Some(p) => Ok(format!("http://{}{path}", p.peering_addr())),
            None => Err(unreachable(format!("node {} has no peering address: {}", self.target, self.addr))),
        }
    }

    async fn post<Req: Serialize, Resp: DeserializeOwned + Send + 'static>(
        &self,
        path: &str,
        req: &Req,
        ttl: Duration,
    ) -> Result<Resp, RpcErr> {
        let url = self.url(path)?;
        let body = serde_json::to_vec(req).map_err(|e| RPCError::Network(NetworkError::new(&e)))?;
        let agent = self.agent.clone();
        tokio::task::spawn_blocking(move || {
            let res = agent
                .post(&url)
                .config()
                .timeout_global(Some(ttl))
                .build()
                .header("content-type", "application/json")
                .send(&body[..]);
            let mut res = res.map_err(call_error)?;
            let status = res.status().as_u16();
            let bytes = res.body_mut().with_config().limit(u64::MAX).read_to_vec().map_err(call_error)?;
            if status != 200 {
                return Err(RPCError::Network(NetworkError::from_string(format!(
                    "{url}: {status} {}",
                    String::from_utf8_lossy(&bytes)
                ))));
            }
            serde_json::from_slice(&bytes).map_err(|e| RPCError::Network(NetworkError::new(&e)))
        })
        .await
        .map_err(|e| RPCError::Network(NetworkError::from_string(e.to_string())))?
    }
}

impl RaftNetworkV2<TypeConfig> for Network {
    type SnapshotData = SnapshotFiles;

    async fn append_entries(
        &mut self,
        rpc: AppendEntriesRequest<TypeConfig>,
        option: RPCOption,
    ) -> Result<AppendResult<TypeConfig>, RpcErr> {
        let r: StreamAppendResult<TypeConfig> = self.post("/raft/append", &rpc, option.hard_ttl()).await?;
        Ok(r.map_err(Into::into))
    }

    async fn vote(
        &mut self,
        rpc: VoteRequest<TypeConfig>,
        option: RPCOption,
    ) -> Result<VoteResponse<TypeConfig>, RpcErr> {
        self.post("/raft/vote", &rpc, option.hard_ttl()).await
    }

    async fn pre_vote(
        &mut self,
        rpc: VoteRequest<TypeConfig>,
        option: RPCOption,
    ) -> Result<VoteResponse<TypeConfig>, RpcErr> {
        self.post("/raft/pre_vote", &rpc, option.hard_ttl()).await
    }

    /// The leader handing its leadership to this node (`trigger_vote`).
    async fn transfer_leader(
        &mut self,
        req: TransferLeaderRequest<TypeConfig>,
        option: RPCOption,
    ) -> Result<TransferLeaderResponse<TypeConfig>, RpcErr> {
        self.post("/raft/handle_transfer", &req, option.hard_ttl()).await
    }

    /// The snapshot's data as one request (v31 sends it in `snapshot-max-byte-count-per-rpc` pieces).
    async fn full_snapshot(
        &mut self,
        vote: Vote,
        snapshot: Snapshot,
        cancel: impl Future<Output = ReplicationClosed> + openraft::OptionalSend + 'static,
        _option: RPCOption,
    ) -> Result<SnapshotResponse<TypeConfig>, StreamingError<TypeConfig>> {
        let url = self.url("/raft/snapshot")?;
        let prelude = serde_json::to_vec(&SnapshotPrelude { vote, meta: snapshot.meta.clone() })
            .map_err(|e| StreamingError::Network(NetworkError::new(&e)))?;
        let data = snapshot.snapshot.data();
        let agent = self.agent.clone();
        let send =
            tokio::task::spawn_blocking(move || -> Result<SnapshotResponse<TypeConfig>, StreamingError<TypeConfig>> {
                let reader =
                    ArchiveReader::new(&data, prelude).map_err(|e| StreamingError::Network(NetworkError::new(&e)))?;
                let res = agent
                    .post(&url)
                    .header("content-type", "application/octet-stream")
                    .send(ureq::SendBody::from_owned_reader(reader));
                let mut res = res.map_err(|e| match call_error(e) {
                    RPCError::Unreachable(u) => StreamingError::Unreachable(u),
                    RPCError::Network(n) => StreamingError::Network(n),
                    other => StreamingError::Network(NetworkError::from_string(other.to_string())),
                })?;
                let status = res.status().as_u16();
                let bytes = res
                    .body_mut()
                    .with_config()
                    .limit(u64::MAX)
                    .read_to_vec()
                    .map_err(|e| StreamingError::Network(NetworkError::new(&e)))?;
                if status != 200 {
                    return Err(StreamingError::Network(NetworkError::from_string(format!(
                        "{status} {}",
                        String::from_utf8_lossy(&bytes)
                    ))));
                }
                serde_json::from_slice(&bytes).map_err(|e| StreamingError::Network(NetworkError::new(&e)))
            });
        tokio::select! {
            r = send => r.map_err(|e| StreamingError::Network(NetworkError::from_string(e.to_string())))?,
            closed = cancel => Err(StreamingError::Closed(closed)),
        }
    }
}

fn json<T: Serialize>(v: &T) -> Response {
    match serde_json::to_vec(v) {
        Ok(b) => ([(axum::http::header::CONTENT_TYPE, "application/json")], b).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// The request's JSON, or the 400 to answer.
fn parse<T: DeserializeOwned>(b: &[u8]) -> Result<T, Box<Response>> {
    serde_json::from_slice(b).map_err(|e| Box::new((StatusCode::BAD_REQUEST, e.to_string()).into_response()))
}

async fn append(State(c): State<Arc<Cluster>>, body: Bytes) -> Response {
    let req: AppendEntriesRequest<TypeConfig> = match parse(&body) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let Some(raft) = c.raft() else { return (StatusCode::SERVICE_UNAVAILABLE, "not started").into_response() };
    match raft.append_entries(req).await {
        Ok(r) => json::<StreamAppendResult<TypeConfig>>(&r.map_err(Into::into)),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, e.to_string()).into_response(),
    }
}

async fn vote(State(c): State<Arc<Cluster>>, body: Bytes) -> Response {
    let req: VoteRequest<TypeConfig> = match parse(&body) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let Some(raft) = c.raft() else { return (StatusCode::SERVICE_UNAVAILABLE, "not started").into_response() };
    match raft.vote(req).await {
        Ok(r) => json(&r),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, e.to_string()).into_response(),
    }
}

async fn pre_vote(State(c): State<Arc<Cluster>>, body: Bytes) -> Response {
    let req: VoteRequest<TypeConfig> = match parse(&body) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let Some(raft) = c.raft() else { return (StatusCode::SERVICE_UNAVAILABLE, "not started").into_response() };
    match raft.pre_vote(req).await {
        Ok(r) => json(&r),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, e.to_string()).into_response(),
    }
}

/// A snapshot from the leader: unpacked under `<state>/snapshot/temp-*`, then installed.
async fn install(State(c): State<Arc<Cluster>>, body: Body) -> Response {
    let tmp = match snapshot::temp_dir(c.state_dir()) {
        Ok(t) => t,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Bytes>(16);
    let data = tmp.join(DATA);
    let unpack = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<u8>> {
        let mut u = Unpacker::new(&data);
        while let Some(chunk) = rx.blocking_recv() {
            u.push(&chunk)?;
        }
        if !u.is_done() {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "the snapshot stream ended early"));
        }
        Ok(u.prelude)
    });
    let mut stream = body.into_data_stream();
    let mut failed = None;
    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(b) => {
                if tx.send(b).await.is_err() {
                    break;
                }
            }
            Err(e) => {
                failed = Some(e.to_string());
                break;
            }
        }
    }
    drop(tx);
    let unpacked = unpack.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()));
    let result = match (failed, unpacked) {
        (Some(e), _) | (None, Err(e)) => Err(e),
        (None, Ok(prelude)) => match serde_json::from_slice::<SnapshotPrelude>(&prelude) {
            Err(e) => Err(e.to_string()),
            Ok(p) => match c.raft() {
                None => Err("not started".to_string()),
                Some(raft) => {
                    let snap = Snapshot { meta: p.meta, snapshot: SnapshotFiles { dir: tmp.clone() } };
                    raft.install_full_snapshot(p.vote, snap).await.map_err(|e| e.to_string())
                }
            },
        },
    };
    // Installed, it was moved to its place; refused or broken, it goes.
    let _ = std::fs::remove_dir_all(&tmp);
    match result {
        Ok(r) => json(&r),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, e).into_response(),
    }
}

/// The leader hands its leadership to this node: it campaigns at once, with the leader's authorization.
async fn handle_transfer(State(c): State<Arc<Cluster>>, body: Bytes) -> Response {
    let req: TransferLeaderRequest<TypeConfig> = match parse(&body) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let Some(raft) = c.raft() else { return (StatusCode::SERVICE_UNAVAILABLE, "not started").into_response() };
    match raft.handle_transfer_leader(req).await {
        Ok(r) => json(&r),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, e.to_string()).into_response(),
    }
}

/// A follower's `trigger_vote`: this leader hands the leadership to it.
async fn transfer_leader(State(c): State<Arc<Cluster>>, body: Bytes) -> Response {
    let to: NodeId = match parse(&body) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    if c.transfer_leader(to).await {
        json(&true)
    } else {
        (StatusCode::CONFLICT, "not the leader, or not a voter").into_response()
    }
}

/// The peering port's routes.
pub fn router(cluster: Arc<Cluster>) -> Router {
    Router::new()
        .route("/raft/append", post(append))
        .route("/raft/transfer_leader", post(transfer_leader))
        .route("/raft/handle_transfer", post(handle_transfer))
        .route("/raft/vote", post(vote))
        .route("/raft/pre_vote", post(pre_vote))
        .route("/raft/snapshot", post(install))
        .layer(DefaultBodyLimit::disable())
        .with_state(cluster)
}
