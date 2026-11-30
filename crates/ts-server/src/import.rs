//! v31 `post_import_documents` fed chunk by chunk (`async_req_cb`, http_server.cpp:722): an import's body is read
//! as it arrives and imported a chunk of complete lines at a time, each chunk's results sent back as soon as they
//! are known, so memory holds a chunk and not the body (v31 allows 10 GB bodies). A body that starts with gzip's
//! magic bytes is inflated as it streams; ill-formed UTF-8 is left out of each chunk (unless the body is
//! `application/octet-stream`), as v31 does to every write.
//!
//! Where a chunk goes: a node alone imports it; a cluster's leader writes it through the raft log, one entry per
//! chunk as v31 (each chunk aggregate is a log entry); a follower sends each chunk to the leader as an import of
//! its own (v31 proxies the whole request).
//!
//! Deviations: a chunk ends at the last newline once v31's chunk size is reached, so a line is never split (v31
//! cuts at the size and keeps the last piece for the next chunk only when it does not parse as a JSON object, so
//! `{"a":1}` followed by more bytes of the same line became two lines). An error after the first chunk (the leader
//! lost, a corrupt gzip stream) ends the response with a `{"message": ...}` line: its 200 is sent.

use crate::http::{self, Req};
use crate::routes::{self, H};
use crate::state::AppState;
use axum::body::Body;
use axum::http::Response;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio_stream::StreamExt;

/// Bytes of complete lines imported at a time: v31's chunk (`HttpServer::ACTIVE_STREAM_WINDOW_SIZE`, the body it
/// aggregates before handing a chunk on), so documents become visible while a long import still streams, as there.
pub const CHUNK: usize = 196_605;

/// At most this many bytes of complete lines go in one write when more than one chunk has already arrived. A bulk
/// import whose body comes faster than it is indexed then writes several chunks at once (one index version, one
/// store write, one new segment per field, instead of one each per chunk), while a body that comes slowly still has
/// each chunk imported as soon as it is complete, as v31.
const MAX_WRITE: usize = 8 * CHUNK;

/// Where the chunks of an import go.
pub enum Sink {
    /// A node alone: imported here.
    Local,
    /// A cluster's leader: each chunk one write through the raft log.
    Leader(Arc<ts_cluster::Cluster>),
    /// A follower: each chunk sent to the leader as an import.
    Forward(ts_cluster::Peer),
}

/// An import request, everything but its body.
pub struct Import {
    pub st: Arc<AppState>,
    pub method: String,
    pub path: String,
    pub path_and_query: String,
    pub params: BTreeMap<String, String>,
    pub api_key: String,
    pub embedded_params: Vec<Map<String, Value>>,
    pub client_ip: String,
    pub forward_headers: Vec<(String, String)>,
    /// `Content-Type: application/octet-stream`: the bytes are kept as sent.
    pub binary: bool,
}

/// The body cut into chunks of complete lines.
#[derive(Default)]
struct Chunker {
    binary: bool,
    /// The first bytes, until there are two (gzip's magic) or the body ends.
    head: Vec<u8>,
    gzip: Option<http::GzipStream>,
    decided: bool,
    buf: Vec<u8>,
}

impl Chunker {
    /// Takes `data` (the next bytes as received; `last` at the end of the body) and answers the chunks that are
    /// ready: the lines up to the last newline once there is `CHUNK` of them, everything at the end.
    fn feed(&mut self, data: &[u8], last: bool) -> Result<Vec<Vec<u8>>, String> {
        let mut data = std::borrow::Cow::Borrowed(data);
        if !self.decided {
            self.head.extend_from_slice(&data);
            // v31 checks `body.size() > 2` before the magic bytes.
            if self.head.len() <= 2 && !last {
                return Ok(Vec::new());
            }
            self.decided = true;
            if self.head.len() > 2 && self.head[0] == 0x1f && self.head[1] == 0x8b {
                self.gzip = Some(http::GzipStream::default());
            }
            data = std::borrow::Cow::Owned(std::mem::take(&mut self.head));
        }
        match &mut self.gzip {
            Some(g) => self.buf.extend(g.push(&data, last).map_err(|(_, m)| m)?),
            None => self.buf.extend_from_slice(&data),
        }
        let mut out = Vec::new();
        if last {
            let all = std::mem::take(&mut self.buf);
            out.push(self.clean(all));
        } else if self.buf.len() >= CHUNK
            && let Some(nl) = self.buf.iter().rposition(|&b| b == b'\n')
        {
            let rest = self.buf.split_off(nl + 1);
            let chunk = std::mem::replace(&mut self.buf, rest);
            out.push(self.clean(chunk));
        }
        Ok(out)
    }

