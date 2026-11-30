//! Record a server's responses to a request corpus, and compare two recordings.
//!
//!   ts-diff record --url URL --key-file F --corpus queries.jsonl --out golden.jsonl
//!   ts-diff diff   --corpus queries.jsonl --expected golden.jsonl --actual run.jsonl [--report diffs.jsonl]
//!   ts-diff check  --url URL --key-file F --corpus queries.jsonl --expected golden.jsonl --save run.jsonl

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use ts_harness::compare::{self, Options};
use ts_harness::{Client, Recorded, Request, load_corpus, read_jsonl};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Record(RecordArgs),
    Diff(DiffArgs),
    Check {
        #[command(flatten)]
        record: RecordArgs,
        #[command(flatten)]
        diff: DiffOpts,
        #[arg(long)]
        expected: PathBuf,
    },
}

#[derive(Args)]
struct RecordArgs {
    #[arg(long)]
    url: String,
    #[arg(long)]
    key_file: PathBuf,
    #[arg(long)]
    corpus: PathBuf,
    /// Where the recording goes (`--save` is an alias for check).
    #[arg(long, alias = "save")]
    out: PathBuf,
    /// Only these kinds (read, error, write). Repeatable; default all.
    #[arg(long)]
    kind: Vec<String>,
    /// Only ids starting with this prefix.
    #[arg(long)]
    only: Option<String>,
    /// Per-request timeout; a request that times out is recorded with status 0.
    #[arg(long, default_value_t = 120)]
    timeout_s: u64,
    /// `name=value` added to every search (GET .../search query, each multi_search search), e.g.
    /// `facet_strategy=exhaustive` to record v31's exact answer as an alternative golden. Repeatable.
    #[arg(long)]
    set_param: Vec<String>,
}

#[derive(Args)]
struct DiffArgs {
    #[arg(long)]
    corpus: PathBuf,
    #[arg(long)]
    expected: PathBuf,
    #[arg(long)]
    actual: PathBuf,
    #[command(flatten)]
    opts: DiffOpts,
}

#[derive(Args)]
struct DiffOpts {
    /// Relative tolerance for non-integer numbers; 0 means exact.
    #[arg(long, default_value_t = 0.0)]
    float_tol: f64,
    /// Absolute tolerance for non-integer numbers (generated embeddings vary run to run).
    #[arg(long, default_value_t = 0.0)]
    float_abs: f64,
    /// Ignore object key order (it is checked by default).
    #[arg(long)]
    any_key_order: bool,
    /// Extra ignore pattern, e.g. '**/text_match_info'. Repeatable.
    #[arg(long)]
    ignore: Vec<String>,
    /// Write every diff here as JSONL.
    #[arg(long)]
    report: Option<PathBuf>,
    /// How many diffs to print per request.
    #[arg(long, default_value_t = 3)]
    show: usize,
    /// Path pattern of an array whose order v31 does not fix (e.g. `**/document/sources`, join
    /// includes ordered by an unstable sort): compared as a set, reported as an intentional deviation.
    #[arg(long)]
    unordered: Vec<String>,
    /// A second v31 recording (made with `record --set-param`, e.g. `facet_strategy=exhaustive`). An
    /// entry that differs from `--expected` but matches this one counts as an intentional deviation.
    #[arg(long)]
    expected_alt: Option<PathBuf>,
    /// Why `--expected-alt` is the right answer (printed on each such entry).
    #[arg(long, default_value = "matches v31 with the --set-param override")]
    alt_reason: String,
    /// Report v31's non-deterministic answers (`.ref` order, facet cut ties) as diffs too, instead of
    /// counting them as intentional deviations.
    #[arg(long)]
    strict_v31: bool,
}

/// Adds each `name=value` of `set_param` to every search of `req`.
fn apply_set_params(req: &mut Request, set_param: &[String]) -> Result<()> {
    for kv in set_param {
        let Some((k, v)) = kv.split_once('=') else { bail!("--set-param wants name=value, got {kv}") };
        let v = serde_json::Value::from(v);
        if req.method == "GET" && req.path.trim_end_matches('/').ends_with("/search") {
            req.query.insert(k.to_string(), v.clone());
        }
        if req.path.trim_end_matches('/') == "/multi_search"
            && let Some(searches) = req.body.as_mut().and_then(|b| b.get_mut("searches")).and_then(|s| s.as_array_mut())
        {
            for s in searches.iter_mut().filter_map(|s| s.as_object_mut()) {
                s.insert(k.to_string(), v.clone());
            }
        }
    }
    Ok(())
}

