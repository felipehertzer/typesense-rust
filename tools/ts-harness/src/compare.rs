//! Structural comparison of two recorded responses.
//!
//! Object keys are compared as sets first; a key-order difference with identical content is reported
//! once as `order`, because clients may byte-compare export bodies. Numbers compare
//! exactly unless a float tolerance is given. Fields that change between two runs of the same server
//! (timings, creation timestamps) are dropped by path rules before comparing.

use crate::{Recorded, Request};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct Diff {
    pub path: String,
    /// status, missing, extra, value, type, len, order, text
    pub kind: &'static str,
    pub expected: Value,
    pub actual: Value,
}

pub struct Options {
    pub float_tol: f64,
    pub float_abs: f64,
    pub check_key_order: bool,
    /// Extra ignore patterns from the command line, applied to every request.
    pub ignore: Vec<String>,
    /// Arrays compared as sets in the deviation pass (paths where v31's order is not deterministic).
    pub unordered: Vec<String>,
}

/// Patterns are '/'-separated segments; `*` matches one segment, `**` any number (including none).
fn ignore_rules(req: &Request, extra: &[String]) -> Vec<String> {
    let mut rules: Vec<String> = vec!["**/search_time_ms".into(), "**/processing_time_ms".into()];
    let path = req.path.trim_end_matches('/');
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    match segs.as_slice() {
        ["collections"] if req.method == "GET" => rules.push("*/created_at".into()),
        ["collections"] => rules.push("created_at".into()),
        ["collections", _] => rules.push("created_at".into()),
        ["debug"] => rules.push("version".into()),
        ["keys"] if req.method == "POST" => rules.push("value".into()),
        ["keys"] => rules.push("keys/*/value_prefix".into()),
        ["keys", _] => rules.push("value_prefix".into()),
        ["metrics.json" | "stats.json"] => rules.push("**".into()),
        // Analytics events carry the time they arrived.
        ["analytics", "events"] if req.method == "GET" => rules.push("events/*/timestamp".into()),
        // A ban's times are the clock's.
        ["limits", "active"] if req.method == "GET" => {
            rules.push("*/throttling_from".into());
            rules.push("*/throttling_to".into());
        }
        _ => {}
    }
    rules.extend(extra.iter().cloned());
    rules
}

fn matches(pattern: &[&str], path: &[String]) -> bool {
    match (pattern.first(), path.first()) {
        (None, None) => true,
        (Some(&"**"), _) => matches(&pattern[1..], path) || (!path.is_empty() && matches(pattern, &path[1..])),
        (Some(p), Some(s)) => (*p == "*" || *p == s) && matches(&pattern[1..], &path[1..]),
        _ => false,
    }
}

struct Walker<'a> {
    opts: &'a Options,
    rules: Vec<Vec<String>>,
    out: Vec<Diff>,
}

