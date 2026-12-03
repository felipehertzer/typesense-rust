use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use ts_engine::CollectionManager;

pub struct AppState {
    pub manager: std::sync::Arc<CollectionManager>,
    pub auth: ts_auth::AuthManager,
    /// v31 `RateLimitManager`.
    pub ratelimits: ts_engine::ratelimit::RateLimitManager,
    /// v31 `HttpProxy` and `APIAcl` (`/proxy`, `/proxy_sse`).
    pub proxy: std::sync::Arc<ts_engine::http_proxy::Proxy>,
    pub version: String,
    /// The settings the server started with (`config`).
    pub config: crate::config::Config,
    pub data_dir: std::path::PathBuf,
    /// v31 `get_state_dir_path()`: where the store lives (`/metrics.json` disk figures).
    pub state_dir: std::path::PathBuf,
    pub routes: crate::routes::RouteTable,
    /// None when CORS is off.
    pub cors: Option<crate::http::Cors>,
    /// Search responses kept by `use_cache` (v31 `res_cache`).
    pub cache: crate::cache::ResponseCache,
    /// Every collection is loaded (v31 `is_read_caught_up` on a single node); until then the routes that
    /// need data answer 503.
    pub ready: AtomicBool,
    /// SIGHUP received: `/health` answers 503 until the server stops `shutdown-delay-seconds` later.
    pub shutdown_triggered: AtomicBool,
    /// The settings `POST /config` changes while the server runs.
    pub slow_requests_ms: AtomicI64,
    pub slow_searches_ms: AtomicI64,
    pub skip_writes: AtomicBool,
    /// v31 `enable-search-logging`: each search request logged (`event=search_request`).
    pub search_logging: AtomicBool,
    /// `disk-used-max-percentage` / `memory-used-max-percentage` against the machine.
    pub resources: crate::metrics::ResourceCheck,
    /// Request rates and latencies for `/stats.json`.
    pub stats: crate::stats::Stats,
    /// Write requests running or waiting for their collection (v31's queued writes).
    pub queued_writes: AtomicI64,
    /// Write requests applied since the start (`/status` indexes; there is no raft log).
    pub applied_writes: AtomicU64,
    /// v31 `--enable-access-logging` with a `--log-dir`.
    pub access_log: Option<crate::stats::AccessLog>,
    /// v31 `HouseKeeper`'s in-flight searches.
    pub inflight: crate::inflight::InFlight,
    /// `max-request-body-size`: a larger body (an import aside) is refused with 413 before it is read.
    pub max_body: usize,
    /// Started with `--nodes`: writes go through the raft log (the node set once the collections are loaded).
    pub clustered: bool,
    pub cluster: std::sync::OnceLock<std::sync::Arc<ts_cluster::Cluster>>,
}

impl AppState {
    /// A server over `manager` with the default configuration and bootstrap key `api_key`, its keys and rate
    /// limits kept in the manager's store: what the ported v31 tests drive the handlers with.
    pub fn for_tests(manager: std::sync::Arc<CollectionManager>, api_key: &str, data_dir: &std::path::Path) -> Self {
        let store = manager.store().clone();
        let config = crate::config::Config::load(
            &[format!("--data-dir={}", data_dir.display()), format!("--api-key={api_key}")],
            |_| None,
        )
        .expect("default configuration");
        AppState {
            auth: ts_auth::AuthManager::open(store.clone(), api_key).expect("auth manager"),
            ratelimits: ts_engine::ratelimit::RateLimitManager::open(store).expect("rate limits"),
            proxy: manager.proxy(),
            manager,
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: data_dir.to_path_buf(),
            state_dir: data_dir.join("db"),
            routes: crate::routes::table(),
            cors: None,
            cache: crate::cache::ResponseCache::new(config.int("cache-num-entries").max(0) as usize),
            ready: AtomicBool::new(true),
            shutdown_triggered: AtomicBool::new(false),
            slow_requests_ms: config.int("log-slow-requests-time-ms").into(),
            slow_searches_ms: config.int("log-slow-searches-time-ms").into(),
            skip_writes: AtomicBool::new(false),
            search_logging: AtomicBool::new(false),
            resources: crate::metrics::ResourceCheck::new(),
            stats: crate::stats::Stats::default(),
            queued_writes: AtomicI64::new(0),
            applied_writes: AtomicU64::new(0),
            access_log: None,
            inflight: Default::default(),
            clustered: false,
            cluster: std::sync::OnceLock::new(),
            max_body: usize::try_from(config.int("max-request-body-size")).unwrap_or(usize::MAX),
            config,
        }
    }

    /// v31 `HttpServer::is_alive`: in a cluster, also caught up for reads.
    pub fn is_alive(&self) -> bool {
        self.ready.load(Ordering::Acquire)
            && !self.shutdown_triggered.load(Ordering::Acquire)
            && (!self.clustered || self.cluster.get().is_some_and(|c| c.is_alive()))
    }

    /// v31's readiness check (http_server.cpp:505): the collections loaded, and in a cluster caught up for
    /// reads (or for writes).
    pub fn caught_up(&self, write: bool) -> bool {
        if !self.ready.load(Ordering::Acquire) {
            return false;
        }
        if !self.clustered {
            return true;
        }
        self.cluster.get().is_some_and(|c| if write { c.is_write_caught_up() } else { c.is_read_caught_up() })
    }

    /// None when there is room for writes, else v31's resource name (`OUT_OF_DISK`, `OUT_OF_MEMORY`).
    pub fn resource_error(&self) -> Option<&'static str> {
        self.resources.status(
            &self.data_dir,
            self.config.int("disk-used-max-percentage"),
            self.config.int("memory-used-max-percentage"),
        )
    }
}
