//! What a join filter keeps for each result: per joined collection, the documents related to the result
//! (v31 `reference_filter_result_t`, include/filter_result_iterator.h:18), each with its own references when
//! the join is nested (`$A($B(...))`). Includes, reference sorts and reference facets read them.
//!
//! Combining two filters (src/filter_result_iterator.cpp:127, 155): under `&&` the references of a result to
//! the same collection must intersect (the same referenced document satisfies both sides), else the result is
//! dropped; under `||` they are merged.

use std::collections::BTreeMap;

/// The documents of one joined collection related to a result (v31 `reference_filter_result_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefResult {
    /// Ascending.
    pub docs: Vec<u32>,
    pub is_reference_array_field: bool,
    /// Each document's own references (a nested join), parallel to `docs`; empty when there are none.
    pub nested: Vec<Refs>,
}

/// Joined collection name → the related documents (v31 `std::map<std::string, reference_filter_result_t>`).
pub type Refs = BTreeMap<String, RefResult>;

impl RefResult {
    pub fn new(docs: Vec<u32>, is_reference_array_field: bool) -> Self {
        Self { docs, is_reference_array_field, nested: Vec::new() }
    }

    /// The references of `docs[i]`.
    pub fn nested_of(&self, i: usize) -> Option<&Refs> {
        self.nested.get(i).filter(|r| !r.is_empty())
    }

    /// v31 `aggregate_nested_references`: appends a related document with its own references.
    pub fn push(&mut self, doc: u32, refs: Refs) {
        if !refs.is_empty() && self.nested.len() < self.docs.len() {
            self.nested.resize(self.docs.len(), Refs::new());
        }
        self.docs.push(doc);
        if !refs.is_empty() || !self.nested.is_empty() {
            self.nested.push(refs);
        }
        self.is_reference_array_field = false;
    }
}

/// v31 `reference_filter_result_t::intersect_reference_results`: the documents in both, their nested
/// references and-ed; None when none is left.
fn intersect(a: &RefResult, b: &RefResult) -> Option<RefResult> {
    let mut out =
        RefResult { docs: Vec::new(), is_reference_array_field: a.is_reference_array_field, nested: Vec::new() };
    let mut nested: Vec<Refs> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.docs.len() && j < b.docs.len() {
        match a.docs[i].cmp(&b.docs[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                let (na, nb) = (a.nested_of(i), b.nested_of(j));
                let merged = match (na, nb) {
                    (Some(x), Some(y)) => and_references(x, y),
                    (Some(x), None) => Some(x.clone()),
                    (None, Some(y)) => Some(y.clone()),
                    (None, None) => Some(Refs::new()),
                };
                if let Some(m) = merged {
                    out.docs.push(a.docs[i]);
                    nested.push(m);
                }
                i += 1;
                j += 1;
            }
        }
    }
    if out.docs.is_empty() {
        return None;
    }
    if nested.iter().any(|n| !n.is_empty()) {
        out.nested = nested;
    }
    Some(out)
}

/// v31 `reference_filter_result_t::and_references`: the references of a result matched by both sides of an
/// `&&`; None when a collection both sides reference has no document in common (the result is dropped).
pub fn and_references(a: &Refs, b: &Refs) -> Option<Refs> {
    let mut out = a.clone();
    for (name, rb) in b {
        match out.get(name) {
            None => {
                out.insert(name.clone(), rb.clone());
            }
            Some(ra) => {
                let merged = intersect(ra, rb)?;
                out.insert(name.clone(), merged);
            }
        }
    }
    Some(out)
}

/// v31 `reference_filter_result_t::or_references`: the references of a result matched by either side of an
/// `||`, documents of the same collection merged (with their nested references or-ed).
pub fn or_references(a: &Refs, b: &Refs) -> Refs {
    let mut out = a.clone();
    for (name, rb) in b {
        let Some(ra) = out.get(name) else {
            out.insert(name.clone(), rb.clone());
            continue;
        };
        let mut merged =
            RefResult { docs: Vec::new(), is_reference_array_field: ra.is_reference_array_field, nested: Vec::new() };
        let mut nested: Vec<Refs> = Vec::new();
        let append = |doc: u32, src: &RefResult, idx: usize, docs: &mut Vec<u32>, nested: &mut Vec<Refs>| {
            let src_nested = src.nested_of(idx);
            if docs.last() == Some(&doc) {
                if let Some(sn) = src_nested {
                    let last = nested.last_mut().expect("parallel");
                    *last = if last.is_empty() { sn.clone() } else { or_references(last, sn) };
                }
                return;
            }
            docs.push(doc);
            nested.push(src_nested.cloned().unwrap_or_default());
        };
        let (mut i, mut j) = (0, 0);
        while i < ra.docs.len() && j < rb.docs.len() {
            match ra.docs[i].cmp(&rb.docs[j]) {
                std::cmp::Ordering::Less => {
                    append(ra.docs[i], ra, i, &mut merged.docs, &mut nested);
                    i += 1;
                }
                std::cmp::Ordering::Greater => {
                    append(rb.docs[j], rb, j, &mut merged.docs, &mut nested);
                    j += 1;
                }
                std::cmp::Ordering::Equal => {
                    append(ra.docs[i], ra, i, &mut merged.docs, &mut nested);
                    append(rb.docs[j], rb, j, &mut merged.docs, &mut nested);
                    i += 1;
                    j += 1;
                }
            }
        }
        while i < ra.docs.len() {
            append(ra.docs[i], ra, i, &mut merged.docs, &mut nested);
            i += 1;
        }
        while j < rb.docs.len() {
            append(rb.docs[j], rb, j, &mut merged.docs, &mut nested);
            j += 1;
        }
        if nested.iter().any(|n| !n.is_empty()) {
            merged.nested = nested;
        }
        out.insert(name.clone(), merged);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(name: &str, docs: &[u32]) -> Refs {
        let mut r = Refs::new();
        r.insert(name.to_string(), RefResult::new(docs.to_vec(), false));
        r
    }

    #[test]
    fn and_intersects_or_merges() {
        assert_eq!(and_references(&refs("C", &[1, 2, 3]), &refs("C", &[2, 3, 4])), Some(refs("C", &[2, 3])));
        assert_eq!(and_references(&refs("C", &[1]), &refs("C", &[2])), None);
        let both = and_references(&refs("C", &[1]), &refs("D", &[2])).expect("different collections");
        assert_eq!(both.len(), 2);
        assert_eq!(or_references(&refs("C", &[1, 3]), &refs("C", &[2, 3])), refs("C", &[1, 2, 3]));
    }
}