impl Walker<'_> {
    fn ignored(&self, path: &[String]) -> bool {
        self.rules.iter().any(|r| {
            let p: Vec<&str> = r.iter().map(String::as_str).collect();
            matches(&p, path)
        })
    }

    fn push(&mut self, path: &[String], kind: &'static str, expected: Value, actual: Value) {
        self.out.push(Diff {
            path: format!("/{}", path.join("/")),
            kind,
            expected: clip(expected),
            actual: clip(actual),
        });
    }

    fn walk(&mut self, path: &mut Vec<String>, a: &Value, b: &Value) {
        if self.ignored(path) {
            return;
        }
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for (k, va) in x {
                    path.push(k.clone());
                    match y.get(k) {
                        Some(vb) => self.walk(path, va, vb),
                        None if !self.ignored(path) => self.push(path, "missing", va.clone(), Value::Null),
                        None => {}
                    }
                    path.pop();
                }
                for (k, vb) in y {
                    if !x.contains_key(k) {
                        path.push(k.clone());
                        if !self.ignored(path) {
                            self.push(path, "extra", Value::Null, vb.clone());
                        }
                        path.pop();
                    }
                }
                if self.opts.check_key_order && x.len() == y.len() && x.keys().all(|k| y.contains_key(k)) {
                    let ka: Vec<&String> = x.keys().collect();
                    let kb: Vec<&String> = y.keys().collect();
                    if ka != kb {
                        self.push(
                            path,
                            "order",
                            Value::from(ka.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
                            Value::from(kb.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
                        );
                    }
                }
            }
            (Value::Array(x), Value::Array(y)) => {
                if x.len() != y.len() {
                    self.push(path, "len", Value::from(x.len()), Value::from(y.len()));
                }
                for (i, (va, vb)) in x.iter().zip(y.iter()).enumerate() {
                    path.push(i.to_string());
                    self.walk(path, va, vb);
                    path.pop();
                }
            }
            (Value::Number(x), Value::Number(y)) => {
                let same = match (x.as_i64(), y.as_i64(), x.as_u64(), y.as_u64()) {
                    (Some(p), Some(q), _, _) => p == q,
                    (_, _, Some(p), Some(q)) => p == q,
                    _ => {
                        let (p, q) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
                        p == q
                            || (p - q).abs() <= self.opts.float_abs
                            || (p - q).abs() <= self.opts.float_tol * p.abs().max(q.abs()).max(1e-30)
                    }
                };
                if !same {
                    self.push(path, "value", a.clone(), b.clone());
                }
            }
            _ if std::mem::discriminant(a) != std::mem::discriminant(b) => {
                self.push(path, "type", a.clone(), b.clone());
            }
            _ if a != b => self.push(path, "value", a.clone(), b.clone()),
            _ => {}
        }
    }
}

fn clip(v: Value) -> Value {
    let s = v.to_string();
    if s.len() <= 300 {
        v
    } else {
        Value::String(format!("{}… ({} bytes)", &s[..s.floor_char_boundary(300)], s.len()))
    }
}

/// Where v31 is non-deterministic and the Rust server picks one deterministic answer on purpose, both bodies are brought to the same form here:
/// - `.ref` lists reference helper names in `spp::sparse_hash_map` iteration order: compared as a set;
/// - a facet cut at `max_facet_values` keeps the tied values of the last count by a hash of load-order
///   facet ids: when the list was cut (`stats.total_values` > counts), the values with the lowest count
///   are compared by count only.
///
/// Returns the reasons that applied.
pub fn normalize_deviations(v: &mut Value, unordered: &[String]) -> Vec<&'static str> {
    let rules: Vec<Vec<&str>> = unordered.iter().map(|r| r.split('/').filter(|s| !s.is_empty()).collect()).collect();
    let mut reasons = Vec::new();
    norm(v, &mut Vec::new(), &rules, &mut reasons);
    reasons.sort_unstable();
    reasons.dedup();
    reasons
}

