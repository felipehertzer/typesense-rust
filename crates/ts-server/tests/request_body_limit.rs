//! A request body over `max-request-body-size` is a 413, before the key is checked and before the body is held in
//! memory: by its Content-Length, or as soon as a chunked body passes the limit. An import streams and is not
//! limited. A body that breaks off is a 400, never handled as if it were empty.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const LIMIT: usize = 4096;

fn connect(addr: std::net::SocketAddr) -> TcpStream {
    let s = TcpStream::connect(addr).expect("connect");
    s.set_write_timeout(Some(Duration::from_secs(30))).expect("write timeout");
    s.set_read_timeout(Some(Duration::from_secs(30))).expect("read timeout");
    s
}

fn read_answer(mut s: TcpStream) -> String {
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

/// One request with a Content-Length, the whole body written, with or without the key.
fn request(addr: std::net::SocketAddr, method: &str, path: &str, key: bool, body: &[u8]) -> String {
    let mut s = connect(addr);
    let key = if key { "X-TYPESENSE-API-KEY: k\r\n" } else { "" };
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{key}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).expect("head");
    // The server may answer and close before taking a body it refuses.
    let _ = s.write_all(body);
    read_answer(s)
}

/// One chunked request (no Content-Length): `chunks` chunks of `chunk` bytes.
fn chunked(addr: std::net::SocketAddr, path: &str, chunk: usize, chunks: usize) -> String {
    let mut s = connect(addr);
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nX-TYPESENSE-API-KEY: k\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
    );
    s.write_all(head.as_bytes()).expect("head");
    let piece = format!("{chunk:x}\r\n{}\r\n", " ".repeat(chunk));
    for _ in 0..chunks {
        if s.write_all(piece.as_bytes()).is_err() {
            break;
        }
    }
    let _ = s.write_all(b"0\r\n\r\n");
    read_answer(s)
}

#[test]
fn a_body_over_the_limit_is_refused_and_an_import_is_not_limited() {
    let dir =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("request-body-limit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("data dir");
    let store = Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default()).expect("store"));
    let manager = Arc::new(ts_engine::CollectionManager::open(store, Some(&dir)).expect("manager"));
    let mut st = ts_server::state::AppState::for_tests(manager, "k", &dir);
    assert_eq!(st.max_body, 104_857_600, "the default is 100 MiB");
    // The slow-search log is on by default (30 s, as v31); it reads a multi_search body before routing.
    assert!(st.slow_searches_ms.load(std::sync::atomic::Ordering::Relaxed) >= 0);
    st.max_body = LIMIT;
    let st = Arc::new(st);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).expect("listen");
    let addr = listener.local_addr().expect("address");
    let app = Router::new().fallback(ts_server::dispatch).layer(DefaultBodyLimit::disable()).with_state(st);
    rt.spawn(async move { axum::serve(listener, app).await });

    let created =
        request(addr, "POST", "/collections", true, br#"{"name":"c","fields":[{"name":"n","type":"int32"}]}"#);
    assert!(created.starts_with("HTTP/1.1 201"), "{created}");

    // Only the head, declaring a body far over the limit: the 413 comes back without a byte of body sent, so
    // nothing waits for the body or holds it. The slow-search log used to read a multi_search body whole first.
    for path in ["/multi_search", "/collections/c/documents"] {
        let mut s = connect(addr);
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 200000000\r\nConnection: close\r\n\r\n"
        );
        s.write_all(head.as_bytes()).expect("head");
        let answer = read_answer(s);
        assert!(answer.starts_with("HTTP/1.1 413"), "{path}: {answer}");
    }

    // Under the limit: handled as usual.
    let doc = format!(r#"{{"n":1,"pad":"{}"}}"#, "x".repeat(1000));
    let stored = request(addr, "POST", "/collections/c/documents", true, doc.as_bytes());
    assert!(stored.starts_with("HTTP/1.1 201"), "{stored}");

    // Over it, by Content-Length: refused with or without a key, naming the limit.
    let big = vec![b' '; LIMIT + 1];
    for key in [true, false] {
        let refused = request(addr, "POST", "/multi_search", key, &big);
        assert!(refused.starts_with("HTTP/1.1 413"), "{refused}");
        assert!(refused.contains("larger than the limit of 4096 bytes"), "{refused}");
    }

    // Over it, chunked: refused once the chunks pass the limit, however long the body would go on.
    let refused = chunked(addr, "/multi_search", 1024, 10_000);
    assert!(refused.starts_with("HTTP/1.1 413"), "{refused}");

    // An import streams: far over the limit and still imported.
    let lines: Vec<u8> = (0..2000).flat_map(|i| format!("{{\"n\":{i}}}\n").into_bytes()).collect();
    assert!(lines.len() > LIMIT * 4);
    let imported = request(addr, "POST", "/collections/c/documents/import", true, &lines);
    assert!(imported.starts_with("HTTP/1.1 200"), "{}", &imported[..imported.len().min(300)]);
    assert_eq!(imported.matches(r#"{"success":true}"#).count(), 2000);

    // A body that breaks off is a 400, not an empty body.
    let mut s = connect(addr);
    s.write_all(b"POST /multi_search HTTP/1.1\r\nHost: localhost\r\nX-TYPESENSE-API-KEY: k\r\nContent-Length: 100\r\n\r\n{\"sear")
        .expect("partial body");
    s.shutdown(Shutdown::Write).expect("close the write side");
    let broken = read_answer(s);
    assert!(broken.is_empty() || broken.starts_with("HTTP/1.1 400"), "{broken}");

    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}
