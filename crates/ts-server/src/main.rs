//! typesense-server: a drop-in replacement for Typesense v31, written in Rust.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::serve::ListenerExt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use ts_engine::CollectionManager;
use ts_server::{cache, config, dispatch, http, metrics, proxy, routes, state, stats};
use ts_store::{Store, StoreOptions};

// Linux: jemalloc for the whole process, as v31 (the crate also replaces malloc for RocksDB and ONNX Runtime).
// macOS builds keep the system allocator.
#[cfg(target_os = "linux")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// jemalloc's options, read at its start after the built-in `background_thread:true` (`MALLOC_CONF` in the
/// environment still overrides them). One arena for every thread: with jemalloc's default of four per core, memory
/// one thread freed stayed in its arena, unused by the others, until it decayed. With 16 clients searching the
/// server held 279-345 MB instead of 375-436 MB, for the same queries per second within 2%, and a partial update of
/// 10k documents peaked 11.5 MB above its start on average instead of 25 MB.
#[cfg(target_os = "linux")]
#[unsafe(export_name = "malloc_conf")]
pub static MALLOC_CONF: &[u8; 10] = b"narenas:1\0";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("typesense-rust {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // Bulk index steps hand the allocator's freed pages back as they go (a first start's text seal, `ts_index`).
    ts_index::set_memory_purge(metrics::purge_unused_memory);
    let cfg = match config::Config::load(&args, |k| std::env::var(k).ok()) {
        Ok(c) => c,
        Err(e) => {
            // v31 main (src/main/typesense_server.cpp:202).
            eprintln!("Typesense {}", env!("CARGO_PKG_VERSION"));
            eprintln!("Invalid configuration: {e}");
            eprintln!(
                "You can also pass these arguments as environment variables such as TYPESENSE_DATA_DIR, TYPESENSE_API_KEY, etc."
            );
            std::process::exit(1);
        }
    };
    if let Err(e) = run(cfg) {
        eprintln!("Typesense failed to start. {e:#}");
        std::process::exit(1);
    }
}

