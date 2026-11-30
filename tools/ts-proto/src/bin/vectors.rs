//! Memory, build time, recall and latency of the HNSW index with f32, f16 and int8 storage.
//!
//!   vectors --vectors docs.f32 --dim 384 [--queries queries.f32] --label sample --out results.jsonl
//!
//! `docs.f32`/`queries.f32` are little-endian f32, `dim` values per vector. Without `--queries`,
//! `--self-queries` evenly spaced documents are used as queries, each excluded from its own answer.
//! Ground truth is exact search over the f32 vectors.

use anyhow::{Result, bail};
use clap::Parser;
use rayon::prelude::*;
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;
use ts_vector::store::normalize;
use ts_vector::{Cand, F16Store, F32Store, Hnsw, I8Store, Params, Store, exact};

#[derive(Parser)]
struct Cli {
    #[arg(long)]
    vectors: PathBuf,
    #[arg(long, default_value_t = 384)]
    dim: usize,
    #[arg(long)]
    queries: Option<PathBuf>,
    #[arg(long, default_value_t = 1000)]
    self_queries: usize,
    #[arg(long, default_value_t = 100)]
    k: usize,
    /// ef values to measure (Typesense's default is 10, and search uses max(ef, k)).
    #[arg(long, value_delimiter = ',', default_value = "10,200")]
    ef: Vec<usize>,
    /// int8 candidates fetched per result before re-ranking with f32.
    #[arg(long, value_delimiter = ',', default_value = "2,4")]
    rerank_factor: Vec<usize>,
    #[arg(long, value_delimiter = ',', default_value = "f32,f16,i8")]
    variants: Vec<String>,
    #[arg(long, default_value_t = 0.999)]
    clip_quantile: f32,
    /// Results from another engine for the same `--queries`, as NAME=PATH (JSONL lines
    /// {"query": i, "ids": [row...], "distances": [...]}); reports its recall and how far its
    /// distances are from the exact f32 ones. Repeatable.
    #[arg(long)]
    external: Vec<String>,
    #[arg(long)]
    label: String,
    #[arg(long)]
    out: PathBuf,
}

