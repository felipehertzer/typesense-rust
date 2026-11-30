//! What the raft log carries: a write request as the leader received it (v31 `http_req::to_json`,
//! include/http_data.h:460), and what applying it answered.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;

/// Bytes as base64 in JSON (v31 sends a binary body base64 too).
mod b64 {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(s.as_bytes()).map_err(serde::de::Error::custom)
    }
}

/// `b64` for a shared body.
mod b64_arc {
    use serde::{Deserializer, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(v: &Arc<[u8]>, s: S) -> Result<S::Ok, S::Error> {
        super::b64::serialize(v, s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<[u8]>, D::Error> {
        super::b64::deserialize(d).map(Arc::from)
    }
}

/// One write request (v31 `http_req`): the route it took, its parameters (path parameters included), its body
/// (decompressed), the key and embedded parameters it was authenticated with, and what the leader decided
/// before replicating it (`metadata`: a generated key or model id, so every node stores the same one).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteRequest {
    pub method: String,
    pub path: String,
    pub params: BTreeMap<String, String>,
    /// Shared, so the leader can submit a write again cheaply (see `Cluster::write`).
    #[serde(with = "b64_arc")]
    pub body: std::sync::Arc<[u8]>,
    pub api_key: String,
    pub embedded_params: Vec<Map<String, Value>>,
    pub client_ip: String,
    /// v31 `http_req::metadata` (http_server.cpp:619).
    pub metadata: String,
    /// v31 `http_req::start_ts`: when the leader received it, in microseconds since the epoch.
    pub start_ts: u64,
}

impl fmt::Display for WriteRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} ({} bytes)", self.method, self.path, self.body.len())
    }
}

/// What applying a write answered: on the leader it goes back to the client.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteResponse {
    pub status: u16,
    pub content_type: String,
    #[serde(with = "b64")]
    pub body: Vec<u8>,
}

openraft::declare_raft_types!(
    /// The cluster's raft types: a node is `ip:peering_port:api_port` (v31's braft `PeerId` with the API port as
    /// its index), its id a stable hash of that.
    pub TypeConfig:
        D = WriteRequest,
        R = WriteResponse,
        NodeId = u64,
        Node = openraft::BasicNode,
);

pub type NodeId = u64;
pub type Node = openraft::BasicNode;
pub type Raft = openraft::Raft<TypeConfig, crate::state_machine::StateMachine>;
pub type LogId = openraft::type_config::alias::LogIdOf<TypeConfig>;
pub type Entry = openraft::type_config::alias::EntryOf<TypeConfig>;
pub type Vote = openraft::type_config::alias::VoteOf<TypeConfig>;
pub type StoredMembership = openraft::type_config::alias::StoredMembershipOf<TypeConfig>;
pub type SnapshotMeta = openraft::type_config::alias::SnapshotMetaOf<TypeConfig>;
pub type Membership = openraft::type_config::alias::MembershipOf<TypeConfig>;

/// The nodes serve their API over TLS (set once, from `ClusterOptions::api_https`).
pub static API_HTTPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A node's address, as the nodes configuration names it: `ip:peering_port:api_port` (an IPv6 address in `[]`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Peer {
    pub ip: String,
    pub peering_port: u16,
    pub api_port: u16,
}

impl Peer {
    /// braft `PeerId::parse` with the index required: `ip:port:index`, from the right (an IPv6 address has
    /// colons). None for anything else.
    pub fn parse(s: &str) -> Option<Peer> {
        let s = s.trim();
        let (rest, api) = s.rsplit_once(':')?;
        let (ip, peering) = rest.rsplit_once(':')?;
        let ip_ok = if let Some(inner) = ip.strip_prefix('[') {
            inner.strip_suffix(']').is_some_and(|a| !a.is_empty() && !a.contains(['[', ']']))
        } else {
            !ip.is_empty() && !ip.contains([':', '[', ']'])
        };
        if !ip_ok {
            return None;
        }
        Some(Peer { ip: ip.to_string(), peering_port: peering.parse().ok()?, api_port: api.parse().ok()? })
    }

    pub fn node(&self) -> Node {
        openraft::BasicNode { addr: self.to_string() }
    }

    /// The node id: FNV-1a of `ip:peering_port:api_port`, so every node computes the same id for a peer.
    pub fn id(&self) -> NodeId {
        node_id(&self.to_string())
    }

    pub fn peering_addr(&self) -> String {
        format!("{}:{}", self.ip, self.peering_port)
    }

    /// The peer's API (`https` when the nodes serve it over TLS, v31 `api_uses_ssl`).
    pub fn api_url(&self, path: &str) -> String {
        let scheme = if API_HTTPS.load(std::sync::atomic::Ordering::Relaxed) { "https" } else { "http" };
        format!("{scheme}://{}:{}{path}", self.ip, self.api_port)
    }
}

impl fmt::Display for Peer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.ip, self.peering_port, self.api_port)
    }
}

/// FNV-1a 64 of a peer's `ip:peering_port:api_port`.
pub fn node_id(addr: &str) -> NodeId {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in addr.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peers_parse_from_the_right() {
        let p = Peer::parse("127.0.0.1:8107:8108").unwrap();
        assert_eq!((p.ip.as_str(), p.peering_port, p.api_port), ("127.0.0.1", 8107, 8108));
        let p = Peer::parse("[::1]:8107:8108\n").unwrap();
        assert_eq!(p.ip, "[::1]");
        assert_eq!(p.api_url("/status"), "http://[::1]:8108/status");
        assert!(Peer::parse("bad:peer:entry:here").is_none());
        assert!(Peer::parse("127.0.0.1:8107").is_none());
        assert!(Peer::parse("[2001:db8::1:8107:8108").is_none());
        assert_eq!(Peer::parse("a:1:2").unwrap().id(), node_id("a:1:2"));
    }

    #[test]
    fn requests_round_trip_with_binary_bodies() {
        let r = WriteRequest { method: "POST".into(), body: vec![0u8, 159, 255].into(), ..Default::default() };
        let back: WriteRequest = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
    }
}