    /// v31 leaves ill-formed UTF-8 out of a write (`http_req::to_json`). A chunk ends at a newline, so no
    /// character is split.
    fn clean(&self, chunk: Vec<u8>) -> Vec<u8> {
        if self.binary {
            return chunk;
        }
        match ts_json::nl::drop_invalid_utf8(&chunk) {
            std::borrow::Cow::Owned(s) => s.into_bytes(),
            std::borrow::Cow::Borrowed(_) => chunk,
        }
    }
}

impl Import {
    /// One chunk imported where `sink` says: its status, content type and result lines.
    async fn apply(&self, sink: &Sink, chunk: Vec<u8>) -> (u16, String, Vec<u8>) {
        match sink {
            Sink::Local => {
                let req = Req {
                    params: self.params.clone(),
                    body: chunk,
                    api_key: self.api_key.clone(),
                    embedded_params: self.embedded_params.clone(),
                    client_ip: self.client_ip.clone(),
                    metadata: String::new(),
                };
                let st = self.st.clone();
                match tokio::task::spawn_blocking(move || routes::handle(&st, H::ImportDocuments, req)).await {
                    Ok(res) => parts(res).await,
                    Err(_) => error(500, "Internal error."),
                }
            }
            Sink::Leader(cl) => {
                let start_ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_micros() as u64);
                let w = ts_cluster::WriteRequest {
                    method: self.method.clone(),
                    path: self.path.clone(),
                    params: self.params.clone(),
                    body: chunk.into(),
                    api_key: self.api_key.clone(),
                    embedded_params: self.embedded_params.clone(),
                    client_ip: self.client_ip.clone(),
                    metadata: String::new(),
                    start_ts,
                };
                match cl.write(w).await {
                    Ok(res) => (res.status, res.content_type, res.body),
                    Err(ts_cluster::WriteError::NotLeader(_) | ts_cluster::WriteError::NoLeader) => {
                        error(500, "Could not find a leader.")
                    }
                    Err(ts_cluster::WriteError::ShuttingDown) => error(503, "Shutting down."),
                    Err(ts_cluster::WriteError::Failed(e)) => error(500, &e),
                }
            }
            Sink::Forward(leader) => {
                parts(
                    crate::cluster::forward(
                        leader,
                        &self.method,
                        &self.path_and_query,
                        self.forward_headers.clone(),
                        chunk,
                    )
                    .await,
                )
                .await
            }
        }
    }
}

async fn parts(res: Response<Body>) -> (u16, String, Vec<u8>) {
    let status = res.status().as_u16();
    let content_type = res
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(http::TEXT)
        .to_string();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX).await.map_or_default(|b| b.to_vec());
    (status, content_type, body)
}

fn error(status: u16, message: &str) -> (u16, String, Vec<u8>) {
    (status, http::JSON.to_string(), ts_json::to_string(&serde_json::json!({ "message": message })).into_bytes())
}

