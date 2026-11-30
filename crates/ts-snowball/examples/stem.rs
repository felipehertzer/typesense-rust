//! `stem LANGUAGE < words` or `stem --sbl FILE.sbl < words`: one stem per input line (to compare with other
//! Snowball builds).
use std::io::{BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let s = if args.get(1).map(String::as_str) == Some("--sbl") {
        let src = std::fs::read_to_string(&args[2]).expect("sbl file");
        ts_snowball::Stemmer::from_source(&src).expect("parse")
    } else {
        ts_snowball::Stemmer::new(&args[1]).expect("unknown language")
    };
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for line in stdin.lock().lines() {
        let w = line.expect("line");
        writeln!(out, "{}", s.stem(&w)).expect("write");
    }
}
