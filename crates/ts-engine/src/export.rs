//! v31 `export_state_t` + `stateful_export_docs` (core_api_utils.h:26, core_api_utils.cpp:70): an export of
//! a filter's documents, a batch at a time.

use crate::collection::{Collection, FilterResult};
use crate::include::IncludeContext;
use crate::references::Peers;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use ts_query::params::RefIncludeExcludeFields;
use ts_search::refs::Refs;

/// The documents an export writes on every core at a time (below, on its own thread): a batch this big, or as many
/// smaller batches (v31's `batch_size` of 100 by default) read ahead and sent one after another.
pub const PARALLEL_FROM: usize = 1024;

/// How many batches of `batch_size` an export reads at once when at least `left` documents remain: enough to fill
/// `PARALLEL_FROM`, so an export of many documents in small batches is written on every core too.
pub fn batches_ahead(batch_size: usize, left: usize) -> usize {
    if left >= PARALLEL_FROM && batch_size < PARALLEL_FROM { PARALLEL_FROM.div_ceil(batch_size.max(1)) } else { 1 }
}

/// v31 `export_state_t` for a filtered export: the filter's documents (and the references its joins matched),
/// how far the export went, the fields to keep, and the body of the last batch.
#[derive(Debug, Default)]
pub struct ExportState {
    pub ids: Vec<u32>,
    pub refs: HashMap<u32, Refs>,
    pub offset: usize,
    pub include_fields: BTreeSet<String>,
    pub exclude_fields: BTreeSet<String>,
    pub ref_include_exclude_fields_vec: Vec<RefIncludeExcludeFields>,
    pub res_body: String,
    /// The bodies of the batches read ahead (`batches_ahead`), sent first.
    pub ahead: std::collections::VecDeque<String>,
}

impl ExportState {
    pub fn new(filter: FilterResult) -> Self {
        Self { ids: filter.ids.iter().collect(), refs: filter.refs, ..Self::default() }
    }

    pub fn done(&self) -> bool {
        self.offset == self.ids.len() && self.ahead.is_empty()
    }
}

/// v31 `stateful_export_docs`: the next `batch_size` documents into `res_body` (cleared first), each followed
/// by a newline but for the export's last one; flat and reference helper fields taken out, `include_fields` /
/// `exclude_fields` applied, the `$Coll(...)` includes added from the filter's references. A document no
/// longer stored is skipped. True when the export is done.
pub fn stateful_export_docs(peers: &dyn Peers, c: &Collection, st: &mut ExportState, batch_size: usize) -> bool {
    st.res_body.clear();
    if st.ahead.is_empty() {
        read_batches(peers, c, st, batch_size);
    }
    st.res_body = st.ahead.pop_front().unwrap_or_default();
    let done = st.done();
    if done && !st.res_body.is_empty() {
        st.res_body.pop();
    }
    done
}

/// The next batches' bodies into `st.ahead`: one batch, or `batches_ahead` of them written together.
fn read_batches(peers: &dyn Peers, c: &Collection, st: &mut ExportState, batch_size: usize) {
    let batch_size = batch_size.max(1);
    let batches = batches_ahead(batch_size, st.ids.len() - st.offset);
    let end = st.ids.len().min(st.offset.saturating_add(batch_size.saturating_mul(batches)));
    let prune = !st.include_fields.is_empty() || !st.exclude_fields.is_empty();
    let state = c.state();
    let ctx = IncludeContext { peers, coll: c, state: &state, refs: &st.refs };
    // Only the stored keys the export returns or its reference includes read are parsed.
    let stored_keys =
        crate::prune::StoredKeys::new(&st.include_fields, &st.exclude_fields, state.reference_fields.iter().cloned());
    // The batch's documents read, pruned and written on every core, then put in order. Slices of 32 ids are read
    // as one batch each (`Collection::stored_many_by_seq_keys`, RocksDB's `MultiGet`): on a 72 GB store, 15% less CPU
    // in the process and 30% less in the kernel than a point read a document. A store walk a slice was slower (it
    // reads every document between two wanted ones).
    use rayon::prelude::*;
    let (include, exclude, specs) = (&st.include_fields, &st.exclude_fields, &st.ref_include_exclude_fields_vec);
    let finish = |seq_id: u32, original: serde_json::Map<String, Value>| -> String {
        let mut doc = original.clone();
        crate::flatten::remove_flat_fields(&mut doc);
        crate::flatten::remove_reference_helper_fields(&mut doc);
        if prune {
            crate::prune::prune_doc(&mut doc, include, exclude, "");
        }
        if let Err(e) = ctx.include(&mut doc, seq_id, &original, specs) {
            eprintln!("Error while including references in an export: {}", e.message);
        }
        ts_json::to_string(&Value::Object(doc))
    };
    // Nothing added to the documents and each top-level key kept or dropped whole: written straight from the stored
    // JSON (`rawdoc`), no `Value` tree.
    let direct = if specs.is_empty() { crate::rawdoc::Keep::plan(include, exclude) } else { None };
    let ids = &st.ids[st.offset..end];
    // Slices of 32 on every core for a big batch (`PARALLEL_FROM`); a short one, as v31's default 100, on this thread
    // (waking every core for a few hundred documents cost several times their CPU).
    let by_slices = |slice: &[u32]| -> Vec<Option<String>> {
        match direct {
            Some(keep) => {
                let mut lines: Vec<Option<String>> = vec![None; slice.len()];
                c.with_stored_many(slice, |i, raw| {
                    let mut line = String::new();
                    if let Some(raw) = raw
                        && crate::rawdoc::write_document(raw, keep, &mut line)
                    {
                        lines[i] = Some(line);
                    }
                });
                lines
            }
            None => {
                let docs = c.stored_many_by_seq_keys(slice, &stored_keys);
                slice.iter().zip(docs).map(|(&seq_id, d)| d.map(|d| finish(seq_id, d))).collect()
            }
        }
    };
    let lines: Vec<Option<String>> = if ids.len() >= PARALLEL_FROM {
        ids.par_chunks(32).map(by_slices).collect::<Vec<_>>().into_iter().flatten().collect()
    } else {
        ids.chunks(32).flat_map(by_slices).collect()
    };
    for batch in lines.chunks(batch_size) {
        let mut body = String::new();
        for line in batch.iter().flatten() {
            body.push_str(line);
            body.push('\n');
        }
        st.ahead.push_back(body);
    }
    st.offset = end;
}