/// v31 `run_server` (src/typesense_server_utils.cpp:480) on one node.
fn run(cfg: config::Config) -> anyhow::Result<()> {
    use anyhow::{anyhow, bail};
    let log_dir = cfg.str("log-dir");
    if !log_dir.is_empty() {
        if !std::path::Path::new(log_dir).is_dir() {
            bail!("Log directory {log_dir} does not exist.");
        }
        println!("Log directory is configured as: {log_dir}");
        log_to(&std::path::Path::new(log_dir).join("typesense.log"))?;
    }
    for w in &cfg.warnings {
        eprintln!("typesense-rust: {w}");
    }
    for n in cfg.no_effect() {
        eprintln!("typesense-rust: {n}");
    }
    if !cfg.str("master").is_empty() {
        bail!(
            "The --master option has been deprecated. Please use clustering for high availability. Look for the --nodes configuration in the documentation."
        );
    }
    if !cfg.str("search-only-api-key").is_empty() {
        eprintln!("!!!! WARNING !!!!");
        eprintln!(
            "The --search-only-api-key has been deprecated. The API key generation end-point should be used for generating keys with specific ACL."
        );
    }
    raise_open_files_limit();
    // v31 `HttpServer::create_listener`: HTTPS when both the certificate and its key are given.
    let tls = if !cfg.str("ssl-certificate").is_empty() && !cfg.str("ssl-certificate-key").is_empty() {
        let certs = ts_server::tls::Certificates::open(cfg.str("ssl-certificate"), cfg.str("ssl-certificate-key"))
            .map_err(|e| anyhow!(e))?;
        certs.refresh_every(std::time::Duration::from_secs(
            u64::try_from(cfg.int("ssl-refresh-interval-seconds")).unwrap_or(0),
        ));
        Some(certs)
    } else {
        None
    };
    // v31 `start_raft_server`: with `--nodes` the node joins a raft cluster (alone, writes apply directly).
    let clustered = !cfg.str("nodes").is_empty();
    if clustered {
        ts_cluster::nodes::fetch_nodes_config(cfg.str("nodes")).map_err(|e| anyhow!(e))?;
    } else {
        println!(
            "Since no --nodes argument is provided, starting a single node Typesense server (writes apply directly)."
        );
    }
    let data_dir = PathBuf::from(cfg.str("data-dir"));
    if !data_dir.is_dir() {
        bail!("Data directory {} does not exist.", data_dir.display());
    }
    let state_dir = data_dir.join("state");
    if clustered {
        std::fs::create_dir_all(&state_dir)?;
        // A snapshot received from the leader before the restart takes the data dir's place.
        let elsewhere: Vec<(&str, PathBuf)> = match cfg.str("analytics-dir") {
            "" => Vec::new(),
            dir => vec![(ts_server::cluster::ANALYTICS_PART, PathBuf::from(dir).join("db"))],
        };
        ts_cluster::snapshot::finish_install(&data_dir, &state_dir, &ts_server::cluster::DATA_PARTS, &elsewhere)
            .map_err(|e| anyhow!("Installing the snapshot from the leader failed: {e}"))?;
        // braft starts a node on its newest local snapshot: a node whose data dir has no store, but a snapshot in
        // `state/snapshot` (seeded with another node's `state/snapshot` and `state/meta`, v31's way of adding a
        // node, or its own after losing `db`), starts from it and catches up from the leader's log after it.
        if !data_dir.join("db").join("CURRENT").exists()
            && let Some((_, files)) =
                ts_cluster::snapshot::latest(&state_dir).map_err(|e| anyhow!("Reading the local snapshot: {e}"))?
        {
            ts_cluster::snapshot::mark_install(&state_dir, &files.dir)?;
            ts_cluster::snapshot::finish_install(&data_dir, &state_dir, &ts_server::cluster::DATA_PARTS, &elsewhere)
                .map_err(|e| anyhow!("Starting on the local snapshot failed: {e}"))?;
        }
    }
    // v31 `on_snapshot_load`: a data dir holding a raft snapshot as braft writes it but no store (an on-demand
    // snapshot's `snapshot_path`, from v31, v29 or this server) starts on that snapshot's stores.
    let analytics_db = match cfg.str("analytics-dir") {
        "" => None,
        dir => Some(PathBuf::from(dir).join("db")),
    };
    ts_cluster::braft::install_into_empty(&data_dir, analytics_db.as_deref())
        .map_err(|e| anyhow!("Loading the raft snapshot in {} failed: {e}", data_dir.display()))?;
    let port = u16::try_from(cfg.api_port()).map_err(|_| anyhow!("Invalid API port {}.", cfg.api_port()))?;
    let usize_of = |name: &str| usize::try_from(cfg.int(name)).map_err(|_| anyhow!("Invalid value for `{name}`."));

    ts_embed::set_query_cache_entries(usize_of("embedding-cache-num-entries")?);
    let db_dir = data_dir.join("db");
    std::fs::create_dir_all(&db_dir)?;
    let store_opts = StoreOptions {
        write_buffer_size: usize_of("db-write-buffer-size")?,
        max_write_buffer_number: i32::try_from(cfg.int("db-max-write-buffer-number"))?,
        max_log_file_size: usize_of("db-max-log-file-size")?,
        keep_log_file_num: usize_of("db-keep-log-file-num")?,
        ..StoreOptions::default()
    };
    let store = Arc::new(Store::open(&db_dir, &store_opts)?);
    let auth = ts_auth::AuthManager::open(store.clone(), cfg.str("api-key"))
        .map_err(|e| anyhow!(e))?
        .with_health_rusage_api_key(cfg.str("health-rusage-api-key"));
    // v31 keeps the rate limit rules and bans in a store of their own, `<data-dir>/meta` (WAL on, kept a day).
    let meta_store = Arc::new(Store::open(
        &data_dir.join("meta"),
        &StoreOptions { wal_ttl_secs: 24 * 60 * 60, wal_size_mb: 1024, disable_wal: false, ..StoreOptions::default() },
    )?);
    let moved =
        ts_engine::ratelimit::RateLimitManager::move_from(&store, &meta_store).map_err(|e| anyhow!(e.message))?;
    if moved > 0 {
        eprintln!("Moved {moved} rate limit keys to the meta store.");
    }
    let ratelimits = ts_engine::ratelimit::RateLimitManager::open(meta_store).map_err(|e| anyhow!(e.message))?;
    let manager = Arc::new(CollectionManager::new(store, Some(&data_dir))?);
    manager.set_limits(ts_engine::limits::Limits {
        max_per_page: usize_of("max-per-page")?,
        max_group_limit: usize_of("max-group-limit")?,
        filter_by_max_ops: usize_of("filter-by-max-ops")?,
        max_query_len: usize::try_from(cfg.u64("max-query-len")).unwrap_or(usize::MAX),
        search_analytics: cfg.bool("enable-search-analytics"),
    });
    // v31 (typesense_server_utils.cpp:581): the analytics events store, `<analytics-dir>/db` with a TTL of
    // `analytics-db-ttl` seconds (files of an older layout moved into `db`).
    let events_store = match cfg.str("analytics-dir") {
        "" => None,
        dir => {
            let dir = std::path::Path::new(dir);
            let db = dir.join("db");
            if !db.exists() {
                std::fs::create_dir_all(&db)?;
                for entry in std::fs::read_dir(dir)?.flatten() {
                    if entry.file_type().is_ok_and(|t| t.is_file()) {
                        std::fs::rename(entry.path(), db.join(entry.file_name()))?;
                    }
                }
            }
            let ttl = u64::try_from(cfg.int("analytics-db-ttl")).unwrap_or(0);
            Some(Arc::new(Store::open_with_ttl(&db, &StoreOptions::default(), ttl)?))
        }
    };
    manager.analytics().init(events_store, u32::try_from(cfg.int("analytics-minute-rate-limit")).unwrap_or(5));
    let addr = format!("{}:{port}", cfg.api_address());
    let threads = usize_of("thread-pool-size")?;
    // v31 `HttpProxy`: `/proxy` and the remote model calls (conversations) share it, cache included.
    let proxy = Arc::new(proxy::Proxy::new(
        cfg.str("proxy-disallowed-dest-cidrs"),
        usize_of("proxy-rate-limit")?,
        cfg.bool("proxy-allow-only-peer-src-ips"),
    ));
    manager.set_proxy(proxy.clone());
    let st = Arc::new(state::AppState {
        manager,
        auth,
        ratelimits,
        proxy,
        version: env!("CARGO_PKG_VERSION").to_string(),
        cors: cfg.bool("enable-cors").then(|| http::Cors::new(cfg.str("cors-domains"))),
        cache: cache::ResponseCache::new(usize_of("cache-num-entries")?),
        slow_requests_ms: cfg.int("log-slow-requests-time-ms").into(),
        slow_searches_ms: cfg.int("log-slow-searches-time-ms").into(),
        skip_writes: cfg.bool("skip-writes").into(),
        search_logging: cfg.bool("enable-search-logging").into(),
        ready: false.into(),
        shutdown_triggered: false.into(),
        resources: metrics::ResourceCheck::new(),
        stats: stats::Stats::default(),
        queued_writes: 0.into(),
        applied_writes: 0.into(),
        // v31 `AppMetrics::init` (include/app_metrics.h:36): with a log dir, `typesense-access.log` there.
        inflight: Default::default(),
        access_log: if cfg.bool("enable-access-logging") && !cfg.str("log-dir").is_empty() {
            Some(stats::AccessLog::open(&std::path::Path::new(cfg.str("log-dir")).join("typesense-access.log"))?)
        } else {
            None
        },
        clustered,
        cluster: std::sync::OnceLock::new(),
        max_body: usize_of("max-request-body-size")?,
        config: cfg,
        data_dir,
        state_dir: db_dir,
        routes: routes::table(),
    });
    // The collections load while the server already answers (503 until they are in), as v31.
    {
        let st = st.clone();
        std::thread::Builder::new().name("load-collections".into()).spawn(move || {
            if let Err(e) = st.manager.load_collections() {
                eprintln!("Typesense failed to start. Could not load the collections: {e:#}");
                std::process::exit(1);
            }
            st.ready.store(true, Ordering::Release);
            // Index snapshots: checked every minute (as v31 checks its snapshot timer), for the collections changed
            // `snapshot-interval-seconds` after their last one or changed a lot since.
            let interval = std::time::Duration::from_secs(
                u64::try_from(st.config.int("snapshot-interval-seconds")).unwrap_or(3600),
            );
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                st.manager.snapshot_if_needed(interval);
            }
        })?;
    }
    // v31 `ConversationManager::run`: every minute, the conversations past their model's `ttl` go.
    {
        let st = st.clone();
        std::thread::Builder::new().name("conversations".into()).spawn(move || {
            while !st.ready.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            st.manager.conversations().run(&st.manager);
        })?;
    }
    // v31 `AnalyticsManager::run`: every 30 s (or at once on `POST /analytics/flush`), once the flush interval
    // passed, the analytics go to the events store and the destination collections.
    {
        let st = st.clone();
        std::thread::Builder::new().name("analytics".into()).spawn(move || {
            let interval = std::time::Duration::from_secs(
                u64::try_from(st.config.int("analytics-flush-interval")).unwrap_or(3600),
            );
            let mut last = std::time::Instant::now();
            loop {
                let triggered = st.manager.analytics().wait_for_flush(std::time::Duration::from_secs(30));
                if !triggered && last.elapsed() < interval {
                    continue;
                }
                last = std::time::Instant::now();
                let spread =
                    !triggered && st.manager.analytics().num_rules() > ts_engine::analytics::DELAY_WRITE_RULE_SIZE;
                let pause = |n: usize| {
                    if spread {
                        std::thread::sleep(interval / (n as u32 + 1));
                    }
                };
                st.manager.persist_analytics(&pause);
            }
        })?;
    }
    // v31 `log_running_queries_on_crash` (the crash handler): a panic logs every search still running.
    {
        let st = st.clone();
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            st.inflight.log_running_queries();
            default_hook(info);
        }));
    }
    // v31 `on_metrics_refresh_timeout`: the request metrics window rolls every 10 seconds. On macOS the same tick
    // hands the heap's free pages back to the OS (Linux's jemalloc decays them itself, as v31's does; see
    // `metrics::release_free_memory`).
    {
        let st = st.clone();
        std::thread::Builder::new().name("stats-window".into()).spawn(move || {
            loop {
                std::thread::sleep(stats::WINDOW);
                st.stats.roll();
                if let Some(log) = &st.access_log {
                    log.flush();
                }
                #[cfg(target_os = "macos")]
                metrics::release_free_memory(64 << 20);
            }
        })?;
    }
    // D1: the merges of index segments too big for a write to make (`ts_index::text::INLINE_LIMIT`), in the
    // background while writes and searches go on.
    {
        let st = st.clone();
        std::thread::Builder::new().name("index-merges".into()).spawn(move || {
            loop {
                if !st.manager.merge_step() {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        })?;
    }
    // v31 `HouseKeeper::run` (src/housekeeper.cpp:25): expired keys with `autodelete` go every
    // `housekeeping-interval` seconds; the store is compacted every `db-compaction-interval` (0: never). A purge of
    // the allocator's unused memory, asked for when the memory check finds too little free, runs at most every 5 s.
    {
        let st = st.clone();
        std::thread::Builder::new().name("housekeeping".into()).spawn(move || {
            let (mut keys_at, mut compact_at) = (std::time::Instant::now(), std::time::Instant::now());
            let mut next_purge = std::time::Instant::now();
            let every = |name: &str| std::time::Duration::from_secs(u64::try_from(st.config.int(name)).unwrap_or(0));
            loop {
                if st.resources.wait_for_purge(std::time::Duration::from_millis(3050), next_purge) {
                    st.inflight.log_running_queries();
                    metrics::purge_unused_memory();
                    st.resources.invalidate();
                    next_purge = std::time::Instant::now() + std::time::Duration::from_secs(5);
                }
                // v31 (housekeeper.cpp:62): the process's memory, then the searches gone bad.
                st.inflight.active_memory.store(metrics::resident_bytes() as i64, std::sync::atomic::Ordering::Relaxed);
                let now_us = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_micros() as u64);
                st.inflight.log_bad_queries(now_us);
                let compaction = every("db-compaction-interval");
                if !compaction.is_zero() && compact_at.elapsed() >= compaction {
                    eprintln!("Starting DB compaction.");
                    st.manager.store().compact_all();
                    eprintln!("Finished DB compaction.");
                    compact_at = std::time::Instant::now();
                }
                if keys_at.elapsed() >= every("housekeeping-interval") {
                    let removed = st.auth.do_housekeeping();
                    if !removed.is_empty() {
                        eprintln!("Removed expired API keys: {removed:?}");
                    }
                    keys_at = std::time::Instant::now();
                }
            }
        })?;
    }
    let mut rt = tokio::runtime::Builder::new_multi_thread();
    rt.enable_all();
    // v31 `--thread-pool-size`: the threads that run requests (here the blocking pool the handlers use).
    if threads > 0 {
        rt.max_blocking_threads(threads);
    }
    let rt = rt.build()?;
    let served = st.clone();
    let quit = Arc::new(std::sync::atomic::AtomicBool::new(false));
    rt.block_on(async move {
        if served.clustered {
            start_cluster(served.clone(), state_dir, port, quit.clone(), tls.is_some());
        }
        let app = Router::new().fallback(dispatch).layer(DefaultBodyLimit::disable()).with_state(served.clone());
        let listener = tokio::net::TcpListener::bind(&addr).await?;
        // Once the signal comes, the requests in flight get `SHUTDOWN_GRACE` to finish; the server then stops
        // whatever is still open (v31 stops its HTTP loop without waiting for a client, e.g. one holding an import's
        // body open, which kept this server running for ever).
        let (stopping_tx, mut stopping) = tokio::sync::watch::channel(false);
        let signal = {
            let st = served.clone();
            async move {
                shutdown_signal(st).await;
                let _ = stopping_tx.send(true);
            }
        };
        let grace = async move {
            while !*stopping.borrow() {
                if stopping.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
            tokio::time::sleep(SHUTDOWN_GRACE).await;
        };
        let serve = async {
            match &tls {
                Some(certs) => {
                    eprintln!("typesense-rust listening on {addr} (TLS)");
                    let listener =
                        ts_server::tls::TlsListener::new(listener, certs.acceptor().map_err(|e| anyhow!(e))?)?;
                    axum::serve(listener, app.into_make_service_with_connect_info::<ts_server::tls::ClientAddr>())
                        .with_graceful_shutdown(signal)
                        .await?;
                }
                None => {
                    eprintln!("typesense-rust listening on {addr}");
                    // Without TCP_NODELAY a response written in pieces (a streamed export) waited for the client's
                    // delayed ACK on Linux: 40 ms for 300 documents. h2o (v31) and the TLS path here set it.
                    let listener = listener.tap_io(|tcp| {
                        let _ = tcp.set_nodelay(true);
                    });
                    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
                        .with_graceful_shutdown(signal)
                        .await?;
                }
            }
            Ok::<_, anyhow::Error>(())
        };
        tokio::select! {
            r = serve => r?,
            () = grace => eprintln!("Stopping with requests still open after {} s.", SHUTDOWN_GRACE.as_secs()),
        }
        // v31: the peering service quits after the API server (in-flight writes finish first).
        quit.store(true, Ordering::Release);
        if let Some(c) = served.cluster.get() {
            eprintln!("Typesense peering service is going to quit.");
            c.shutdown().await;
        }
        Ok::<_, anyhow::Error>(())
    })?;
    // A clean stop snapshots every changed index, so the next start loads instead of rebuilding.
    st.manager.snapshot_all();
    Ok(())
}

/// v31 `start_raft_server` (typesense_server_utils.cpp:380), once the collections are loaded: the peering
/// service on `peering-address` (else this machine's private address) and `peering-port`, the node started on
/// the nodes configuration, then its loop. A node that cannot start stops the server, as v31's does.
fn start_cluster(
    st: Arc<state::AppState>,
    state_dir: PathBuf,
    api_port: u16,
    quit: Arc<std::sync::atomic::AtomicBool>,
    api_https: bool,
) {
    tokio::spawn(async move {
        while !st.ready.load(Ordering::Acquire) {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let fail = |m: String| -> ! {
            eprintln!("{m}");
            std::process::exit(1);
        };
        let cfg = &st.config;
        let ip = ts_cluster::nodes::peering_ip(cfg.str("peering-address"), cfg.str("peering-subnet"))
            .unwrap_or_else(|e| fail(e));
        let peering_port = u16::try_from(cfg.int("peering-port"))
            .unwrap_or_else(|_| fail(format!("Invalid peering port {}.", cfg.int("peering-port"))));
        let opts = ts_cluster::ClusterOptions {
            state_dir,
            peering_ip: ip.clone(),
            peering_port,
            api_port,
            nodes_path: cfg.str("nodes").to_string(),
            election_timeout_ms: 5000,
            healthy_read_lag: cfg.int("healthy-read-lag"),
            healthy_write_lag: cfg.int("healthy-write-lag"),
            snapshot_interval_s: u64::try_from(cfg.int("snapshot-interval-seconds")).unwrap_or(3600),
            reset_peers_on_error: cfg.bool("reset-peers-on-error"),
            logs_kept_after_snapshot: 1000,
            api_https,
            api_key: cfg.str("api-key").to_string(),
        };
        let cluster = ts_cluster::Cluster::new(opts);
        // v31 `update_proxy_src_ips`: with `proxy-allow-only-peer-src-ips`, `/proxy` serves the peers only.
        if cfg.bool("proxy-allow-only-peer-src-ips") {
            let proxy = st.proxy.clone();
            cluster.set_nodes_hook(Arc::new(move |peers: &[ts_cluster::Peer]| {
                proxy.set_allowed_src_ips(
                    peers.iter().map(|p| p.ip.trim_start_matches('[').trim_end_matches(']').to_string()).collect(),
                );
            }));
        }
        let bind_ip = ip.trim_start_matches('[').trim_end_matches(']').to_string();
        let listener = match tokio::net::TcpListener::bind((bind_ip.as_str(), peering_port)).await {
            Ok(l) => l,
            Err(e) => fail(format!("Failed to start peering service on {ip}:{peering_port}: {e}")),
        };
        let router = ts_cluster::network::router(cluster.clone());
        let listener = listener.tap_io(|tcp| {
            let _ = tcp.set_nodelay(true);
        });
        tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, router).await {
                eprintln!("Peering service stopped: {e}");
            }
        });
        let machine = ts_server::cluster::ServerMachine::new();
        machine.set_state(&st);
        if let Err(e) = cluster.start(machine, &quit).await {
            fail(format!("Failed to start peering state: {e}"));
        }
        eprintln!("Typesense peering service is running on {ip}:{peering_port}");
        eprintln!("Snapshot interval configured as: {}s", cfg.int("snapshot-interval-seconds"));
        let _ = st.cluster.set(cluster.clone());
        st.manager.set_internal_writes(Arc::new(ts_server::cluster::LeaderWrites {
            cluster: cluster.clone(),
            api_key: cfg.str("api-key").to_string(),
        }));
        cluster.run(quit).await;
    });
}