fn read_f32(path: &PathBuf, dim: usize) -> Result<Vec<f32>> {
    let raw = std::fs::read(path)?;
    if raw.len() % (dim * 4) != 0 {
        bail!("{} is not a multiple of {} floats", path.display(), dim);
    }
    Ok(raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

struct Query {
    v: Vec<f32>,
    skip: Option<u32>,
    truth: Vec<u32>,
}

fn recall(got: &[Cand], truth: &[u32]) -> f64 {
    got.iter().filter(|c| truth.contains(&c.id)).count() as f64 / truth.len() as f64
}

fn emit(out: &PathBuf, v: serde_json::Value) -> Result<()> {
    println!("{v}");
    let mut f = OpenOptions::new().create(true).append(true).open(out)?;
    writeln!(f, "{v}")?;
    Ok(())
}

fn measure<S: Store>(cli: &Cli, name: &str, store: S, f32s: &F32Store, queries: &[Query]) -> Result<()> {
    let n = store.len();
    let t = Instant::now();
    let h = Hnsw::new(store, Params::default());
    h.build();
    let build_s = t.elapsed().as_secs_f64();
    let bytes = h.bytes();
    let store_bytes = h.store().bytes();
    emit(
        &cli.out,
        json!({"label": cli.label, "variant": name, "event": "build", "n": n, "build_s": build_s,
        "index_bytes": bytes, "store_bytes": store_bytes, "graph_bytes": bytes - store_bytes,
        "bytes_per_vector": bytes as f64 / n as f64}),
    )?;

    for &ef in &cli.ef {
        let factors: Vec<usize> =
            if name == "i8" { std::iter::once(1).chain(cli.rerank_factor.iter().copied()).collect() } else { vec![1] };
        for factor in factors {
            let t = Instant::now();
            let results: Vec<(f64, f64)> = queries
                .iter()
                .map(|q| {
                    let skip = q.skip;
                    let accept = move |id: u32| Some(id) != skip;
                    let t = Instant::now();
                    let fetch = cli.k * factor;
                    let mut got = h.search(&q.v, fetch, ef.max(fetch), &accept);
                    if factor > 1 {
                        let fq = f32s.prepare(&q.v);
                        got.iter_mut().for_each(|c| c.d = f32s.dist(&fq, c.id));
                        got.sort();
                        got.truncate(cli.k);
                    }
                    (recall(&got, &q.truth), t.elapsed().as_secs_f64() * 1000.0)
                })
                .collect();
            let wall = t.elapsed().as_secs_f64();
            let mut lat: Vec<f64> = results.iter().map(|r| r.1).collect();
            lat.sort_by(f64::total_cmp);
            let rec: f64 = results.iter().map(|r| r.0).sum::<f64>() / results.len() as f64;
            let worst = results.iter().map(|r| r.0).fold(1.0, f64::min);
            emit(
                &cli.out,
                json!({"label": cli.label, "variant": name, "event": "search", "k": cli.k, "ef": ef,
                "rerank_factor": factor, "queries": queries.len(), "recall": rec, "worst_recall": worst,
                "lat_p50_ms": lat[lat.len() / 2], "lat_p95_ms": lat[lat.len() * 95 / 100], "wall_s": wall}),
            )?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let docs = read_f32(&cli.vectors, cli.dim)?;
    let f32s = F32Store::new(cli.dim, docs.clone());
    let n = f32s.len();

    let mut queries: Vec<Query> = match &cli.queries {
        Some(p) => read_f32(p, cli.dim)?
            .chunks_exact(cli.dim)
            .map(|c| {
                let mut v = c.to_vec();
                normalize(&mut v);
                Query { v, skip: None, truth: Vec::new() }
            })
            .collect(),
        None => (0..cli.self_queries)
            .map(|i| {
                let id = (i * n / cli.self_queries) as u32;
                Query { v: f32s.vector(id).to_vec(), skip: Some(id), truth: Vec::new() }
            })
            .collect(),
    };
    let t = Instant::now();
    queries.par_iter_mut().for_each(|q| {
        let skip = q.skip;
        q.truth = exact(&f32s, &q.v, cli.k, &move |id| Some(id) != skip).iter().map(|c| c.id).collect();
    });
    emit(
        &cli.out,
        json!({"label": cli.label, "event": "truth", "n": n, "dim": cli.dim, "queries": queries.len(),
        "k": cli.k, "seconds": t.elapsed().as_secs_f64()}),
    )?;

    for ext in &cli.external {
        let Some((name, path)) = ext.split_once('=') else { bail!("--external wants NAME=PATH") };
        let mut recalls = Vec::new();
        let mut max_dist_err = 0f64;
        for line in std::fs::read_to_string(path)?.lines().filter(|l| !l.trim().is_empty()) {
            let r: serde_json::Value = serde_json::from_str(line)?;
            let qi = r["query"].as_u64().unwrap_or(0) as usize;
            let q = &queries[qi];
            let ids: Vec<u32> = r["ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_u64)
                .map(|x| x as u32)
                .collect();
            let dists: Vec<f64> =
                r["distances"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_f64).collect();
            let fq = f32s.prepare(&q.v);
            for (id, d) in ids.iter().zip(&dists) {
                max_dist_err = max_dist_err.max((f32s.dist(&fq, *id) as f64 - d).abs());
            }
            let got: Vec<Cand> = ids.iter().map(|&id| Cand { d: 0.0, id }).collect();
            recalls.push(recall(&got, &q.truth));
        }
        let worst = recalls.iter().copied().fold(1.0, f64::min);
        emit(
            &cli.out,
            json!({"label": cli.label, "variant": name, "event": "external", "k": cli.k,
            "queries": recalls.len(), "recall": recalls.iter().sum::<f64>() / recalls.len().max(1) as f64,
            "worst_recall": worst, "max_distance_error_vs_exact_f32": max_dist_err}),
        )?;
    }

    for v in &cli.variants {
        match v.as_str() {
            "f32" => measure(&cli, "f32", F32Store::new(cli.dim, docs.clone()), &f32s, &queries)?,
            "f16" => measure(&cli, "f16", F16Store::from_unit(&f32s), &f32s, &queries)?,
            "i8" => measure(&cli, "i8", I8Store::from_unit(&f32s, cli.clip_quantile), &f32s, &queries)?,
            other => bail!("unknown variant {other}"),
        }
    }
    Ok(())
}
