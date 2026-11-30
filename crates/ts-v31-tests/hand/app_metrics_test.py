"""Hand edits of the app_metrics_test draft: every test ported by hand over `ts_server::stats`."""
EDITS = []

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

_port("StatefulRemoveDocs", r'''
    let metrics = Stats::default();
    metrics.count("GET /collections", 1);
    metrics.count("GET /collections", 1);
    metrics.count("GET /operations/vote", 1);
    metrics.duration("GET /collections", 2);
    metrics.duration("GET /collections", 4);
    metrics.duration("GET /operations/vote", 5);
    metrics.count(SEARCH, 1);
    metrics.count(SEARCH, 1);
    metrics.duration(SEARCH, 16);
    metrics.duration(SEARCH, 12);
    metrics.roll();
    let result = metrics.get_with("rps", "latency");
    assert_eq!(result["search_latency"].f(), 14.0);
    assert_eq!(result["search_rps"].f(), 0.2);
    assert_eq!(result["latency"]["GET /collections"].f(), 3.0);
    assert_eq!(result["latency"]["GET /operations/vote"].f(), 5.0);
    assert_eq!(result["rps"]["GET /collections"].f(), 0.2);
    assert_eq!(result["rps"]["GET /operations/vote"].f(), 0.1);
''')

_port("FormatsAccessLogWithApiKeyPrefix", r'''
    assert_eq!("123456\t1.2.3.4\tGET /collections\tabcd\n", format_access_log(123456, "1.2.3.4", "GET /collections", "abcd"));
    assert_eq!("123456\t1.2.3.4\tGET /health\t\n", format_access_log(123456, "1.2.3.4", "GET /health", ""));
    assert_eq!("123456\t1.2.3.4\tGET /collections\tab__\n", format_access_log(123456, "1.2.3.4", "GET /collections", "ab\t\n"));
''')

_port("EstimateQuantileDuration", r'''
    let metrics = Stats::default();
    // add 10,000 random durations
    let mut rng = Mt19937::new(1);
    let distrib = UniformIntDistribution::new(0, 1000);
    let mut durations: Vec<i64> = (0..10000).map(|_| distrib.sample(&mut rng)).collect();
    durations.sort();
    for d in &durations {
        metrics.count(SEARCH, 1);
        metrics.duration(SEARCH, *d as u64);
    }
    metrics.roll();
    let result = metrics.get_with("rps", "latency");
    assert_eq!(result["search_70Percentile_latency"], json!(701.0));
    assert_eq!(result["search_95Percentile_latency"], json!(950.0));
    assert_eq!(result["search_99Percentile_latency"], json!(990.0));
    // compute accurate percentile
    let compute_nth_percentile = |percentile: usize| -> i64 {
        let index = ((percentile * durations.len()) as f32 / 100.0).round() as usize - 1;
        durations[index]
    };
    assert_eq!(compute_nth_percentile(70), 701);
    assert_eq!(compute_nth_percentile(95), 950);
    assert_eq!(compute_nth_percentile(99), 990);
''')
