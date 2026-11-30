//! `group_by`: documents grouped by the facet values of the group fields.
//!
//! v31 (src/index.cpp:2551, 7349, include/topster.h) groups by a hash of sequential facet ids, picks the
//! groups in a first pass and reports `found` from a LogLog-Beta estimate. Its counts are approximate,
//! its facet ids depend on load order, and the hash ignores which field a value came from. We group by
//! the values themselves, by position, and count exactly:
//! - `found` = the number of groups, `found_docs` = the number of matching documents;
//! - a group's `found` = its documents;
//! - `group_missing_values: false` puts a document missing any group field in its own group; `true`
//!   groups the missing values together, per field;
//! - `_group_found` sorts on the exact group size;
//! - facet counts under group_by count the groups of every matching document.

use crate::rank::Scored;
use roaring::RoaringBitmap;
use rustc_hash::{FxHashMap, FxHashSet};
use ts_index::Index;

/// A document's group: the value ids of each group field (`None` = missing), or the document alone. One field
/// (the usual group_by) is `One`, with no vector to make a document.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key<'a> {
    One(Option<&'a [u32]>),
    Values(Vec<Option<&'a [u32]>>),
    Doc(u32),
}

/// The group fields' facet values, looked up once per grouping (a lookup by name a document hashed the name).
struct Fields<'a> {
    fields: Vec<Option<&'a ts_index::facets::FacetField>>,
    missing_values: bool,
}

impl<'a> Fields<'a> {
    fn new(ix: &'a Index, spec: &GroupSpec<'_>) -> Self {
        Fields { fields: spec.fields.iter().map(|f| ix.facets.get(f)).collect(), missing_values: spec.missing_values }
    }

    fn key(&self, seq_id: u32) -> Key<'a> {
        let value =
            |ff: Option<&'a ts_index::facets::FacetField>| ff.map(|ff| ff.doc_values(seq_id)).filter(|v| !v.is_empty());
        if let [ff] = self.fields.as_slice() {
            let v = value(*ff);
            if v.is_none() && !self.missing_values {
                return Key::Doc(seq_id);
            }
            return Key::One(v);
        }
        let mut vals = Vec::with_capacity(self.fields.len());
        for ff in &self.fields {
            let v = value(*ff);
            if v.is_none() && !self.missing_values {
                return Key::Doc(seq_id);
            }
            vals.push(v);
        }
        Key::Values(vals)
    }
}

/// One group: its best `limit` documents, best first, and its size.
#[derive(Debug, Clone)]
pub struct Group {
    pub hits: Vec<Scored>,
    pub found: u32,
    /// The best document's scores, with `_group_found` filled in: the order between groups.
    pub head: Scored,
}

#[derive(Debug, Default)]
pub struct Grouped {
    /// The best `k` groups, best first.
    pub groups: Vec<Group>,
    /// Every group.
    pub total_groups: usize,
    /// For each matching document in ascending seq_id order, its group number (for facet counts).
    pub group_of: Vec<u32>,
}

pub struct GroupSpec<'a> {
    pub fields: &'a [String],
    pub limit: usize,
    pub missing_values: bool,
    /// The `_group_found` position in the sort scores and whether it sorts ascending.
    pub group_found: Option<(usize, bool)>,
}

/// Inserts `s` into `top` (best first), keeping at most `limit`.
fn push_top(top: &mut Vec<Scored>, s: Scored, limit: usize) {
    if top.len() == limit && top.last().is_some_and(|w| s <= *w) {
        return;
    }
    let pos = top.partition_point(|x| *x > s);
    top.insert(pos, s);
    top.truncate(limit);
}

/// For each of `ids` (ascending), its group number: the groups numbered in order of first appearance (as
/// `Grouped::group_of`).
pub fn group_numbers(ix: &Index, spec: &GroupSpec<'_>, ids: &RoaringBitmap) -> Vec<u32> {
    // FxHash: a group key is numbers and value ids (SipHash was a fifth of a group_by over 200k documents).
    let fields = Fields::new(ix, spec);
    let mut index: FxHashMap<Key<'_>, u32> = FxHashMap::default();
    ids.iter()
        .map(|id| {
            let next = index.len() as u32;
            *index.entry(fields.key(id)).or_insert(next)
        })
        .collect()
}

/// Whether two documents fall in the same group.
pub fn same_group(ix: &Index, spec: &GroupSpec<'_>, a: u32, b: u32) -> bool {
    let fields = Fields::new(ix, spec);
    fields.key(a) == fields.key(b)
}

/// How many groups `ids` fall in.
pub fn count_groups(ix: &Index, spec: &GroupSpec<'_>, ids: impl IntoIterator<Item = u32>) -> usize {
    let fields = Fields::new(ix, spec);
    ids.into_iter().map(|id| fields.key(id)).collect::<FxHashSet<_>>().len()
}

