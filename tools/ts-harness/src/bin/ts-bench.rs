//! Latency and load benchmarks over the read part of a request corpus.
//!
//!   ts-bench latency --url URL --key-file F --corpus queries.jsonl --label v31 --out lat.jsonl
//!   ts-bench load    --url URL --key-file F --corpus queries.jsonl --label v31 --concurrency 8 --seconds 60
//!   ts-bench mem     --url URL --key-file F --container ts-rust-v31
//!   ts-bench endpoints --plan DIR --key-file F --server v31=HOST:PORT:PID --server rust=HOST:PORT:PID --out OUT.json
//!   ts-bench upstream --port 28140 --port 28141
//!
//! Only run timings on an idle machine; memory readings don't depend on load.
//!
//! Compare servers by `rss_bytes`, the process RSS read from `/proc/1/status` in `--container`.
//! The jemalloc numbers of `/metrics.json` leave out whatever v31 allocates with plain `malloc`,
//! the HNSW vectors among them (measured 18/11: +8–178 B/doc in jemalloc, +430–1.860 B/doc of RSS).

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_harness::{Client, load_corpus, percentile};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Args, Clone)]
struct Common {
    #[arg(long)]
    url: String,
    #[arg(long)]
    key_file: PathBuf,
    /// Docker container the server runs in (as PID 1); its RSS is the memory figure to compare.
    #[arg(long)]
    container: Option<String>,
}

#[derive(Subcommand)]
enum Cmd {
    Latency {
        #[command(flatten)]
        c: Common,
        #[arg(long)]
        corpus: PathBuf,
        #[arg(long)]
        label: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 7)]
        runs: usize,
        #[arg(long, default_value_t = 2)]
        warmup: usize,
        #[arg(long)]
        only: Option<String>,
    },
    Load {
        #[command(flatten)]
        c: Common,
        #[arg(long)]
        corpus: PathBuf,
        #[arg(long)]
        label: String,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, default_value_t = 8)]
        concurrency: usize,
        #[arg(long, default_value_t = 60)]
        seconds: u64,
        #[arg(long)]
        only: Option<String>,
    },
    Mem {
        #[command(flatten)]
        c: Common,
    },
    /// Every API endpoint's time, CPU and memory on two native servers (`ts_harness::endpoints`).
    Endpoints {
        #[arg(long)]
        plan: PathBuf,
        #[arg(long)]
        key_file: PathBuf,
        /// `label=host:port:pid`, twice (`v31` and `rust`).
        #[arg(long)]
        server: Vec<String>,
        #[arg(long)]
        out: PathBuf,
        /// Only the cases whose name this matches.
        #[arg(long)]
        only: Option<String>,
    },
    /// Fixed-answer LLM and proxy upstreams for the endpoints plan.
    Upstream {
        #[arg(long)]
        port: Vec<u16>,
    },
}

