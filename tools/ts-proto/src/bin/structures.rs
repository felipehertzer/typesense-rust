//! Bytes of the planned segment structures for every indexed non-vector field of a sample, built
//! from the real documents as one immutable segment:
//! - text: FST term dictionary + doc ids (delta, 128-blocks bit-packed, skip entry per block),
//!   term frequencies and positions (bit-packed); a term in one doc at one position is inlined in the FST;
//! - facets: value dictionary + per-doc value ordinals (bit-packed, CSR for arrays) + a roaring bitmap per value;
//! - numeric sort/range/filter: bit-packed column (value - min) + min/max per 128-doc block.
//!
//! Reference fields reuse their facet structures (the forward column holds the referenced seq id).
//!
//!   structures --sample sample.jsonl.gz --schema schema.json --label sample --out results.jsonl

use anyhow::Result;
use bitpacking::{BitPacker, BitPacker4x};
use clap::Parser;
use flate2::read::GzDecoder;
use roaring::RoaringBitmap;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

#[derive(Parser)]
struct Cli {
    #[arg(long)]
    sample: PathBuf,
    #[arg(long)]
    schema: PathBuf,
    #[arg(long, default_value_t = 0)]
    limit: usize,
    /// Documents to scale the totals to.
    #[arg(long, default_value_t = 7_715_467)]
    prod_docs: u64,
    #[arg(long)]
    label: String,
    #[arg(long)]
    out: PathBuf,
}

/// Typesense's default tokenizer (no locale): split on whitespace, drop non-alphanumeric ASCII
/// inside a word ("U.S." -> "us", "Garden-LTD" -> "gardenltd"), lowercase.
fn tokenize(s: &str, out: &mut Vec<String>) {
    for w in s.split_whitespace() {
        let t: String =
            w.chars().filter(|c| !c.is_ascii() || c.is_ascii_alphanumeric()).flat_map(char::to_lowercase).collect();
        if !t.is_empty() {
            out.push(t);
        }
    }
}

/// Field values with nested paths resolved; an explicit dotted key wins, as in Typesense.
fn values<'a>(doc: &'a Value, path: &str, out: &mut Vec<&'a Value>) {
    out.clear();
    if let Some(v) = doc.get(path) {
        push_flat(v, out);
        return;
    }
    let mut cur: Vec<&Value> = vec![doc];
    for part in path.split('.') {
        let mut next = Vec::new();
        for c in cur {
            match c {
                Value::Array(a) => a.iter().filter_map(|x| x.get(part)).for_each(|x| next.push(x)),
                _ => {
                    if let Some(x) = c.get(part) {
                        next.push(x);
                    }
                }
            }
        }
        cur = next;
    }
    for v in cur {
        push_flat(v, out);
    }
}

fn push_flat<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| push_flat(x, out)),
        Value::Null => {}
        x => out.push(x),
    }
}

fn vint_len(v: u32) -> usize {
    (32 - v.leading_zeros() as usize).div_ceil(7).max(1)
}

fn bits_for(max: u64) -> usize {
    (64 - max.leading_zeros() as usize).max(1)
}

/// Sorted ids: 128-blocks bit-packed on deltas (1 header byte + skip entry of 8 bytes), tail as vints.
fn sorted_bytes(bp: BitPacker4x, vals: &[u32]) -> usize {
    let mut bytes = 0;
    let mut prev = 0u32;
    for chunk in vals.chunks(BitPacker4x::BLOCK_LEN) {
        if chunk.len() == BitPacker4x::BLOCK_LEN {
            bytes += 1 + bp.num_bits_sorted(prev, chunk) as usize * 16 + 8;
        } else {
            bytes += chunk
                .iter()
                .scan(prev, |p, &v| {
                    let d = v - *p;
                    *p = v;
                    Some(vint_len(d))
                })
                .sum::<usize>();
        }
        prev = *chunk.last().unwrap();
    }
    bytes
}

fn unsorted_bytes(bp: BitPacker4x, vals: &[u32]) -> usize {
    vals.chunks(BitPacker4x::BLOCK_LEN)
        .map(|c| {
            if c.len() == BitPacker4x::BLOCK_LEN {
                1 + bp.num_bits(c) as usize * 16
            } else {
                c.iter().map(|&v| vint_len(v)).sum()
            }
        })
        .sum()
}

#[derive(Default)]
struct Term {
    docs: Vec<u32>,
    tfs: Vec<u32>,
    pos_deltas: Vec<u32>,
}

#[derive(Default)]
struct TextField {
    terms: HashMap<String, Term>,
    docs_with_field: u64,
    tokens: u64,
}