fn record(a: &RecordArgs) -> Result<Vec<Recorded>> {
    let client = Client::with_timeout(&a.url, &a.key_file, std::time::Duration::from_secs(a.timeout_s))?;
    let mut corpus = load_corpus(&a.corpus, &a.kind, a.only.as_deref())?;
    for req in &mut corpus {
        apply_set_params(req, &a.set_param)?;
    }
    let mut out = BufWriter::new(File::create(&a.out)?);
    let mut all = Vec::with_capacity(corpus.len());
    for (i, req) in corpus.iter().enumerate() {
        let r = client.send_or_record_error(req);
        if r.status == 0 {
            eprintln!("no response: {} {} ({}): {}", req.method, req.path, req.id, r.body);
        }
        writeln!(out, "{}", serde_json::to_string(&r)?)?;
        out.flush()?;
        if (i + 1) % 50 == 0 {
            eprintln!("recorded {}/{}", i + 1, corpus.len());
        }
        all.push(r);
    }
    out.flush()?;
    eprintln!("recorded {} responses to {}", all.len(), a.out.display());
    Ok(all)
}

fn diff(corpus: &[Request], expected: Vec<Recorded>, actual: Vec<Recorded>, o: &DiffOpts) -> Result<bool> {
    let opts = Options {
        float_tol: o.float_tol,
        float_abs: o.float_abs,
        check_key_order: !o.any_key_order,
        ignore: o.ignore.clone(),
        unordered: o.unordered.clone(),
    };
    let alt: HashMap<String, Recorded> = match &o.expected_alt {
        Some(p) => read_jsonl::<Recorded>(p)?.into_iter().map(|r| (r.id.clone(), r)).collect(),
        None => HashMap::new(),
    };
    let exp: HashMap<String, Recorded> = expected.into_iter().map(|r| (r.id.clone(), r)).collect();
    let act: HashMap<String, Recorded> = actual.into_iter().map(|r| (r.id.clone(), r)).collect();
    let mut report = match &o.report {
        Some(p) => Some(BufWriter::new(File::create(p)?)),
        None => None,
    };
    // kind -> (total, identical, missing on one side, differing)
    let mut stats: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut by_diff_kind: BTreeMap<&'static str, usize> = BTreeMap::new();
    for req in corpus {
        if !exp.contains_key(&req.id) && !act.contains_key(&req.id) {
            continue;
        }
        let s = stats.entry(req.kind.clone()).or_default();
        s[0] += 1;
        let (Some(e), Some(a)) = (exp.get(&req.id), act.get(&req.id)) else {
            s[2] += 1;
            println!("MISSING  {}", req.id);
            continue;
        };
        let (diffs, deviations) = if o.strict_v31 {
            (compare::compare(req, e, a, &opts), Vec::new())
        } else {
            compare::compare_with_deviations(req, e, a, &opts)
        };
        if diffs.is_empty() {
            s[1] += 1;
            if !deviations.is_empty() {
                println!("DEVIATE  {}  (intentional: {})", req.id, deviations.join(", "));
                *by_diff_kind.entry("intentional_deviation").or_default() += 1;
            }
            continue;
        }
        if !o.strict_v31
            && let Some(alt_e) = alt.get(&req.id)
            && compare::compare_with_deviations(req, alt_e, a, &opts).0.is_empty()
        {
            s[1] += 1;
            println!("DEVIATE  {}  (intentional: {})", req.id, o.alt_reason);
            *by_diff_kind.entry("intentional_deviation").or_default() += 1;
            continue;
        }
        if let Some(bug) = &req.known_v31_bug {
            println!("KNOWNBUG {}  ({} diffs): {}", req.id, diffs.len(), bug);
            *by_diff_kind.entry("known_v31_bug").or_default() += 1;
            continue;
        }
        s[3] += 1;
        for d in &diffs {
            *by_diff_kind.entry(d.kind).or_default() += 1;
        }
        println!("DIFF     {}  ({}; {} diffs)", req.id, req.source, diffs.len());
        for d in diffs.iter().take(o.show) {
            println!("         {} {}: expected {} actual {}", d.kind, d.path, d.expected, d.actual);
        }
        if let Some(w) = report.as_mut() {
            for d in &diffs {
                writeln!(w, "{}", serde_json::json!({"id": req.id, "source": req.source, "diff": d}))?;
            }
        }
    }
    if let Some(mut w) = report {
        w.flush()?;
    }
    println!();
    println!("{:<8} {:>7} {:>9} {:>8} {:>9}", "kind", "total", "identical", "missing", "differing");
    let mut clean = true;
    for (k, s) in &stats {
        println!("{:<8} {:>7} {:>9} {:>8} {:>9}", k, s[0], s[1], s[2], s[3]);
        clean &= s[2] == 0 && s[3] == 0;
    }
    if !by_diff_kind.is_empty() {
        println!("diffs by kind: {by_diff_kind:?}");
    }
    Ok(clean)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let clean = match cli.cmd {
        Cmd::Record(a) => {
            record(&a)?;
            true
        }
        Cmd::Diff(d) => {
            let corpus = load_corpus(&d.corpus, &[], None)?;
            diff(&corpus, read_jsonl(&d.expected)?, read_jsonl(&d.actual)?, &d.opts)?
        }
        Cmd::Check { record: r, diff: o, expected } => {
            let corpus = load_corpus(&r.corpus, &r.kind, r.only.as_deref())?;
            let actual = record(&r)?;
            diff(&corpus, read_jsonl(&expected)?, actual, &o)?
        }
    };
    if !clean {
        bail!("responses differ");
    }
    Ok(())
}