/// `VmRSS` and `RssAnon` of PID 1 in the container, in bytes.
fn process_rss(container: &str) -> Option<(u64, u64)> {
    let out = std::process::Command::new("docker").args(["exec", container, "cat", "/proc/1/status"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let kb = |key: &str| {
        text.lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .map(|v| v * 1024)
    };
    Some((kb("VmRSS:")?, kb("RssAnon:")?))
}

fn memory(client: &Client, c: &Common) -> Value {
    let m = client.get_json("/metrics.json").unwrap_or(Value::Null);
    let num = |k: &str| m.get(k).and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or(v.as_u64()));
    let rss = c.container.as_deref().and_then(process_rss);
    json!({
        "rss_bytes": rss.map(|r| r.0),
        "rss_anon_bytes": rss.map(|r| r.1),
        "jemalloc_allocated_bytes": num("typesense_memory_allocated_bytes"),
        "jemalloc_resident_bytes": num("typesense_memory_resident_bytes"),
        "jemalloc_active_bytes": num("typesense_memory_active_bytes"),
        "jemalloc_mapped_bytes": num("typesense_memory_mapped_bytes"),
    })
}

fn append(out: &Option<PathBuf>, v: &Value) -> Result<()> {
    println!("{v}");
    if let Some(p) = out {
        let mut f = OpenOptions::new().create(true).append(true).open(p)?;
        writeln!(f, "{v}")?;
    }
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Endpoints { plan, key_file, server, out, only } => {
            let key = std::fs::read_to_string(&key_file)?.trim().to_string();
            let servers = server.iter().map(|s| ts_harness::endpoints::server(s, &key)).collect::<Result<Vec<_>>>()?;
            let only = only.map(|o| regex::Regex::new(&o)).transpose()?;
            ts_harness::endpoints::run(&plan, servers, &out, only.as_ref())?;
        }
        Cmd::Upstream { port } => ts_harness::endpoints::upstream(&port)?,
        Cmd::Mem { c } => {
            let client = Client::new(&c.url, &c.key_file)?;
            println!("{}", memory(&client, &c));
        }
        Cmd::Latency { c, corpus, label, out, runs, warmup, only } => {
            let client = Client::new(&c.url, &c.key_file)?;
            let reqs = load_corpus(&corpus, &["read".into()], only.as_deref())?;
            let out = Some(out);
            append(
                &out,
                &json!({"label": label, "event": "start", "requests": reqs.len(), "memory": memory(&client, &c)}),
            )?;
            let mut medians = Vec::with_capacity(reqs.len());
            for req in &reqs {
                for _ in 0..warmup {
                    client.time(req)?;
                }
                let mut ms = Vec::with_capacity(runs);
                let mut status = 0;
                for _ in 0..runs {
                    let (s, t) = client.time(req)?;
                    status = s;
                    ms.push(t);
                }
                ms.sort_by(f64::total_cmp);
                let med = percentile(&ms, 50.0);
                medians.push(med);
                append(
                    &out,
                    &json!({"label": label, "id": req.id, "status": status, "median_ms": med,
                    "min_ms": ms[0], "max_ms": ms[ms.len() - 1], "runs_ms": ms}),
                )?;
            }
            let total: f64 = medians.iter().sum();
            medians.sort_by(f64::total_cmp);
            append(
                &out,
                &json!({"label": label, "event": "summary", "requests": reqs.len(),
                "sum_of_medians_ms": total, "p50_ms": percentile(&medians, 50.0),
                "p95_ms": percentile(&medians, 95.0), "max_ms": medians.last(), "memory": memory(&client, &c)}),
            )?;
        }
        Cmd::Load { c, corpus, label, out, concurrency, seconds, only } => {
            let client = Arc::new(Client::new(&c.url, &c.key_file)?);
            let reqs = Arc::new(load_corpus(&corpus, &["read".into()], only.as_deref())?);
            let next = Arc::new(AtomicUsize::new(0));
            let stop = Arc::new(AtomicBool::new(false));
            let lat = Arc::new(Mutex::new(Vec::<f64>::new()));
            let errors = Arc::new(AtomicUsize::new(0));
            let start = Instant::now();
            let handles: Vec<_> = (0..concurrency)
                .map(|_| {
                    let (client, reqs, next, stop, lat, errors) =
                        (client.clone(), reqs.clone(), next.clone(), stop.clone(), lat.clone(), errors.clone());
                    std::thread::spawn(move || {
                        let mut mine = Vec::new();
                        while !stop.load(Ordering::Relaxed) {
                            let i = next.fetch_add(1, Ordering::Relaxed) % reqs.len();
                            match client.time(&reqs[i]) {
                                Ok((status, ms)) if status < 500 => mine.push(ms),
                                _ => {
                                    errors.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                        lat.lock().unwrap().extend(mine);
                    })
                })
                .collect();
            std::thread::sleep(Duration::from_secs(seconds));
            stop.store(true, Ordering::Relaxed);
            for h in handles {
                let _ = h.join();
            }
            let secs = start.elapsed().as_secs_f64();
            let mut l = lat.lock().unwrap().clone();
            l.sort_by(f64::total_cmp);
            append(
                &out,
                &json!({"label": label, "event": "load", "concurrency": concurrency,
                "seconds": secs, "requests": l.len(), "errors": errors.load(Ordering::Relaxed),
                "qps": l.len() as f64 / secs, "p50_ms": percentile(&l, 50.0), "p95_ms": percentile(&l, 95.0),
                "p99_ms": percentile(&l, 99.0), "memory": memory(&client, &c)}),
            )?;
        }
    }
    Ok(())
}
