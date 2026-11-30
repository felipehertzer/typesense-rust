//! v31 `deletion_state_t` + `stateful_remove_docs` (core_api_utils.h:8, core_api_utils.cpp:5): a delete by
//! filter, done in batches so that each batch takes the collection's write lock on its own.

use crate::collection::{Collection, INTERNAL_REMOVE_BATCH_MAX};
use crate::references::Peers;
use roaring::RoaringBitmap;
use serde_json::Value;
use ts_schema::ApiResult;

/// v31 `deletion_state_t`: the ids to remove, how far each list went, and what was removed.
#[derive(Debug, Default)]
pub struct DeletionState {
    pub index_ids: Vec<Vec<u32>>,
    pub offsets: Vec<usize>,
    pub num_removed: usize,
    pub return_doc: bool,
    pub return_id: bool,
    pub removed_docs: Vec<Value>,
    pub removed_ids: Vec<Value>,
}

impl DeletionState {
    /// A deletion of the documents `ids` (a filter's result).
    pub fn new(ids: &RoaringBitmap) -> Self {
        Self { index_ids: vec![ids.iter().collect()], offsets: vec![0], ..Self::default() }
    }

    /// Every list removed to its end.
    pub fn done(&self) -> bool {
        self.offsets.iter().zip(&self.index_ids).all(|(o, ids)| *o == ids.len())
    }
}

/// v31 `stateful_remove_docs`: the next `batch_size` (at most `INTERNAL_REMOVE_BATCH_MAX`) ids of the state
/// removed with their cascade (`Collection::remove_if_found_many`); the removed documents (flat and reference
/// helper fields taken out) and ids kept when asked. True when the state is done.
pub fn stateful_remove_docs(
    c: &Collection,
    st: &mut DeletionState,
    batch_size: usize,
    peers: &dyn Peers,
) -> ApiResult<bool> {
    let effective = batch_size.min(INTERNAL_REMOVE_BATCH_MAX);
    let mut batch = Vec::with_capacity(effective);
    for (i, ids) in st.index_ids.iter().enumerate() {
        let mut start = st.offsets[i];
        while start < ids.len() && batch.len() < effective {
            batch.push(ids[start]);
            start += 1;
        }
        st.offsets[i] = start;
        if batch.len() == effective {
            break;
        }
    }
    if !st.return_doc && !st.return_id {
        st.num_removed += c.remove_found(&batch, peers)?;
        return Ok(st.done());
    }
    let removed = c.remove_if_found_many(&batch, true, peers)?;
    st.num_removed += removed.len();
    for mut doc in removed {
        if st.return_doc {
            crate::flatten::remove_flat_fields(&mut doc);
            crate::flatten::remove_reference_helper_fields(&mut doc);
        }
        if st.return_id {
            st.removed_ids.push(doc.get("id").cloned().unwrap_or(Value::Null));
        }
        if st.return_doc {
            st.removed_docs.push(Value::Object(doc));
        }
    }
    Ok(st.done())
}
