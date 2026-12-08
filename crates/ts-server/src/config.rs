//! v31's configuration (src/tsconfig.cpp, include/tsconfig.h, the options of
//! src/typesense_server_utils.cpp:80): every option v31 takes, from the same three sources in the same order,
//! each overriding the one before: `TYPESENSE_*` environment variables, the `--config` INI file (`[server]`
//! section), then the command line. Defaults are `Config()`'s (not the command line's: `db-compaction-interval`
//! is 0 there, so off).
//!
//! As v31: a bare boolean flag (`--enable-cors`) is true, `--flag=<v>` is true only for `true` or empty; the
//! command line takes `--name=value`, `--name value` and the short `-d value`. Deviations: an option v31
//! does not know is reported instead of silently ignored; a value that does not parse stops the start (v31
//! ignores it on the command line and in the file, keeping the earlier value, and dies on an uncaught
//! exception in the environment); booleans from the environment are read in any case (v31 takes only
//! `TRUE`, so `true` meant false).

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Str,
    Int,
    /// An unsigned 64-bit integer written as plain digits (v31 `std::from_chars`).
    U64,
    Float,
    Bool,
}

/// What typesense-rust does with an option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Used,
    /// Accepted, no effect here (the reason is printed at start when the option is set).
    NoEffect(&'static str),
    /// Used by a cluster (`--nodes`), no effect on a node alone.
    Cluster,
}

struct Spec {
    name: &'static str,
    short: Option<char>,
    env: &'static [&'static str],
    kind: Kind,
    default: &'static str,
    usage: Use,
}

const CLUSTER: Use = Use::Cluster;

macro_rules! spec {
    ($name:literal, $short:expr, [$($env:literal),*], $kind:ident, $default:literal, $usage:expr) => {
        Spec { name: $name, short: $short, env: &[$($env),*], kind: Kind::$kind, default: $default, usage: $usage }
    };
}