impl TextField {
    fn add(&mut self, doc: u32, elements: &[&Value], buf: &mut Vec<String>) {
        let mut per_term: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        let mut toks: Vec<String> = Vec::new();
        let mut pos_of: Vec<u32> = Vec::new();
        let mut pos = 0u32;
        for e in elements {
            if let Some(s) = e.as_str() {
                buf.clear();
                tokenize(s, buf);
                for t in buf.drain(..) {
                    toks.push(t);
                    pos_of.push(pos);
                    pos += 1;
                }
                pos += 1; // gap between array elements
            }
        }
        if toks.is_empty() {
            return;
        }
        self.docs_with_field += 1;
        self.tokens += toks.len() as u64;
        for (t, p) in toks.iter().zip(&pos_of) {
            per_term.entry(t.as_str()).or_default().push(*p);
        }
        for (t, ps) in per_term {
            let e = self.terms.entry(t.to_string()).or_default();
            e.docs.push(doc);
            e.tfs.push(ps.len() as u32);
            let mut prev = 0;
            for p in ps {
                e.pos_deltas.push(p - prev);
                prev = p;
            }
        }
    }

    fn sizes(&self, bp: BitPacker4x) -> Result<Value> {
        let mut terms: Vec<(&String, &Term)> = self.terms.iter().collect();
        terms.sort_by(|a, b| a.0.cmp(b.0));
        let (mut ids, mut tfs, mut pos, mut inlined) = (0usize, 0usize, 0usize, 0usize);
        let mut builder = fst::MapBuilder::memory();
        let mut offset = 0u64;
        for (t, term) in &terms {
            if term.docs.len() == 1 && term.tfs[0] == 1 {
                inlined += 1;
                builder.insert(t.as_bytes(), 1u64 << 63)?;
                continue;
            }
            let (a, b, c) =
                (sorted_bytes(bp, &term.docs), unsorted_bytes(bp, &term.tfs), unsorted_bytes(bp, &term.pos_deltas));
            builder.insert(t.as_bytes(), offset)?;
            offset += (a + b + c) as u64;
            ids += a;
            tfs += b;
            pos += c;
        }
        let dict = builder.into_inner()?.len();
        Ok(json!({"docs": self.docs_with_field, "tokens": self.tokens, "terms": terms.len(), "inlined_terms": inlined,
            "dict_bytes": dict, "doc_id_bytes": ids, "tf_bytes": tfs, "position_bytes": pos,
            "total_bytes": dict + ids + tfs + pos}))
    }
}

#[derive(Default)]
struct FacetField {
    /// value -> docs having it
    postings: HashMap<String, RoaringBitmap>,
    /// per doc, its value strings (ordinals assigned after the dictionary is sorted)
    per_doc: Vec<Vec<String>>,
}

impl FacetField {
    fn sizes(&self, n: usize) -> Result<Value> {
        let mut vals: Vec<&String> = self.postings.keys().collect();
        vals.sort();
        let mut b = fst::SetBuilder::memory();
        for v in &vals {
            b.insert(v.as_bytes())?;
        }
        let dict = b.into_inner()?.len();
        let multi = self.per_doc.iter().any(|v| v.len() > 1);
        let total_vals: usize = self.per_doc.iter().map(Vec::len).sum();
        let vbits = bits_for(vals.len() as u64);
        let forward = if multi {
            ((n + 1) * bits_for(total_vals as u64)).div_ceil(8) + (total_vals * vbits).div_ceil(8)
        } else {
            (n * vbits).div_ceil(8)
        };
        let bitmaps: usize = self.postings.values().map(roaring::RoaringBitmap::serialized_size).sum();
        Ok(json!({"distinct": vals.len(), "multi": multi, "values": total_vals, "dict_bytes": dict,
            "forward_bytes": forward, "bitmap_bytes": bitmaps, "total_bytes": dict + forward + bitmaps}))
    }
}

fn numeric_column_bytes(vals: &[Option<i64>]) -> Value {
    let present: Vec<i64> = vals.iter().flatten().copied().collect();
    if present.is_empty() {
        return json!({"total_bytes": 0});
    }
    let (min, max) = (*present.iter().min().unwrap(), *present.iter().max().unwrap());
    let bits = bits_for((max - min) as u64 + 1);
    let column = (vals.len() * bits).div_ceil(8);
    let missing = if present.len() < vals.len() {
        let mut r = RoaringBitmap::new();
        vals.iter().enumerate().filter(|(_, v)| v.is_none()).for_each(|(i, _)| {
            r.insert(i as u32);
        });
        r.serialized_size()
    } else {
        0
    };
    let blocks = vals.len().div_ceil(128) * 16;
    let mut tight = 0usize;
    for c in vals.chunks(128) {
        let p: Vec<i64> = c.iter().flatten().copied().collect();
        if let (Some(a), Some(b)) = (p.iter().min(), p.iter().max())
            && (b - a) < (max - min) / 100
        {
            tight += 1;
        }
    }
    json!({"bits": bits, "column_bytes": column, "missing_bytes": missing, "block_index_bytes": blocks,
        "blocks": vals.len().div_ceil(128), "blocks_spanning_under_1pct": tight,
        "total_bytes": column + missing + blocks})
}