/// Groups `ids` and returns the best `k` groups. `scorer` gives a document's scores, or None for a
/// document that counts in its group's size but is not a candidate hit (a hybrid search ranks only the
/// results it kept); a group without candidates is counted but not returned.
pub fn group(
    ix: &Index,
    ids: &RoaringBitmap,
    spec: &GroupSpec<'_>,
    k: usize,
    mut scorer: impl FnMut(u32) -> Option<Scored>,
) -> Grouped {
    let fields = Fields::new(ix, spec);
    let mut index: FxHashMap<Key<'_>, u32> = FxHashMap::default();
    let mut acc: Vec<(Vec<Scored>, u32)> = Vec::new();
    let mut group_of = Vec::with_capacity(ids.len() as usize);
    for id in ids {
        let key = fields.key(id);
        let next = acc.len() as u32;
        let g = *index.entry(key).or_insert_with(|| next);
        if g == next {
            acc.push((Vec::with_capacity(spec.limit.min(4)), 0));
        }
        let (top, found) = &mut acc[g as usize];
        *found += 1;
        if let Some(s) = scorer(id) {
            push_top(top, s, spec.limit);
        }
        group_of.push(g);
    }
    let total_groups = acc.len();
    let mut groups: Vec<Group> = acc
        .into_iter()
        .filter(|(hits, _)| !hits.is_empty())
        .map(|(hits, found)| {
            let mut head = hits[0];
            if let Some((i, asc)) = spec.group_found {
                head.scores[i] = if asc { -i64::from(found) } else { i64::from(found) };
            }
            Group { hits, found, head }
        })
        .collect();
    let k = k.min(groups.len());
    if k < groups.len() && k > 0 {
        groups.select_nth_unstable_by(k - 1, |a, b| b.head.cmp(&a.head));
    }
    groups.truncate(k);
    groups.sort_by_key(|g| std::cmp::Reverse(g.head));
    Grouped { groups, total_groups, group_of }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scored(seq_id: u32, v: i64) -> Scored {
        Scored { scores: [v, 0, 0], seq_id, match_score_index: -1 }
    }

    fn ix_with(field: &str, vals: &[(u32, &[&str])]) -> Index {
        let mut ix = Index::new();
        let ff = ix.facets.entry(field.into()).or_default();
        for (id, vs) in vals {
            ff.insert(*id, &vs.iter().map(std::string::ToString::to_string).collect::<Vec<_>>());
        }
        ix.seq_ids.extend(vals.iter().map(|(id, _)| *id));
        ix
    }

    #[test]
    fn exact_groups_and_counts() {
        let ix = ix_with("a", &[(1, &["x"]), (2, &["y"]), (3, &["x"]), (4, &[]), (5, &[])]);
        let ids: RoaringBitmap = [1u32, 2, 3, 4, 5].into_iter().collect();
        let fields = vec!["a".to_string()];
        let spec = GroupSpec { fields: &fields, limit: 1, missing_values: false, group_found: None };
        let g = group(&ix, &ids, &spec, 10, |id| Some(scored(id, i64::from(id))));
        // x = {1, 3}, y = {2}, 4 and 5 alone.
        assert_eq!(g.total_groups, 4);
        let heads: Vec<(u32, u32)> = g.groups.iter().map(|g| (g.hits[0].seq_id, g.found)).collect();
        assert_eq!(heads, vec![(5, 1), (4, 1), (3, 2), (2, 1)]);

        let spec = GroupSpec { fields: &fields, limit: 2, missing_values: true, group_found: Some((0, false)) };
        let g = group(&ix, &ids, &spec, 10, |id| Some(scored(id, 0)));
        assert_eq!(g.total_groups, 3);
        assert_eq!(g.groups[0].found, 2);
        assert_eq!(g.groups[0].hits.len(), 2);
    }

    #[test]
    fn non_candidates_count_but_are_not_hits() {
        let ix = ix_with("a", &[(1, &["x"]), (2, &["y"]), (3, &["x"]), (4, &["z"])]);
        let ids: RoaringBitmap = [1u32, 2, 3, 4].into_iter().collect();
        let fields = vec!["a".to_string()];
        let spec = GroupSpec { fields: &fields, limit: 2, missing_values: false, group_found: None };
        let g = group(&ix, &ids, &spec, 10, |id| (id <= 2).then(|| scored(id, i64::from(id))));
        assert_eq!(g.total_groups, 3);
        let got: Vec<(Vec<u32>, u32)> =
            g.groups.iter().map(|g| (g.hits.iter().map(|h| h.seq_id).collect(), g.found)).collect();
        assert_eq!(got, vec![(vec![2], 1), (vec![1], 2)]);
        assert_eq!(count_groups(&ix, &spec, [1, 3, 4]), 2);
    }

    #[test]
    fn position_matters() {
        let mut ix = ix_with("a", &[(1, &["p"])]);
        let ff = ix.facets.entry("b".into()).or_default();
        ff.insert(2, &["p".to_string()]);
        ix.seq_ids.insert(2);
        let ids: RoaringBitmap = [1u32, 2].into_iter().collect();
        let fields = vec!["a".to_string(), "b".to_string()];
        let spec = GroupSpec { fields: &fields, limit: 1, missing_values: true, group_found: None };
        // v31 hashes (p, missing) and (missing, p) to the same group; they are different groups.
        assert_eq!(group(&ix, &ids, &spec, 10, |id| Some(scored(id, 0))).total_groups, 2);
    }
}
