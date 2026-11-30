//! Every API endpoint on two servers (v31 and Rust, native processes on this machine): wall time, server CPU and
//! server memory per request, from a plan the API sweep's `bench_endpoints.py` writes (`plan` mode), so a machine
//! without Python runs it.
//!
//! - CPU: the server process's threads' run time (`/proc/<pid>/task/*/schedstat`, ns) around each case, after the
//!   server has gone quiet again (work it does after answering counts), less its idle rate over that time; a thread
//!   that ended meanwhile is seen in the process's own ticks (`/proc/<pid>/stat`, 10 ms), used when they say more;
//! - memory: `VmRSS` before and after, and `VmHWM` reset before the case (`clear_refs` 5): the peak above the
//!   starting RSS is what the case needed, the RSS after it what stayed.
//!
//! The plan (`plan.json` and its body files) is a list of steps: `setup` (requests sent to each server once) and
//! `case` (a request shape: per round, the requests of a batch, and optionally the setup requests before each
//! one, which then is measured on its own). A setup request can capture a field of its JSON answer (`cap`), which
//! `${cap}` in a later path stands for (per server).

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// One request of the plan.
struct Req {
    method: String,
    path: String,
    body: Option<String>,
    headers: Vec<(String, String)>,
    capture: Option<String>,
}

impl Req {
    fn parse(v: &Value) -> Req {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        Req {
            method: s("m").unwrap_or_else(|| "GET".into()),
            path: s("p").unwrap_or_default(),
            body: s("b"),
            headers: v.get("h").and_then(Value::as_object).map_or_else(Vec::new, |h| {
                h.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect()
            }),
            capture: s("cap"),
        }
    }
}

pub struct Server {
    pub label: String,
    base: String,
    pid: u32,
    key: String,
    agent: ureq::Agent,
    idle_ns_per_s: f64,
    vars: HashMap<String, String>,
}

/// `<label>=<host>:<port>:<pid>`.
pub fn server(spec: &str, key: &str) -> Result<Server> {
    let (label, rest) = spec.split_once('=').context("server spec is label=host:port:pid")?;
    let (addr, pid) = rest.rsplit_once(':').context("server spec is label=host:port:pid")?;
    let pid: u32 = pid.parse()?;
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm"))?;
    if !comm.contains("typesense") {
        bail!("{label}: pid {pid} is {comm}");
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(3600)))
        .max_idle_connections_per_host(4)
        .build()
        .into();
    Ok(Server {
        label: label.into(),
        base: format!("http://{addr}"),
        pid,
        key: key.into(),
        agent,
        idle_ns_per_s: 0.0,
        vars: HashMap::new(),
    })
}

impl Server {
    /// The run time of the process's live threads (ns), and the process's own CPU ticks (ns, every thread ever).
    fn cpu_ns(&self) -> (u64, u64) {
        let mut live = 0u64;
        if let Ok(dir) = std::fs::read_dir(format!("/proc/{}/task", self.pid)) {
            for t in dir.flatten() {
                if let Ok(s) = std::fs::read_to_string(t.path().join("schedstat"))
                    && let Some(ns) = s.split_whitespace().next().and_then(|v| v.parse::<u64>().ok())
                {
                    live += ns;
                }
            }
        }
        let ticks = std::fs::read_to_string(format!("/proc/{}/stat", self.pid)).ok().map_or(0, |s| {
            // Fields after the `)` of the command name: utime and stime are the 12th and 13th.
            let rest = s.rsplit_once(')').map_or("", |(_, r)| r);
            let f: Vec<&str> = rest.split_whitespace().collect();
            f.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
                + f.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
        });
        (live, ticks * 10_000_000)
    }

    /// CPU ns between two `cpu_ns` readings: the threads' time, or the ticks when a thread that ended took more
    /// than two ticks the live threads do not show.
    fn cpu_delta(a: (u64, u64), b: (u64, u64)) -> f64 {
        let live = b.0.saturating_sub(a.0) as f64;
        let ticks = b.1.saturating_sub(a.1) as f64;
        if ticks - live > 20_000_000.0 { ticks } else { live }
    }

    fn mem_kb(&self) -> (u64, u64) {
        let s = std::fs::read_to_string(format!("/proc/{}/status", self.pid)).unwrap_or_default();
        let kb = |k: &str| {
            s.lines()
                .find(|l| l.starts_with(k))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                .unwrap_or(0)
        };
        (kb("VmRSS:"), kb("VmHWM:"))
    }

