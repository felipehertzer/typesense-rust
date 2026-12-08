//! A body nested deeper than the JSON parser builds is refused with an answer, before and after the key check, and the
//! server keeps running. 0.1.8 read a multi_search body before checking the key (for the keys of its searches), built
//! a 200,000-deep value from ~400 KB of `[`, and aborted with a stack overflow when it dropped it.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

fn request(addr: std::net::SocketAddr, method: &str, path: &str, key: bool, body: &[u8]) -> String {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(30))).expect("read timeout");
    let key = if key { "X-TYPESENSE-API-KEY: k\r\n" } else { "" };
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{key}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).expect("head");
    let _ = s.write_all(body);
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn a_body_nested_too_deep_is_refused_and_the_server_keeps_running() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("json-depth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("data dir");
    let store = Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
    let manager = Arc::new(ts_engine::CollectionManager::open(store, Some(&dir)).expect("manager"));
    let st = Arc::new(ts_server::state::AppState::for_tests(manager, "k", &dir));
    // The production runtime: tokio worker threads with their default 2 MiB stack.
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).expect("listen");
    let addr = listener.local_addr().expect("address");
    let app = Router::new().fallback(ts_server::dispatch).layer(DefaultBodyLimit::disable()).with_state(st);
    rt.spawn(async move { axum::serve(listener, app).await });

    let deep = format!("{{\"searches\":{}{}}}", "[".repeat(200_000), "]".repeat(200_000));
    for (path, key, status) in
        [("/multi_search", false, "401"), ("/collections", false, "401"), ("/multi_search", true, "400")]
    {
        let answer = request(addr, "POST", path, key, deep.as_bytes());
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status}")),
            "{path} key={key}: {}",
            &answer[..answer.len().min(300)]
        );
    }
    let health = request(addr, "GET", "/health", false, b"");
    assert!(health.starts_with("HTTP/1.1 200"), "{health}");

    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}
