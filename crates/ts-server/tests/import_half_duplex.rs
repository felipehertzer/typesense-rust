//! An import's results go back as its chunks go in (v31's streamed import). A client that writes the whole body
//! before it reads the answer (Python's `requests`, which the official Python client uses) must still get every
//! result: the server keeps reading the body while the results wait for the client, as v31's h2o does. It used to
//! stop reading once the unread results filled the socket buffers, and both sides waited for ever.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

/// One request over a fresh connection, the whole body written before anything is read.
fn request(addr: std::net::SocketAddr, method: &str, path: &str, body: &[u8]) -> String {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_write_timeout(Some(Duration::from_secs(60))).expect("write timeout");
    s.set_read_timeout(Some(Duration::from_secs(60))).expect("read timeout");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nX-TYPESENSE-API-KEY: k\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).expect("write the head");
    s.write_all(body).expect("write the whole body before reading (the server stopped reading it)");
    let mut out = Vec::new();
    s.read_to_end(&mut out).expect("read the answer");
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn a_client_that_reads_only_after_sending_the_whole_import_gets_every_result() {
    let dir =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("import-half-duplex-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("data dir");
    let store = Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
    let manager = Arc::new(ts_engine::CollectionManager::open(store, Some(&dir)).expect("manager"));
    let st = Arc::new(ts_server::state::AppState::for_tests(manager, "k", &dir));
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).expect("listen");
    let addr = listener.local_addr().expect("address");
    let app = Router::new().fallback(ts_server::dispatch).layer(DefaultBodyLimit::disable()).with_state(st);
    rt.spawn(async move { axum::serve(listener, app).await });

    let created = request(addr, "POST", "/collections", br#"{"name":"c","fields":[{"name":"n","type":"int32"}]}"#);
    assert!(created.starts_with("HTTP/1.1 201"), "{created}");

    // ~40 MB of documents and ~7 MB of results: both far more than the socket buffers hold, so the results fill the
    // way back while most of the body is still to be read.
    const DOCS: usize = 400_000;
    let pad = "x".repeat(90);
    let body: Vec<u8> =
        (0..DOCS).flat_map(|i| format!("{{\"n\":{},\"pad\":\"{pad}\"}}\n", i % 10).into_bytes()).collect();
    let answer = request(addr, "POST", "/collections/c/documents/import", &body);
    assert!(answer.starts_with("HTTP/1.1 200"), "{}", &answer[..answer.len().min(300)]);
    assert_eq!(answer.matches(r#"{"success":true}"#).count(), DOCS);

    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}