    fn reset_peak(&self) {
        let _ = std::fs::write(format!("/proc/{}/clear_refs", self.pid), "5");
    }

    /// Waits until the server uses no more than its idle rate (+0.2 ms) over 100 ms (5 s at most).
    fn settle(&self) -> (u64, u64) {
        let end = Instant::now() + Duration::from_secs(5);
        let mut last = self.cpu_ns();
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
            let now = self.cpu_ns();
            if Self::cpu_delta(last, now) <= self.idle_ns_per_s * 0.1 + 200_000.0 {
                return now;
            }
            last = now;
        }
        self.cpu_ns()
    }

    fn send(&mut self, r: &Req, bodies: &mut Bodies) -> Result<(f64, u16, Vec<u8>)> {
        let mut path = r.path.clone();
        for (k, v) in &self.vars {
            path = path.replace(&format!("${{{k}}}"), v);
        }
        let url = format!("{}{}", self.base, path);
        let body = match &r.body {
            Some(b) => Some(bodies.get(b)?),
            None => None,
        };
        let start = Instant::now();
        let resp = match r.method.as_str() {
            "GET" | "DELETE" => {
                let mut b = if r.method == "GET" { self.agent.get(&url) } else { self.agent.delete(&url) };
                b = b.header("X-TYPESENSE-API-KEY", &self.key);
                for (k, v) in &r.headers {
                    b = b.header(k, v);
                }
                b.call()
            }
            m => {
                let mut b = match m {
                    "POST" => self.agent.post(&url),
                    "PUT" => self.agent.put(&url),
                    _ => self.agent.patch(&url),
                };
                b = b.header("X-TYPESENSE-API-KEY", &self.key);
                if !r.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
                    b = b.header("Content-Type", "application/json");
                }
                for (k, v) in &r.headers {
                    b = b.header(k, v);
                }
                b.send(body.as_ref().map_or(&[][..], |b| b.as_slice()))
            }
        };
        let mut resp = resp.with_context(|| format!("{} {path}", r.method))?;
        let status = resp.status().as_u16();
        let text = resp.body_mut().with_config().limit(u64::MAX).read_to_vec()?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        if let Some(field) = &r.capture
            && let Ok(v) = serde_json::from_slice::<Value>(&text)
            && let Some(x) = v.get(field)
        {
            self.vars.insert("cap".into(), x.as_str().map_or_else(|| x.to_string(), str::to_string));
        }
        Ok((ms, status, text))
    }
}

/// The plan's body files, read once.
struct Bodies {
    dir: PathBuf,
    cache: HashMap<String, std::rc::Rc<Vec<u8>>>,
}

impl Bodies {
    fn get(&mut self, name: &str) -> Result<std::rc::Rc<Vec<u8>>> {
        if let Some(b) = self.cache.get(name) {
            return Ok(b.clone());
        }
        let b = std::rc::Rc::new(std::fs::read(self.dir.join(name)).with_context(|| format!("body {name}"))?);
        self.cache.insert(name.into(), b.clone());
        Ok(b)
    }
}

struct Batch {
    times: Vec<f64>,
    cpu_ns: f64,
    peak_kb: f64,
    kept_kb: f64,
}

fn expected(case: &Value, status: u16) -> bool {
    match case.get("expect").and_then(Value::as_array) {
        Some(codes) => codes.iter().any(|c| c.as_u64() == Some(u64::from(status))),
        None => case.get("expect").and_then(Value::as_str) == Some("any") || status < 300,
    }
}

