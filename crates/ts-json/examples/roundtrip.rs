//! Reads JSONL from stdin (e.g. a v31 export) and checks that parse + `ts_json::to_string` gives each line back
//! byte for byte. Prints the first mismatches and a count.
use std::io::BufRead;

fn main() {
    let (mut n, mut bad) = (0usize, 0usize);
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("read");
        if line.trim().is_empty() {
            continue;
        }
        n += 1;
        let v: serde_json::Value = serde_json::from_str(&line).expect("json");
        let out = ts_json::to_string(&v);
        if out != line {
            bad += 1;
            if bad <= 3 {
                let at = out.bytes().zip(line.bytes()).position(|(a, b)| a != b).unwrap_or(0);
                let from = at.saturating_sub(40);
                eprintln!(
                    "line {n}: v31 …{}… ours …{}…",
                    &line[from..(at + 40).min(line.len())],
                    &out[from..(at + 40).min(out.len())]
                );
            }
        }
    }
    println!("{n} lines, {bad} differ");
}