fn emit(out: &PathBuf, v: Value) -> Result<()> {
    println!("{v}");
    let mut f = OpenOptions::new().create(true).append(true).open(out)?;
    writeln!(f, "{v}")?;
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let schema: Value = serde_json::from_reader(File::open(&cli.schema)?)?;
    let fields = schema["fields"].as_array().cloned().unwrap_or_default();
    let indexed = |f: &Value| f.get("index").and_then(Value::as_bool).unwrap_or(true);
    let flag = |f: &Value, k: &str| f.get(k).and_then(Value::as_bool).unwrap_or(false);
    let name = |f: &Value| f["name"].as_str().unwrap_or("").to_string();
    let ty = |f: &Value| f["type"].as_str().unwrap_or("").to_string();

    let text_fields: Vec<String> =
        fields.iter().filter(|f| indexed(f) && (ty(f) == "string" || ty(f) == "string[]")).map(name).collect();
    let facet_fields: Vec<String> = fields.iter().filter(|f| indexed(f) && flag(f, "facet")).map(name).collect();
    let numeric_fields: Vec<String> = fields
        .iter()
        .filter(|f| indexed(f) && (ty(f) == "int64" || ty(f) == "int32") && !flag(f, "facet"))
        .map(name)
        .collect();
    // single-valued numeric facets also need the sortable column when sort is on
    let numeric_sort_facets: Vec<String> = fields
        .iter()
        .filter(|f| indexed(f) && (ty(f) == "int64" || ty(f) == "int32") && flag(f, "facet") && flag(f, "sort"))
        .map(name)
        .collect();

    let mut texts: BTreeMap<String, TextField> =
        text_fields.iter().map(|f| (f.clone(), TextField::default())).collect();
    let mut facets: BTreeMap<String, FacetField> =
        facet_fields.iter().map(|f| (f.clone(), FacetField::default())).collect();
    let mut nums: BTreeMap<String, Vec<Option<i64>>> =
        numeric_fields.iter().chain(&numeric_sort_facets).map(|f| (f.clone(), Vec::new())).collect();

    let reader = BufReader::new(GzDecoder::new(File::open(&cli.sample)?));
    let mut n = 0usize;
    let mut tbuf: Vec<String> = Vec::new();
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if cli.limit > 0 && n >= cli.limit {
            break;
        }
        let doc: Value = serde_json::from_str(&line)?;
        let mut vbuf: Vec<&Value> = Vec::new();
        let id = n as u32;
        for (f, t) in &mut texts {
            values(&doc, f, &mut vbuf);
            t.add(id, &vbuf, &mut tbuf);
        }
        for (f, fa) in &mut facets {
            values(&doc, f, &mut vbuf);
            let vs: Vec<String> =
                vbuf.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).collect();
            for v in &vs {
                fa.postings.entry(v.clone()).or_default().insert(id);
            }
            fa.per_doc.push(vs);
        }
        for (f, col) in &mut nums {
            values(&doc, f, &mut vbuf);
            col.push(vbuf.first().and_then(|v| v.as_i64()));
        }
        n += 1;
        if n.is_multiple_of(50_000) {
            eprintln!("{n} docs");
        }
    }

    let bp = BitPacker4x::new();
    let scale = cli.prod_docs as f64 / n as f64;
    let gib = |b: u64| b as f64 * scale / (1u64 << 30) as f64;
    let mut totals: BTreeMap<&str, u64> = BTreeMap::new();
    for (f, t) in &texts {
        let s = t.sizes(bp)?;
        *totals.entry("text").or_default() += s["total_bytes"].as_u64().unwrap();
        emit(
            &cli.out,
            json!({"label": cli.label, "part": "text", "field": f, "sizes": s, "prod_gib": gib(s["total_bytes"].as_u64().unwrap())}),
        )?;
    }
    for (f, fa) in &facets {
        let s = fa.sizes(n)?;
        *totals.entry("facet").or_default() += s["total_bytes"].as_u64().unwrap();
        emit(
            &cli.out,
            json!({"label": cli.label, "part": "facet", "field": f, "sizes": s, "prod_gib": gib(s["total_bytes"].as_u64().unwrap())}),
        )?;
    }
    for (f, col) in &nums {
        let s = numeric_column_bytes(col);
        *totals.entry("numeric").or_default() += s["total_bytes"].as_u64().unwrap();
        emit(
            &cli.out,
            json!({"label": cli.label, "part": "numeric", "field": f, "sizes": s, "prod_gib": gib(s["total_bytes"].as_u64().unwrap())}),
        )?;
    }
    let all: u64 = totals.values().sum();
    emit(
        &cli.out,
        json!({"label": cli.label, "part": "total", "docs": n, "scale": scale,
        "bytes": totals, "all_bytes": all, "prod_gib": gib(all),
        "prod_gib_by_part": totals.iter().map(|(k, v)| (k.to_string(), gib(*v))).collect::<BTreeMap<_, _>>()}),
    )?;
    Ok(())
}