fn run_batch(
    s: &mut Server,
    case: &Value,
    reqs: &[Value],
    setups: Option<&Vec<Value>>,
    bodies: &mut Bodies,
) -> Result<Batch> {
    let mut times = Vec::with_capacity(reqs.len());
    let (rss0, _) = s.mem_kb();
    s.reset_peak();
    let mut peak = rss0;
    let mut cpu = 0.0;
    let check = |status: u16, text: &[u8]| -> Result<()> {
        if !expected(case, status) {
            bail!(
                "{}: {status} {}",
                case["name"].as_str().unwrap_or(""),
                String::from_utf8_lossy(&text[..text.len().min(300)])
            );
        }
        Ok(())
    };
    match setups {
        None => {
            let c0 = s.cpu_ns();
            let t0 = Instant::now();
            for r in reqs {
                let (ms, status, text) = s.send(&Req::parse(r), bodies)?;
                check(status, &text)?;
                times.push(ms);
            }
            let c1 = s.settle();
            cpu = Server::cpu_delta(c0, c1) - s.idle_ns_per_s * t0.elapsed().as_secs_f64();
            peak = s.mem_kb().1;
        }
        Some(setups) => {
            for (r, setup) in reqs.iter().zip(setups) {
                for q in setup.as_array().into_iter().flatten() {
                    s.send(&Req::parse(q), bodies)?;
                }
                s.settle();
                let (r0, _) = s.mem_kb();
                s.reset_peak();
                let c0 = s.cpu_ns();
                let t0 = Instant::now();
                let (ms, status, text) = s.send(&Req::parse(r), bodies)?;
                check(status, &text)?;
                let c1 = s.settle();
                cpu += Server::cpu_delta(c0, c1) - s.idle_ns_per_s * t0.elapsed().as_secs_f64();
                times.push(ms);
                peak = peak.max(rss0 + s.mem_kb().1.saturating_sub(r0));
            }
        }
    }
    let n = reqs.len().max(1) as f64;
    let rss1 = s.mem_kb().0;
    Ok(Batch {
        times,
        cpu_ns: (cpu / n).max(0.0),
        peak_kb: peak as f64 - rss0 as f64,
        kept_kb: rss1 as f64 - rss0 as f64,
    })
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

/// Runs the plan in `dir` (`plan.json`) on `servers`; the results (as `bench_endpoints.py` writes them) to `out`.
pub fn run(dir: &Path, mut servers: Vec<Server>, out: &Path, only: Option<&regex::Regex>) -> Result<()> {
    let plan: Value = serde_json::from_slice(&std::fs::read(dir.join("plan.json"))?)?;
    let mut bodies = Bodies { dir: dir.to_path_buf(), cache: HashMap::new() };
    for s in &mut servers {
        let c0 = s.cpu_ns();
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_secs(5));
        s.idle_ns_per_s = Server::cpu_delta(c0, s.cpu_ns()) / t0.elapsed().as_secs_f64();
        println!("== {}: idle CPU {:.2} ms/s, RSS {} MB", s.label, s.idle_ns_per_s / 1e6, s.mem_kb().0 / 1024);
    }
    let mut results: Vec<Value> = Vec::new();
    for step in plan["steps"].as_array().context("steps")? {
        if step["kind"] == "setup" {
            for s in &mut servers {
                for r in step["requests"].as_array().into_iter().flatten() {
                    s.send(&Req::parse(r), &mut bodies)?;
                }
            }
            continue;
        }
        let name = step["name"].as_str().unwrap_or_default();
        if only.is_some_and(|re| !re.is_match(name)) {
            continue;
        }
        let rounds = step["rounds"].as_array().context("rounds")?;
        let mut per: HashMap<String, Vec<Batch>> = HashMap::new();
        let mut error = None;
        // Two unmeasured requests first (connections, caches), as the Python runner does for reads.
        if step.get("warmup").and_then(Value::as_bool).unwrap_or(false) {
            for s in &mut servers {
                for r in rounds[0].as_array().into_iter().flatten().take(2) {
                    s.send(&Req::parse(r), &mut bodies)?;
                }
            }
        }
        'rounds: for (i, round) in rounds.iter().enumerate() {
            let reqs = round.as_array().context("round")?;
            let setups = step.get("setups").and_then(|s| s.get(i)).and_then(Value::as_array);
            let order: Vec<usize> =
                if i % 2 == 0 { (0..servers.len()).collect() } else { (0..servers.len()).rev().collect() };
            for k in order {
                match run_batch(&mut servers[k], step, reqs, setups, &mut bodies) {
                    Ok(b) => per.entry(servers[k].label.clone()).or_default().push(b),
                    Err(e) => {
                        error = Some(format!("{} on {}", e, servers[k].label));
                        break 'rounds;
                    }
                }
            }
        }
        if let Some(e) = error {
            println!("!! {e}");
            results.push(json!({"name": name, "group": step["group"], "route": step["route"], "error": e}));
            continue;
        }
        let mut row = json!({"name": name, "group": step["group"], "route": step["route"], "reps": rounds[0].as_array().map_or(0, Vec::len)});
        for (label, mut batches) in per {
            let ms = batches.iter_mut().map(|b| median(&mut b.times)).fold(f64::INFINITY, f64::min);
            let cpu = batches.iter().map(|b| b.cpu_ns).fold(f64::INFINITY, f64::min) / 1e6;
            let mut peaks: Vec<f64> = batches.iter().map(|b| b.peak_kb / 1024.0).collect();
            let mut kept: Vec<f64> = batches.iter().map(|b| b.kept_kb / 1024.0).collect();
            row[label] = json!({"ms": ms, "cpu_ms": cpu, "peak_mb": median(&mut peaks), "kept_mb": median(&mut kept)});
        }
        let (a, b) = (&row["v31"], &row["rust"]);
        let f = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
        println!(
            "{:58} ms {:8.2} {:8.2} ({:5.2}x)  cpu {:8.2} {:8.2}  peak MB {:7.1} {:7.1}",
            name.chars().take(58).collect::<String>(),
            f(a, "ms"),
            f(b, "ms"),
            f(b, "ms") / f(a, "ms").max(1e-9),
            f(a, "cpu_ms"),
            f(b, "cpu_ms"),
            f(a, "peak_mb"),
            f(b, "peak_mb")
        );
        results.push(row);
        std::fs::write(out, serde_json::to_vec_pretty(&results)?)?;
    }
    std::fs::write(out, serde_json::to_vec_pretty(&results)?)?;
    let ok: Vec<&Value> = results.iter().filter(|r| r.get("error").is_none()).collect();
    println!("\n{} cases, {} errors", results.len(), results.len() - ok.len());
    for k in ["ms", "cpu_ms"] {
        let sum = |l: &str| ok.iter().map(|r| r[l][k].as_f64().unwrap_or(0.0)).sum::<f64>();
        println!(
            "sum of {k}: v31 {:.1}, rust {:.1} ({:.2}x)",
            sum("v31"),
            sum("rust"),
            sum("rust") / sum("v31").max(1e-9)
        );
    }
    Ok(())
}