/// Every v31 option. Deprecated aliases (`listen-address`, `listen-port`) come before their replacement so
/// the replacement wins within a source, as in v31.
const SPECS: &[Spec] = &[
    spec!("data-dir", Some('d'), ["TYPESENSE_DATA_DIR"], Str, "", Use::Used),
    spec!("api-key", Some('a'), ["TYPESENSE_API_KEY"], Str, "", Use::Used),
    spec!("search-only-api-key", Some('s'), ["TYPESENSE_SEARCH_ONLY_API_KEY"], Str, "", Use::Used),
    spec!("health-rusage-api-key", None, ["TYPESENSE_HEALTH_RUSAGE_API_KEY"], Str, "", Use::Used),
    spec!("analytics-dir", None, ["TYPESENSE_ANALYTICS_DIR"], Str, "", Use::Used),
    spec!("analytics-db-ttl", None, ["TYPESENSE_ANALYTICS_DB_TTL"], Int, "2419200", Use::Used),
    spec!("analytics-minute-rate-limit", None, ["TYPESENSE_ANALYTICS_MINUTE_RATE_LIMIT"], Int, "5", Use::Used),
    spec!("shutdown-delay-seconds", None, ["TYPESENSE_SHUTDOWN_DELAY_SECONDS"], Int, "0", Use::Used),
    spec!("listen-address", Some('h'), ["TYPESENSE_LISTEN_ADDRESS"], Str, "", Use::Used),
    spec!("api-address", None, ["TYPESENSE_API_ADDRESS"], Str, "0.0.0.0", Use::Used),
    spec!("listen-port", Some('p'), ["TYPESENSE_LISTEN_PORT"], Int, "0", Use::Used),
    spec!("api-port", None, ["TYPESENSE_API_PORT"], Int, "8108", Use::Used),
    spec!("peering-address", None, ["TYPESENSE_PEERING_ADDRESS"], Str, "", CLUSTER),
    spec!("peering-port", None, ["TYPESENSE_PEERING_PORT"], Int, "8107", CLUSTER),
    spec!("peering-subnet", None, ["TYPESENSE_PEERING_SUBNET"], Str, "", CLUSTER),
    spec!("nodes", None, ["TYPESENSE_NODES"], Str, "", Use::Used),
    spec!("master", Some('m'), ["TYPESENSE_MASTER"], Str, "", Use::Used),
    spec!("ssl-certificate", Some('c'), ["TYPESENSE_SSL_CERTIFICATE"], Str, "", Use::Used),
    spec!("ssl-certificate-key", Some('k'), ["TYPESENSE_SSL_CERTIFICATE_KEY"], Str, "", Use::Used),
    spec!("ssl-refresh-interval-seconds", None, ["TYPESENSE_SSL_REFRESH_INTERVAL_SECONDS"], Int, "28800", Use::Used),
    spec!(
        "http-client-ca-certificate",
        None,
        ["TYPESENSE_HTTP_CLIENT_CA_CERTIFICATE"],
        Str,
        "",
        Use::NoEffect("model downloads use the bundled web roots")
    ),
    spec!("enable-cors", None, ["TYPESENSE_ENABLE_CORS"], Bool, "true", Use::Used),
    spec!("cors-domains", None, ["TYPESENSE_CORS_DOMAINS"], Str, "", Use::Used),
    spec!("max-memory-ratio", None, ["TYPESENSE_MAX_MEMORY_RATIO"], Float, "1", Use::NoEffect("deprecated in v31")),
    spec!("snapshot-interval-seconds", None, ["TYPESENSE_SNAPSHOT_INTERVAL_SECONDS"], Int, "3600", Use::Used),
    spec!(
        "snapshot-max-byte-count-per-rpc",
        None,
        ["TYPESENSE_SNAPSHOT_MAX_BYTE_COUNT_PER_RPC"],
        Int,
        "4194304",
        Use::NoEffect("a snapshot goes to a follower as one stream")
    ),
    spec!("healthy-read-lag", None, ["TYPESENSE_HEALTHY_READ_LAG"], Int, "1000", CLUSTER),
    spec!("healthy-write-lag", None, ["TYPESENSE_HEALTHY_WRITE_LAG"], Int, "500", CLUSTER),
    spec!("log-slow-requests-time-ms", None, ["TYPESENSE_LOG_SLOW_REQUESTS_TIME_MS"], Int, "-1", Use::Used),
    spec!("log-slow-searches-time-ms", None, ["TYPESENSE_LOG_SLOW_SEARCHES_TIME_MS"], Int, "30000", Use::Used),
    spec!(
        "num-collections-parallel-load",
        None,
        ["TYPESENSE_NUM_COLLECTIONS_PARALLEL_LOAD"],
        Int,
        "0",
        Use::NoEffect("collections load from their index snapshots")
    ),
    spec!(
        "num-documents-parallel-load",
        None,
        ["TYPESENSE_NUM_DOCUMENTS_PARALLEL_LOAD"],
        Int,
        "1000",
        Use::NoEffect("collections load from their index snapshots")
    ),
    spec!("thread-pool-size", None, ["TYPESENSE_THREAD_POOL_SIZE"], Int, "0", Use::Used),
    spec!("log-dir", None, ["TYPESENSE_LOG_DIR"], Str, "", Use::Used),
    spec!("config", None, [], Str, "", Use::Used),
    spec!("enable-access-logging", None, ["TYPESENSE_ENABLE_ACCESS_LOGGING"], Bool, "false", Use::Used),
    spec!("enable-search-logging", None, ["TYPESENSE_ENABLE_SEARCH_LOGGING"], Bool, "false", Use::Used),
    spec!("enable-search-analytics", None, ["TYPESENSE_ENABLE_SEARCH_ANALYTICS"], Bool, "false", Use::Used),
    spec!("disk-used-max-percentage", None, ["TYPESENSE_DISK_USED_MAX_PERCENTAGE"], Int, "100", Use::Used),
    spec!("memory-used-max-percentage", None, ["TYPESENSE_MEMORY_USED_MAX_PERCENTAGE"], Int, "100", Use::Used),
    spec!("skip-writes", None, ["TYPESENSE_SKIP_WRITES"], Bool, "false", Use::Used),
    spec!(
        "write-priority-max-percentage",
        None,
        ["TYPESENSE_WRITE_PRIORITY_MAX_PERCENTAGE"],
        Int,
        "25",
        Use::NoEffect("writes do not queue behind searches here")
    ),
    spec!("reset-peers-on-error", None, ["TYPESENSE_RESET_PEERS_ON_ERROR"], Bool, "false", CLUSTER),
    spec!("cache-num-entries", None, ["TYPESENSE_CACHE_NUM_ENTRIES"], Int, "1000", Use::Used),
    spec!("embedding-cache-num-entries", None, ["TYPESENSE_EMBEDDING_CACHE_NUM_ENTRIES"], Int, "100", Use::Used),
    spec!("analytics-flush-interval", None, ["TYPESENSE_ANALYTICS_FLUSH_INTERVAL"], Int, "3600", Use::Used),
    spec!("housekeeping-interval", None, ["TYPESENSE_HOUSEKEEPING_INTERVAL"], Int, "1800", Use::Used),
    spec!(
        "enable-lazy-filter",
        None,
        ["TYPESENSE_ENABLE_LAZY_FILTER"],
        Bool,
        "false",
        Use::NoEffect("filters are evaluated against the smaller side already")
    ),
    spec!("db-compaction-interval", None, ["TYPESENSE_DB_COMPACTION_INTERVAL"], Int, "0", Use::Used),
    spec!("filter-by-max-ops", None, ["TYPESENSE_FILTER_BY_MAX_OPS"], Int, "100", Use::Used),
    spec!("max-query-len", None, ["TYPESENSE_MAX_QUERY_LEN"], U64, "0", Use::Used),
    spec!("max-per-page", None, ["TYPESENSE_MAX_PER_PAGE"], Int, "250", Use::Used),
    spec!("max-group-limit", None, ["TYPESENSE_MAX_GROUP_LIMIT"], Int, "99", Use::Used),
    spec!(
        "max-indexing-concurrency",
        None,
        ["TYPESENSE_MAX_INDEXING_CONCURRENCY"],
        Int,
        "4",
        Use::NoEffect("one writer per collection")
    ),
    spec!("proxy-rate-limit", None, ["TYPESENSE_PROXY_RATE_LIMIT"], Int, "1000", Use::Used),
    spec!("proxy-disallowed-dest-cidrs", None, ["TYPESENSE_PROXY_DISALLOWED_DEST_CIDRS"], Str, "", Use::Used),
    spec!("proxy-allow-only-peer-src-ips", None, ["TYPESENSE_PROXY_ALLOW_ONLY_PEER_SRC_IPS"], Bool, "false", Use::Used),
    spec!("db-write-buffer-size", None, ["TYPESENSE_DB_WRITE_BUFFER_SIZE"], Int, "4194304", Use::Used),
    spec!("db-max-write-buffer-number", None, ["TYPESENSE_DB_MAX_WRITE_BUFFER_NUMBER"], Int, "2", Use::Used),
    spec!("db-max-log-file-size", None, ["TYPESENSE_DB_MAX_LOG_FILE_SIZE"], Int, "4194304", Use::Used),
    spec!("db-keep-log-file-num", None, ["TYPESENSE_DB_KEEP_LOG_FILE_NUM"], Int, "5", Use::Used),
    // typesense-rust's own: the largest request body read into memory (an import streams and has no limit). v31
    // reads a body of any size before it checks the key; this is Elasticsearch's `http.max_content_length`.
    spec!("max-request-body-size", None, ["TYPESENSE_MAX_REQUEST_BODY_SIZE"], Int, "104857600", Use::Used),
];