/// v31 `--log-dir`: everything the server prints goes to `<log-dir>/typesense.log`.
fn log_to(path: &std::path::Path) -> anyhow::Result<()> {
    use std::os::fd::AsRawFd;
    let f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    // SAFETY: duplicating a valid open descriptor onto stdout and stderr.
    unsafe {
        if libc::dup2(f.as_raw_fd(), 1) < 0 || libc::dup2(f.as_raw_fd(), 2) < 0 {
            anyhow::bail!("cannot write to {}", path.display());
        }
    }
    Ok(())
}

/// How long the requests in flight may take once the server is told to stop (`docker stop` waits 10 s before
/// SIGKILL).
const SHUTDOWN_GRACE: std::time::Duration = std::time::Duration::from_secs(10);

/// SIGINT or SIGTERM (what `docker stop` sends) stop at once; SIGHUP (v31 `catch_interrupt`) first marks the
/// server as not alive (`/health` 503, so a load balancer drains it) and stops `shutdown-delay-seconds` later.
async fn shutdown_signal(st: Arc<state::AppState>) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut term), Ok(mut hup)) = (signal(SignalKind::terminate()), signal(SignalKind::hangup())) else {
            let _ = tokio::signal::ctrl_c().await;
            return;
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
            _ = hup.recv() => {
                st.shutdown_triggered.store(true, Ordering::Release);
                let secs = u64::try_from(st.config.int("shutdown-delay-seconds")).unwrap_or(0);
                eprintln!("Stopping Typesense server... shutdown is triggered.");
                tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// The store keeps every table file open (RocksDB's default, as in v31), so a store of a few hundred of them needs
/// as many descriptors. The soft limit of open files is raised to the hard one at start: launchd starts processes
/// at 256, and a 7.7M-document import then failed every write ("Too many open files") once the store passed it.
/// Docker's default is already 1,048,576. Deviation: v31 leaves the limit as it finds it.
fn raise_open_files_limit() {
    // SAFETY: plain libc calls on stack values.
    unsafe {
        let mut r: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut r) != 0 {
            return;
        }
        // macOS refuses more than the kernel's per-process cap (and an infinite limit).
        #[cfg(target_os = "macos")]
        let target = {
            let mut cap: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>();
            if libc::sysctlbyname(
                c"kern.maxfilesperproc".as_ptr(),
                (&raw mut cap).cast(),
                &raw mut len,
                std::ptr::null_mut(),
                0,
            ) == 0
                && cap > 0
            {
                r.rlim_max.min(cap as libc::rlim_t)
            } else {
                r.rlim_max
            }
        };
        #[cfg(not(target_os = "macos"))]
        let target = r.rlim_max;
        let before = r.rlim_cur;
        if target <= before {
            return;
        }
        r.rlim_cur = target;
        if libc::setrlimit(libc::RLIMIT_NOFILE, &raw const r) == 0 {
            eprintln!("Open files limit raised from {before} to {target}.");
        } else {
            eprintln!(
                "Open files limit is {before}; could not raise it to {target}: {}",
                std::io::Error::last_os_error()
            );
        }
    }
}