/// Fixed answers for the endpoints that call out (the API sweep's `llm_upstream.py` and `proxy_upstream.py`, for a
/// machine without Python): an OpenAI-style chat completion (`Hello!` to a model's validation call, else a search's
/// params as JSON; streamed when asked), vLLM's model list, and the proxy's `/ok`, `/echo`, `/text`, `/sse`.
pub fn upstream(ports: &[u16]) -> Result<()> {
    let handles: Vec<_> = ports
        .iter()
        .map(|&port| {
            let listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
            Ok(std::thread::spawn(move || {
                for conn in listener.incoming().flatten() {
                    std::thread::spawn(move || {
                        let _ = serve(conn);
                    });
                }
            }))
        })
        .collect::<Result<_>>()?;
    for h in handles {
        let _ = h.join();
    }
    Ok(())
}

fn serve(conn: std::net::TcpStream) -> Result<()> {
    use std::io::{BufRead, BufReader, Read, Write};
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut out = conn;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("").to_string();
        let mut len = 0usize;
        loop {
            let mut h = String::new();
            reader.read_line(&mut h)?;
            if h.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                len = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; len];
        reader.read_exact(&mut body)?;
        let text = String::from_utf8_lossy(&body);
        let (ctype, payload) = if path.ends_with("/v1/models") {
            ("application/json", r#"{"data": [{"id": "qwen"}]}"#.to_string())
        } else if path == "/ok" {
            ("application/json", r#"{"ok": true}"#.to_string())
        } else if path == "/text" {
            ("text/plain", "plain text".to_string())
        } else if path == "/echo" {
            ("application/json", json!({"method": method, "path": path, "body": text}).to_string())
        } else if path == "/sse" {
            ("text/event-stream", "data: {\"n\": 1}\n\ndata: {\"n\": 2}\n\n".to_string())
        } else {
            let content =
                if text.contains("hello") { "Hello!".to_string() } else { r#"{"q": "hospital"}"#.to_string() };
            if text.contains("\"stream\":true") || text.contains("\"stream\": true") {
                let chunk = json!({"choices": [{"delta": {"content": content}}]});
                ("text/event-stream", format!("data: {chunk}\n\ndata: [DONE]\n\n"))
            } else {
                (
                    "application/json",
                    json!({"choices": [{"message": {"role": "assistant", "content": content}}]}).to_string(),
                )
            }
        };
        write!(out, "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n\r\n{payload}", payload.len())?;
        out.flush()?;
    }
}