fn spec(name: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.name == name)
}

#[derive(Clone, Debug, PartialEq)]
enum Val {
    Str(String),
    Int(i64),
    U64(u64),
    Float(f64),
    Bool(bool),
}

#[derive(Debug)]
pub struct Config {
    values: BTreeMap<&'static str, Val>,
    /// Options some source set.
    set: BTreeSet<&'static str>,
    /// Things worth a line at start (unknown options).
    pub warnings: Vec<String>,
    /// The options v31 keeps a validity flag for (`max_query_len_valid`, `write_priority_max_percentage_valid`):
    /// their last value did not parse; `validate` reports it, a later valid value clears it.
    invalid: BTreeSet<&'static str>,
}

/// v31 `std::from_chars` into `uint64_t` over the whole value: digits only, in range.
fn parse_u64_strict(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn parse_int(s: &str) -> Option<i64> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return i64::from_str_radix(h, 16).ok();
    }
    t.parse().ok()
}

/// A boolean from the environment, in any case.
fn env_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

impl Config {
    pub fn defaults() -> Self {
        let mut values = BTreeMap::new();
        for s in SPECS {
            let v = match s.kind {
                Kind::Str => Val::Str(s.default.to_string()),
                Kind::Int => Val::Int(parse_int(s.default).unwrap_or(0)),
                Kind::U64 => Val::U64(s.default.parse().unwrap_or(0)),
                Kind::Float => Val::Float(s.default.parse().unwrap_or(0.0)),
                Kind::Bool => Val::Bool(s.default == "true"),
            };
            values.insert(s.name, v);
        }
        Self { values, set: BTreeSet::new(), warnings: Vec::new(), invalid: BTreeSet::new() }
    }

