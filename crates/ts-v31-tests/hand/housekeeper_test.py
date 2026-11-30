"""Hand edits of the housekeeper_test draft: every test ported by hand over `ts_server::inflight`."""
EDITS = []

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

_port("QueryLogIsSnapshotWhenRequestIsAdded", r'''
    let housekeeper = InFlight::default();
    let (mut params, body) = make_req("original_query");
    let guard = housekeeper.add(1001, &params, &body);
    // search thread mutates the params of the in-flight request
    params.insert("q".into(), "mutated_query".into());
    let log = housekeeper.running_queries_log().join("\n");
    drop(guard);
    assert!(log.contains("q=original_query&"), "{log}");
    assert!(!log.contains("mutated_query"));
''')

_port("LogInFlightQueriesWhileParamsAreMutated", r'''
    let housekeeper = InFlight::default();
    // old enough to be logged as a long running query
    let now_us = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as u64;
    let (params, body) = make_req("q0");
    let guard = housekeeper.add(now_us - 600 * 1_000_000, &params, &body);
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        // mimics multi_search, which resets and rebuilds the params for every search in the request
        s.spawn(|| {
            let mut req_params;
            let mut i = 0usize;
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                req_params = params.clone();
                for j in 0..32 {
                    req_params.insert(format!("param_{j}"), i.to_string());
                }
                i += 1;
            }
        });
        for _ in 0..2000 {
            let _ = housekeeper.running_queries_log();
            let _ = housekeeper.bad_queries_log(now_us);
        }
        done.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    assert_eq!(1, housekeeper.len());
    drop(guard);
    assert_eq!(0, housekeeper.len());
''')

_port("QueryLogTruncatesLargeBody", r'''
    let (params, _) = make_req("foo");
    let body = "a".repeat(MAX_QUERY_LOG_BODY_SIZE + 100);
    let log = query_log(1002, &params, &body);
    assert!(log.contains("qs=?collection=products&q=foo&"));
    assert!(log.contains(&format!("{}...[truncated]", "a".repeat(MAX_QUERY_LOG_BODY_SIZE))));
    assert!(!log.contains(&"a".repeat(MAX_QUERY_LOG_BODY_SIZE + 1)));
''')