fn norm(v: &mut Value, path: &mut Vec<String>, unordered: &[Vec<&str>], reasons: &mut Vec<&'static str>) {
    if let Value::Array(a) = v
        && unordered.iter().any(|r| matches(r, path))
    {
        a.sort_by_key(std::string::ToString::to_string);
        reasons.push("unordered (--unordered)");
    }
    match v {
        Value::Object(m) => {
            // typesense#3193: v31 answers an object array left out by `exclude_fields` as `[{}, {}]`; the Rust server
            // leaves the key out. A document's array of empty objects is dropped on both sides.
            if path.last().is_some_and(|p| p == "document") {
                let before = m.len();
                m.retain(|_, x| {
                    !matches!(x, Value::Array(a) if !a.is_empty() && a.iter().all(|e| e.as_object().is_some_and(serde_json::Map::is_empty)))
                });
                if m.len() != before {
                    reasons.push("excluded object array (typesense#3193)");
                }
            }
            if let Some(Value::Array(refs)) = m.get_mut(".ref") {
                refs.sort_by_key(std::string::ToString::to_string);
                reasons.push(".ref order");
            }
            let total = m.get("stats").and_then(|s| s.get("total_values")).and_then(Value::as_u64);
            if let (Some(total), Some(Value::Array(counts))) = (total, m.get_mut("counts"))
                && total > counts.len() as u64
                && let Some(min) = counts.iter().filter_map(|c| c.get("count").and_then(Value::as_u64)).min()
            {
                for c in counts.iter_mut() {
                    if c.get("count").and_then(Value::as_u64) == Some(min)
                        && let Some(o) = c.as_object_mut()
                    {
                        for k in ["value", "highlighted"] {
                            if o.contains_key(k) {
                                o.insert(k.into(), Value::from("<tie at the facet cut>"));
                            }
                        }
                    }
                }
                reasons.push("facet cut ties");
            }
            for (k, x) in m.iter_mut() {
                path.push(k.clone());
                norm(x, path, unordered, reasons);
                path.pop();
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter_mut().enumerate() {
                path.push(i.to_string());
                norm(x, path, unordered, reasons);
                path.pop();
            }
        }
        _ => {}
    }
}

/// Compares, then (if they differ) compares again after `normalize_deviations`. The second element is
/// the deviations that explained every difference (empty when the bodies matched as recorded or still
/// differ).
pub fn compare_with_deviations(
    req: &Request,
    expected: &Recorded,
    actual: &Recorded,
    opts: &Options,
) -> (Vec<Diff>, Vec<&'static str>) {
    let diffs = compare(req, expected, actual, opts);
    if diffs.is_empty() || expected.status != actual.status {
        return (diffs, Vec::new());
    }
    let (mut e, mut a) = (expected.clone(), actual.clone());
    let mut reasons = normalize_deviations(&mut e.body, &opts.unordered);
    reasons.extend(normalize_deviations(&mut a.body, &opts.unordered));
    reasons.sort_unstable();
    reasons.dedup();
    if reasons.is_empty() {
        return (diffs, reasons);
    }
    let after = compare(req, &e, &a, opts);
    if after.is_empty() { (after, reasons) } else { (after, Vec::new()) }
}

pub fn compare(req: &Request, expected: &Recorded, actual: &Recorded, opts: &Options) -> Vec<Diff> {
    let rules: Vec<Vec<String>> = ignore_rules(req, &opts.ignore)
        .into_iter()
        .map(|r| r.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect())
        .collect();
    let mut w = Walker { opts, rules, out: Vec::new() };
    if expected.status != actual.status {
        w.push(&[], "status", Value::from(expected.status), Value::from(actual.status));
    }
    if expected.format != actual.format {
        w.push(&[], "type", Value::from(expected.format.clone()), Value::from(actual.format.clone()));
    }
    let mut path = Vec::new();
    w.walk(&mut path, &expected.body, &actual.body);
    // JSONL bodies: structure equal but bytes different (key order, escaping, number formatting).
    // Skipped when numbers are compared with a tolerance: their text then differs by design.
    let exact_numbers = opts.float_abs == 0.0 && opts.float_tol == 0.0;
    if w.out.is_empty()
        && expected.format == "jsonl"
        && opts.check_key_order
        && exact_numbers
        && expected.text != actual.text
    {
        let (a, b) = (expected.text.clone().unwrap_or_default(), actual.text.clone().unwrap_or_default());
        let at = a
            .char_indices()
            .zip(b.chars())
            .find(|((_, x), y)| x != y)
            .map_or_else(|| a.len().min(b.len()), |((i, _), _)| i);
        let from = a.floor_char_boundary(at.saturating_sub(60));
        w.push(
            &[],
            "text",
            Value::from(&a[from..a.floor_char_boundary((at + 60).min(a.len()))]),
            Value::from(&b[b.floor_char_boundary(from.min(b.len()))..b.floor_char_boundary((at + 60).min(b.len()))]),
        );
    }
    w.out
}