    fn put(
        &mut self,
        s: &'static Spec,
        raw: &str,
        source: &str,
        bool_of: impl Fn(&str) -> Option<bool>,
    ) -> Result<(), String> {
        let bad = || format!("Invalid value for `{}` ({source}): `{raw}`.", s.name);
        // v31 keeps a validity flag for these two (tsconfig.cpp:155, 167): checked by `validate`.
        if s.name == "max-query-len" || s.name == "write-priority-max-percentage" {
            let parsed = if s.name == "max-query-len" {
                parse_u64_strict(raw).map(Val::U64)
            } else {
                // `from_chars` into an int: an optional `-`, digits, nothing else; then 0..=100.
                let digits = raw.strip_prefix('-').unwrap_or(raw);
                (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| raw.parse::<i64>().ok())
                    .flatten()
                    .filter(|v| (0..=100).contains(v))
                    .map(Val::Int)
            };
            match parsed {
                Some(v) => {
                    self.invalid.remove(s.name);
                    self.values.insert(s.name, v);
                    self.set.insert(s.name);
                }
                None => {
                    self.invalid.insert(s.name);
                }
            }
            return Ok(());
        }
        let v = match s.kind {
            Kind::Str => Val::Str(raw.to_string()),
            Kind::Int => Val::Int(parse_int(raw).ok_or_else(bad)?),
            Kind::U64 => Val::U64(parse_u64_strict(raw).ok_or_else(bad)?),
            Kind::Float => Val::Float(raw.trim().parse().map_err(|_| bad())?),
            Kind::Bool => Val::Bool(bool_of(raw).ok_or_else(bad)?),
        };
        // The deprecated names set the new option (v31 assigns `api_address` / `api_port` for both).
        let name = match s.name {
            "listen-address" => "api-address",
            "listen-port" => "api-port",
            n => n,
        };
        self.values.insert(name, v.clone());
        self.values.insert(s.name, v);
        self.set.insert(s.name);
        Ok(())
    }

    /// v31 `load_config_env` + `load_config_file` + `load_config_cmd_args`. `args` without the program name.
    pub fn load(args: &[String], env: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let mut c = Self::defaults();
        c.load_env(env)?;
        c.load_file(args)?;
        c.load_cmd_args(args)?;
        c.validate()?;
        Ok(c)
    }

    /// v31 `load_config_env`: an empty variable is unset (v31 tests `.empty()`; an empty TYPESENSE_ENABLE_CORS is
    /// its default, on), except TYPESENSE_MAX_QUERY_LEN, read when it is there at all (tsconfig.cpp:177): empty,
    /// it is an invalid value.
    pub fn load_env(&mut self, env: impl Fn(&str) -> Option<String>) -> Result<(), String> {
        for s in SPECS {
            for var in s.env {
                if let Some(v) = env(var).filter(|v| !v.is_empty() || s.name == "max-query-len") {
                    self.put(s, &v, var, env_bool)?;
                }
            }
        }
        Ok(())
    }

    /// v31 `load_config_file`: the file the command line names (`--config` has no variable).
    pub fn load_file(&mut self, args: &[String]) -> Result<(), String> {
        let cmd = Self::parse_args(args, &mut Vec::new())?;
        let Some(path) = cmd.iter().rev().find(|(n, _)| n.name == "config").map(|(_, v)| v.clone()) else {
            return Ok(());
        };
        let text = std::fs::read_to_string(&path).map_err(|_| "Error parsing the configuration file.".to_string())?;
        let ini = parse_ini(&text).ok_or_else(|| "Error parsing the configuration file.".to_string())?;
        for (k, v) in ini {
            match spec(&k) {
                // v31 reads `enable-cors` lower-cased, the other booleans as written.
                Some(s) if s.name == "enable-cors" => {
                    self.put(s, &v, "config file", |x| Some(x.eq_ignore_ascii_case("true")))?;
                }
                Some(s) => self.put(s, &v, "config file", |x| Some(x == "true"))?,
                None => self.warnings.push(format!("unknown option `{k}` in the configuration file, ignored")),
            }
        }
        self.values.insert("config", Val::Str(path));
        self.set.insert("config");
        Ok(())
    }