/// The import of `body`, streamed (see the module). The first chunk is imported before the response starts, so an
/// error there (a parameter, the collection, the leader) gets its status.
pub async fn streamed(imp: Import, sink: Sink, body: Body) -> Response<Body> {
    let mut frames = body.into_data_stream();
    let mut chunker = Chunker { binary: imp.binary, ..Chunker::default() };
    let mut ready: std::collections::VecDeque<Vec<u8>> = std::collections::VecDeque::new();
    let mut ended = false;
    // Reads until a chunk is ready or the body ends.
    async fn fill(
        frames: &mut axum::body::BodyDataStream,
        chunker: &mut Chunker,
        ready: &mut std::collections::VecDeque<Vec<u8>>,
        ended: &mut bool,
    ) -> Result<(), String> {
        while ready.is_empty() && !*ended {
            match frames.next().await {
                Some(Ok(bytes)) => ready.extend(chunker.feed(&bytes, false)?),
                Some(Err(e)) => return Err(format!("Could not read the request body: {e}")),
                None => {
                    *ended = true;
                    ready.extend(chunker.feed(&[], true)?);
                }
            }
        }
        Ok(())
    }
    // Adds what has already arrived (without waiting for more), up to `MAX_WRITE` ready.
    async fn take_arrived(
        frames: &mut axum::body::BodyDataStream,
        chunker: &mut Chunker,
        ready: &mut std::collections::VecDeque<Vec<u8>>,
        ended: &mut bool,
    ) -> Result<(), String> {
        use tokio_stream::Stream;
        while !*ended && ready.iter().map(Vec::len).sum::<usize>() < MAX_WRITE {
            let polled =
                std::future::poll_fn(|cx| std::task::Poll::Ready(std::pin::Pin::new(&mut *frames).poll_next(cx))).await;
            match polled {
                std::task::Poll::Ready(Some(Ok(bytes))) => ready.extend(chunker.feed(&bytes, false)?),
                std::task::Poll::Ready(Some(Err(e))) => return Err(format!("Could not read the request body: {e}")),
                std::task::Poll::Ready(None) => {
                    *ended = true;
                    ready.extend(chunker.feed(&[], true)?);
                }
                std::task::Poll::Pending => break,
            }
        }
        Ok(())
    }
    // The ready chunks, joined up to `MAX_WRITE` (each ends at a newline but the body's last).
    fn next_write(ready: &mut std::collections::VecDeque<Vec<u8>>) -> Option<Vec<u8>> {
        let mut out = ready.pop_front()?;
        while let Some(next) = ready.front()
            && out.len() + next.len() <= MAX_WRITE
        {
            out.extend_from_slice(next);
            ready.pop_front();
        }
        Some(out)
    }
    if let Err(m) = fill(&mut frames, &mut chunker, &mut ready, &mut ended).await {
        return http::message(400, &m);
    }
    let first = ready.pop_front().unwrap_or_default();
    let (status, content_type, out) = imp.apply(&sink, first).await;
    if status != 200 || (ended && ready.is_empty()) {
        return http::respond(status, &content_type, out);
    }
    // Unbounded: the results wait here for a client that reads only once it has sent the whole body (Python's
    // `requests`), and the body keeps being read meanwhile, as v31's h2o buffers its output. With a bound, the
    // unread results filled the socket buffers, the body stopped being read and both sides waited for ever. They
    // are small (a status line per document), and a client that hung up ends the import at its next chunk.
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<bytes::Bytes, std::io::Error>>();
    tokio::spawn(async move {
        let mut sent_any = !out.is_empty();
        if sent_any && tx.send(Ok(out.into())).is_err() {
            return;
        }
        // A read error met while taking what had arrived: answered once the chunks before it are imported.
        let mut broken: Option<String> = None;
        loop {
            if ready.is_empty() {
                let read = match broken.take() {
                    Some(m) => Err(m),
                    None => fill(&mut frames, &mut chunker, &mut ready, &mut ended).await,
                };
                if let Err(m) = read {
                    let _ = tx.send(Ok(line(sent_any, error(400, &m).2)));
                    return;
                }
            }
            if broken.is_none()
                && let Err(m) = take_arrived(&mut frames, &mut chunker, &mut ready, &mut ended).await
            {
                broken = Some(m);
            }
            let Some(chunk) = next_write(&mut ready) else { return };
            if chunk.is_empty() {
                continue;
            }
            let (status, _, out) = imp.apply(&sink, chunk).await;
            if !out.is_empty() {
                if tx.send(Ok(line(sent_any, out))).is_err() {
                    return;
                }
                sent_any = true;
            }
            if status != 200 {
                return;
            }
        }
    });
    http::respond(200, &content_type, Body::from_stream(tokio_stream::wrappers::UnboundedReceiverStream::new(rx)))
}

/// A chunk's result lines, after a newline when lines went before.
fn line(after: bool, out: Vec<u8>) -> bytes::Bytes {
    if !after {
        return out.into();
    }
    let mut v = Vec::with_capacity(out.len() + 1);
    v.push(b'\n');
    v.extend(out);
    v.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(input: &[&[u8]], binary: bool) -> Result<Vec<Vec<u8>>, String> {
        let mut c = Chunker { binary, ..Chunker::default() };
        let mut out = Vec::new();
        for part in input {
            out.extend(c.feed(part, false)?);
        }
        out.extend(c.feed(&[], true)?);
        Ok(out)
    }

    #[test]
    fn chunks_end_at_newlines_and_hold_every_byte() {
        let line = format!("{{\"id\":\"x\",\"t\":\"{}\"}}\n", "a".repeat(1000));
        let body = line.repeat(3000);
        // Arriving in odd pieces, the chunks are whole lines and together the body.
        let pieces: Vec<&[u8]> = body.as_bytes().chunks(7777).collect();
        let got = chunks(&pieces, false).unwrap();
        assert!(got.len() >= 3, "{} chunks", got.len());
        for c in &got[..got.len() - 1] {
            assert!(c.len() >= CHUNK && c.ends_with(b"\n"));
        }
        assert_eq!(got.concat(), body.as_bytes());
        // gzip, in pieces too.
        use std::io::Write;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(body.as_bytes()).unwrap();
        let gz = enc.finish().unwrap();
        let pieces: Vec<&[u8]> = gz.chunks(1).take(1).chain(gz[1..].chunks(4096)).collect();
        assert_eq!(chunks(&pieces, false).unwrap().concat(), body.as_bytes());
        assert_eq!(chunks(&[&gz[..gz.len() - 9]], false).unwrap_err(), "Incomplete gzip stream.");
        // Ill-formed UTF-8 left out, unless binary; an empty body is one empty chunk.
        assert_eq!(chunks(&[b"{\"a\":\"\xff\"}\n"], false).unwrap(), vec![b"{\"a\":\"\"}\n".to_vec()]);
        assert_eq!(chunks(&[b"{\"a\":\"\xff\"}\n"], true).unwrap(), vec![b"{\"a\":\"\xff\"}\n".to_vec()]);
        assert_eq!(chunks(&[], false).unwrap(), vec![Vec::<u8>::new()]);
    }
}
