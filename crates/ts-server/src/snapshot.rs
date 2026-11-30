//! v31 `POST /operations/snapshot` with `snapshot_path` (`OnDemandSnapshotClosure::Run`, raft_server.cpp:1360):
//! the raft snapshot as braft lays it out, put in `<path>/state`, so v31 (or v29, or this server) starts from
//! `<path>` as its data dir.

use crate::state::AppState;
use std::path::Path;
use std::sync::atomic::Ordering;
use ts_cluster::braft;
use ts_engine::manager::SnapshotError;

/// Writes `<path>/state/snapshot/snapshot_<index>/` — the store's checkpoint (`db_snapshot`), the analytics events
/// store's (`analytics_db_snapshot`), `__raft_snapshot_meta` — and `<path>/state/meta/raft_meta`. With them, the
/// index snapshots and vectors that go with the checkpoint (`index/`, `vectors/`, outside braft's file list), so
/// this server starts from it without indexing again. A node alone has no raft log: the snapshot gets the writes
/// applied since the start as its index, term 1, and the node's own address as the peers.
///
/// Deviation: v31 copies over what `<path>/state` holds, older snapshots included, and braft loads the one with
/// the highest index; here the older `snapshot_*` go, so the one written is the one loaded. The server's own data
/// dir is refused (v31 would copy its state onto itself).
pub fn external(st: &AppState, path: &Path) -> Result<(), SnapshotError> {
    let data_dir = Path::new(st.config.str("data-dir"));
    if let (Ok(a), Ok(b)) = (std::path::absolute(path), std::path::absolute(data_dir))
        && (a == b || std::fs::canonicalize(&a).ok().zip(std::fs::canonicalize(&b).ok()).is_some_and(|(a, b)| a == b))
    {
        return Err(SnapshotError::BadPath("The snapshot path cannot be the server's data directory.".into()));
    }
    let (index, term, vote_term, peers, me) = match st.cluster.get() {
        Some(c) => {
            let (index, term, vote_term, peers) =
                c.braft_position().ok_or_else(|| SnapshotError::Failed("The node is not initialized.".into()))?;
            (index, term, vote_term, peers, c.me().to_string())
        }
        None => {
            let cfg = &st.config;
            let ip = ts_cluster::nodes::peering_ip(cfg.str("peering-address"), cfg.str("peering-subnet"))
                .map_err(SnapshotError::Failed)?;
            let me = format!("{ip}:{}:{}", cfg.int("peering-port"), cfg.api_port());
            (st.applied_writes.load(Ordering::Relaxed).max(1), 1, 1, vec![me.clone()], me)
        }
    };
    let state = path.join("state");
    let tmp = state.join("snapshot").join("temp");
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)
            .map_err(|e| SnapshotError::BadPath(format!("The snapshot path cannot be used: {e}.")))?;
    }
    st.manager.snapshot_on_demand(Some(&tmp))?;
    let finish = || -> Result<(), String> {
        let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
        std::fs::rename(tmp.join("db"), tmp.join(braft::DB_SNAPSHOT)).map_err(|e| io("db snapshot", e))?;
        if let Some(events) = st.manager.analytics().events_store() {
            events.flush().map_err(|e| format!("analytics db: {e:#}"))?;
            events.checkpoint(&tmp.join(braft::ANALYTICS_DB_SNAPSHOT)).map_err(|e| format!("analytics db: {e:#}"))?;
        }
        braft::write_snapshot_meta(&tmp, index, term, &peers).map_err(|e| io("snapshot meta", e))?;
        braft::write_raft_meta(&state, vote_term, &me).map_err(|e| io("raft meta", e))?;
        let dst = braft::snapshot_dir(&state, index);
        if dst.exists() {
            std::fs::remove_dir_all(&dst).map_err(|e| io("snapshot dir", e))?;
        }
        std::fs::rename(&tmp, &dst).map_err(|e| io("snapshot dir", e))?;
        braft::remove_other_snapshots(&state, &dst).map_err(|e| io("older snapshots", e))
    };
    finish().map_err(|e| {
        eprintln!("snapshot to {} failed: {e}", path.display());
        let _ = std::fs::remove_dir_all(&tmp);
        SnapshotError::Failed(e)
    })
}