    /// v31 `load_config_cmd_args`: `listen-*` applied before `api-*` whatever their order.
    pub fn load_cmd_args(&mut self, args: &[String]) -> Result<(), String> {
        let mut cmd = Self::parse_args(args, &mut self.warnings)?;
        cmd.sort_by_key(|(s, _)| !s.name.starts_with("listen-"));
        for (s, v) in cmd {
            if s.name == "config" {
                continue;
            }
            self.put(s, &v, "command line", |x| Some(x.is_empty() || x == "true"))?;
        }
        Ok(())
    }

    /// The command line as (option, value) pairs in order; a bare boolean flag is `true`.
    fn parse_args(args: &[String], warnings: &mut Vec<String>) -> Result<Vec<(&'static Spec, String)>, String> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            i += 1;
            let (s, inline) = if let Some(long) = a.strip_prefix("--") {
                let (name, val) = match long.split_once('=') {
                    Some((n, v)) => (n, Some(v.to_string())),
                    None => (long, None),
                };
                match spec(name) {
                    Some(s) => (s, val),
                    None => {
                        warnings.push(format!("unknown option `--{name}`, ignored"));
                        continue;
                    }
                }
            } else if let Some(short) = a.strip_prefix('-').filter(|x| x.chars().count() == 1) {
                let ch = short.chars().next().unwrap_or(' ');
                match SPECS.iter().find(|s| s.short == Some(ch)) {
                    Some(s) => (s, None),
                    None => {
                        warnings.push(format!("unknown option `-{ch}`, ignored"));
                        continue;
                    }
                }
            } else {
                warnings.push(format!("argument `{a}` ignored"));
                continue;
            };
            let value = match inline {
                Some(v) => v,
                None if s.kind == Kind::Bool => "true".to_string(),
                None if i < args.len() => {
                    i += 1;
                    args[i - 1].clone()
                }
                None => return Err(format!("Option `--{}` needs a value.", s.name)),
            };
            out.push((s, value));
        }
        Ok(out)
    }

    /// v31 `Config::is_valid` and the checks at the start of `run_server`.
    pub fn validate(&self) -> Result<(), String> {
        if self.invalid.contains("max-query-len") {
            return Err("Invalid value for `max-query-len`; expected a non-negative integer.".into());
        }
        let wp = self.int("write-priority-max-percentage");
        if self.invalid.contains("write-priority-max-percentage") || !(0..=100).contains(&wp) {
            return Err(
                "Invalid value for `write-priority-max-percentage`; expected an integer between 0 and 100.".into()
            );
        }
        if self.str("data-dir").is_empty() {
            return Err("Data directory is not specified.".into());
        }
        if self.str("api-key").is_empty() {
            return Err("API key is not specified.".into());
        }
        Ok(())
    }

    pub fn str(&self, name: &str) -> &str {
        match self.values.get(name) {
            Some(Val::Str(s)) => s,
            _ => "",
        }
    }

    pub fn int(&self, name: &str) -> i64 {
        match self.values.get(name) {
            Some(Val::Int(v)) => *v,
            Some(Val::U64(v)) => i64::try_from(*v).unwrap_or(i64::MAX),
            _ => 0,
        }
    }

    /// v31 `Config::update_config` (tsconfig.cpp:11): the checks of the settings `POST /config` changes. Every
    /// setting is checked before any is applied (v31 applies them one by one and stops at the first bad one,
    /// leaving the earlier ones changed). Unknown settings are ignored.
    pub fn check_update(v: &serde_json::Value) -> Result<(), String> {
        let int = |k: &str| v.get(k).map(|x| x.as_i64().filter(|_| x.is_i64() || x.is_u64()));
        let pos = |k: &str, what: &str| -> Result<(), String> {
            match int(k) {
                None | Some(Some(1..)) => Ok(()),
                Some(Some(_)) => Err(format!("Configuration `{k}` must be a positive integer.")),
                Some(None) => Err(format!("Configuration `{k}` must be {what}.")),
            }
        };
        for k in ["log-slow-requests-time-ms", "log-slow-searches-time-ms"] {
            if let Some(None) = int(k) {
                return Err(format!("Configuration `{k}` must be an integer."));
            }
        }
        for k in ["enable-search-logging", "skip-writes"] {
            if v.get(k).is_some_and(|x| !x.is_boolean()) {
                return Err(format!("Configuration `{k}` must be a boolean."));
            }
        }
        pos("healthy-read-lag", "a positive integer")?;
        pos("healthy-write-lag", "an integer")?;
        pos("cache-num-entries", "an integer")?;
        pos("embedding-cache-num-entries", "an integer")?;
        if let Some(x) = v.get("write-priority-max-percentage")
            && !x.as_i64().filter(|_| x.is_i64() || x.is_u64()).is_some_and(|n| (0..=100).contains(&n))
        {
            return Err("Configuration `write-priority-max-percentage` must be an integer between 0 and 100.".into());
        }
        Ok(())
    }

    /// v31 `Config::update_config`: `check_update`, then the settings kept here (the running server applies
    /// them from the same body).
    pub fn update_config(&mut self, v: &serde_json::Value) -> Result<(), String> {
        Self::check_update(v)?;
        let Some(obj) = v.as_object() else { return Ok(()) };
        for (k, x) in obj {
            let Some(s) = spec(k) else { continue };
            let val = match (s.kind, x) {
                (Kind::Int, x) if x.is_i64() || x.is_u64() => x.as_i64().map(Val::Int),
                (Kind::Bool, serde_json::Value::Bool(b)) => Some(Val::Bool(*b)),
                _ => None,
            };
            let runtime = matches!(
                s.name,
                "log-slow-requests-time-ms"
                    | "log-slow-searches-time-ms"
                    | "enable-search-logging"
                    | "skip-writes"
                    | "healthy-read-lag"
                    | "healthy-write-lag"
                    | "cache-num-entries"
                    | "embedding-cache-num-entries"
                    | "write-priority-max-percentage"
            );
            if let (true, Some(val)) = (runtime, val) {
                self.values.insert(s.name, val);
            }
        }
        Ok(())
    }

    pub fn u64(&self, name: &str) -> u64 {
        match self.values.get(name) {
            Some(Val::U64(v)) => *v,
            Some(Val::Int(v)) => u64::try_from(*v).unwrap_or(0),
            _ => 0,
        }
    }

    pub fn bool(&self, name: &str) -> bool {
        matches!(self.values.get(name), Some(Val::Bool(true)))
    }

    pub fn api_address(&self) -> &str {
        self.str("api-address")
    }

    pub fn api_port(&self) -> i64 {
        self.int("api-port")
    }

    /// The options set that have no effect here, with the reason.
    pub fn no_effect(&self) -> Vec<String> {
        SPECS
            .iter()
            .filter(|s| self.set.contains(s.name))
            .filter_map(|s| match s.usage {
                Use::NoEffect(why) => Some(format!("`{}` is set but has no effect: {why}", s.name)),
                Use::Cluster if self.str("nodes").is_empty() => {
                    Some(format!("`{}` is set but has no effect: only a cluster (`--nodes`) uses it", s.name))
                }
                Use::Cluster | Use::Used => None,
            })
            .collect()
    }
}

/// inih's format as v31 reads it: `[section]`, `name = value` or `name: value`, `;`/`#` comment lines and
/// ` ;` inline comments; only `[server]` is kept. None on a malformed line (inih's parse error).
fn parse_ini(text: &str) -> Option<Vec<(String, String)>> {
    let mut section = String::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            section = rest.split(']').next()?.trim().to_string();
            if !rest.contains(']') {
                return None;
            }
            continue;
        }
        let at = line.find(['=', ':'])?;
        let (k, v) = (line[..at].trim(), line[at + 1..].trim());
        let v = v.split(" ;").next().unwrap_or(v).trim();
        if section == "server" {
            out.push((k.to_string(), v.to_string()));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(args: &[&str], env: &[(&str, &str)]) -> Result<Config, String> {
        let args: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
        let env: BTreeMap<String, String> = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Config::load(&args, |k| env.get(k).cloned())
    }

    #[test]
    fn sources_in_v31_order() {
        let c = load(&[], &[("TYPESENSE_DATA_DIR", "/data"), ("TYPESENSE_API_KEY", "k")]).expect("env only");
        assert_eq!(
            (c.str("data-dir"), c.str("api-key"), c.api_port(), c.api_address()),
            ("/data", "k", 8108, "0.0.0.0")
        );
        assert!(c.bool("enable-cors"), "on by default");
        assert_eq!(c.int("db-compaction-interval"), 0, "Config() default, not the command line's");
        let c = load(
            &["--api-port=9000", "-d", "/other", "--api-key", "k2"],
            &[("TYPESENSE_DATA_DIR", "/data"), ("TYPESENSE_API_PORT", "8200")],
        )
        .expect("command line wins");
        assert_eq!((c.str("data-dir"), c.str("api-key"), c.api_port()), ("/other", "k2", 9000));
        let c = load(&["-d", "/d", "-a", "k", "--listen-port", "7000"], &[]).expect("deprecated alias");
        assert_eq!(c.api_port(), 7000);
        assert_eq!(load(&[], &[("TYPESENSE_API_KEY", "k")]).unwrap_err(), "Data directory is not specified.");
        assert_eq!(load(&["-d", "/d"], &[]).unwrap_err(), "API key is not specified.");
    }

    #[test]
    fn booleans_like_v31() {
        let base = [("TYPESENSE_DATA_DIR", "/d"), ("TYPESENSE_API_KEY", "k")];
        let with = |args: &[&str], extra: &[(&str, &str)]| {
            let env: Vec<(&str, &str)> = base.iter().chain(extra).copied().collect();
            load(args, &env).expect("valid")
        };
        assert!(!with(&[], &[("TYPESENSE_ENABLE_CORS", "false")]).bool("enable-cors"));
        assert!(with(&[], &[("TYPESENSE_ENABLE_CORS", "")]).bool("enable-cors"), "empty is unset: on");
        assert!(with(&[], &[("TYPESENSE_ENABLE_CORS", "true")]).bool("enable-cors"), "deviation: lower case read");
        assert!(!with(&["--enable-cors=false"], &[]).bool("enable-cors"));
        assert!(with(&["--enable-access-logging"], &[]).bool("enable-access-logging"), "a bare flag is true");
        assert!(!with(&["--enable-access-logging=TRUE"], &[]).bool("enable-access-logging"), "v31: only `true`");
        // A bare boolean flag does not take the next argument.
        let c = with(&["--enable-access-logging", "--api-port", "9"], &[]);
        assert_eq!(c.api_port(), 9);
        assert!(
            load(&[], &[("TYPESENSE_DATA_DIR", "/d"), ("TYPESENSE_API_KEY", "k"), ("TYPESENSE_ENABLE_CORS", "maybe")])
                .is_err()
        );
    }

    #[test]
    fn file_unknown_options_and_bad_values() {
        let dir = std::env::temp_dir().join(format!("ts-server-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let f = dir.join("typesense.ini");
        std::fs::write(&f, "; a comment\n[server]\napi-key = from-file\nenable-cors = FALSE ; inline\nmax-per-page: 100\nnot-an-option = 1\n[other]\napi-port = 1\n")
            .expect("ini");
        let path = f.to_str().expect("path");
        let c = load(&["--config", path, "--data-dir=/d", "--bogus=1"], &[("TYPESENSE_API_KEY", "from-env")])
            .expect("file");
        assert_eq!(c.str("api-key"), "from-file", "the file overrides the environment");
        assert!(!c.bool("enable-cors"), "`enable-cors` is lower-cased: FALSE is false");
        assert_eq!((c.int("max-per-page"), c.api_port()), (100, 8108), "only [server] counts");
        assert_eq!(c.warnings.len(), 2, "{:?}", c.warnings);
        assert!(
            load(&["--config", path, "--data-dir=/d", "--api-port=abc"], &[]).is_err(),
            "a bad value stops the start"
        );
        std::fs::write(&f, "[server\napi-key = x\n").expect("ini");
        assert_eq!(load(&["--config", path, "-d", "/d"], &[]).unwrap_err(), "Error parsing the configuration file.");
        assert!(load(&["-d", "/d", "-a", "k", "--write-priority-max-percentage=101"], &[]).is_err());
        let c =
            load(&["-d", "/d", "-a", "k", "--peering-address=10.0.0.1", "--max-memory-ratio=0.5"], &[]).expect("valid");
        assert_eq!(c.no_effect().len(), 2);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
