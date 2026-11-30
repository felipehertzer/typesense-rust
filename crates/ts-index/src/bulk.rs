//! A collection's index rebuilt from its stored documents (`Collection::load_index`) on every core.

use crate::{Analyzed, Index, PostingList, TextField};
use rayon::prelude::*;
use roaring::RoaringBitmap;
use rustc_hash::FxHashMap;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::hash::BuildHasher;
use ts_schema::Field;

/// Text shards: the postings of a term are written by the shard its hash picks, the shards side by side.
const SHARDS: usize = 64;

/// A document of a load: its seq id, the document as the index takes it, its default-sorting-field points
/// (`points_from_doc`) and its tokens (`Index::analyze_insert`).
pub type LoadDoc = (u32, Map<String, Value>, i64, Analyzed);

/// A document's tokens by shard: (shard, text field slot, term, offsets), in shard order.
struct DocText {
    id: u32,
    entries: Vec<(u16, u16, String, Vec<u32>)>,
}

impl DocText {
    fn of_shard(&self, shard: u16) -> &[(u16, u16, String, Vec<u32>)] {
        let lo = self.entries.partition_point(|e| e.0 < shard);
        let hi = lo + self.entries[lo..].partition_point(|e| e.0 == shard);
        &self.entries[lo..hi]
    }
}

/// Builds the index of documents given in ascending seq id order, a chunk at a time (`add`): the index that
/// `insert_analyzed` and `update_missing` for each document, `write_text` for each chunk and `seal` at the end make
/// (the load on one core before, which kept one core of many busy). Here each field's values go into an index of the
/// field's own, the fields side by side, while the text postings go into shards by term, side by side; `finish`
/// puts the fields together and seals each text field's postings into one segment, terms in order, as `seal` does
/// with an open segment. A term's documents are written in the order given in either case, so the lists are the same.
pub struct BulkLoad {
    fields: Vec<Field>,
    /// Per field (as `fields`), an index of that field's values alone.
    by_field: Vec<Index>,
    /// The text fields (`Field::faceted_name`), by slot.
    slots: Vec<String>,
    /// Field name → its text slot.
    slot_of: HashMap<String, u16>,
    /// Per slot: a document had tokens for it, if none (`write_text` makes the field for an empty value too).
    slot_seen: Vec<bool>,
    /// Per slot, the documents with terms there (`TextField::claim`).
    slot_docs: Vec<RoaringBitmap>,
    /// Per shard, per slot: term → postings.
    shards: Vec<Vec<FxHashMap<Box<str>, PostingList>>>,
    seq_ids: RoaringBitmap,
    points: crate::columns::SortColumn,
    vector_dir: Option<std::path::PathBuf>,
}

impl BulkLoad {
    /// A load of `fields` (vector fields keep their f32 vectors in `vector_dir`, memory when None).
    pub fn new(fields: &[Field], vector_dir: Option<std::path::PathBuf>) -> Self {
        let new_index = || {
            let mut ix = Index::new();
            ix.set_vector_dir(vector_dir.clone());
            ix.start_loading();
            ix
        };
        let mut slots: Vec<String> = Vec::new();
        let mut slot_of = HashMap::new();
        for f in fields {
            // The fields `analyze_insert` gives tokens for.
            let is_facet_field = f.facet && !f.is_geopoint() && !f.is_geopolygon();
            if f.index && (f.is_string() || is_facet_field) {
                let name = f.faceted_name();
                let slot = slots.iter().position(|s| *s == name).unwrap_or_else(|| {
                    slots.push(name);
                    slots.len() - 1
                });
                slot_of.insert(f.name.clone(), slot as u16);
                if f.case_sensitive && f.is_string() {
                    slots.push(crate::analyze::case_field(&f.name));
                    slot_of.insert(crate::analyze::case_field(&f.name), (slots.len() - 1) as u16);
                }
            }
        }
        let n = slots.len();
        BulkLoad {
            fields: fields.to_vec(),
            by_field: fields.iter().map(|_| new_index()).collect(),
            slot_seen: vec![false; n],
            slot_docs: vec![RoaringBitmap::new(); n],
            shards: (0..SHARDS).map(|_| (0..n).map(|_| FxHashMap::default()).collect()).collect(),
            slots,
            slot_of,
            seq_ids: RoaringBitmap::new(),
            points: Default::default(),
            vector_dir,
        }
    }

    /// The shard of `term`: bits of its hash the shard's own table does not use for its buckets (it would use only
    /// one bucket in `SHARDS` otherwise) nor for its tags.
    fn shard_of(term: &str) -> u16 {
        ((rustc_hash::FxBuildHasher.hash_one(term) >> 40) as usize % SHARDS) as u16
    }

    /// Indexes `docs`, which follow the documents of the chunks before in seq id order.
    pub fn add(&mut self, mut docs: Vec<LoadDoc>) {
        for (seq_id, _, points, _) in &docs {
            self.seq_ids.insert(*seq_id);
            if *points == i64::MIN {
                self.points.remove(*seq_id);
            } else {
                self.points.set(*seq_id, *points);
            }
        }
        // The first-paragraph ends go in their field's index (few documents have one).
        for (seq_id, _, _, a) in &mut docs {
            for (column, end) in a.leads.drain(..) {
                if let Some(i) = self.fields.iter().position(|f| crate::analyze::lead_column(&f.name) == column) {
                    self.by_field[i].sort.entry(column).or_default().set(*seq_id, i64::from(end));
                }
            }
        }
        let slot_of = &self.slot_of;
        let texts: Vec<(DocText, Vec<(u16, bool)>)> = docs
            .par_iter_mut()
            .map(|(seq_id, _, _, a)| {
                let mut entries = Vec::new();
                // The slots the document has tokens for, and whether it has terms there.
                let mut slots: Vec<(u16, bool)> = Vec::new();
                for (name, offsets) in a.offsets.drain() {
                    let Some(&slot) = slot_of.get(&name) else { continue };
                    slots.push((slot, !offsets.is_empty()));
                    for (term, offs) in offsets {
                        entries.push((Self::shard_of(&term), slot, term, offs));
                    }
                }
                entries.sort_unstable_by_key(|e| e.0);
                (DocText { id: *seq_id, entries }, slots)
            })
            .collect();
        for (t, slots) in &texts {
            for &(slot, has_terms) in slots {
                self.slot_seen[slot as usize] = true;
                if has_terms {
                    self.slot_docs[slot as usize].insert(t.id);
                }
            }
        }
        let (fields, by_field, shards) = (&self.fields, &mut self.by_field, &mut self.shards);
        let docs_ref = &docs;
        let texts_ref = &texts;
        rayon::join(
            || {
                by_field.par_iter_mut().zip(fields.par_iter()).for_each(|(ix, f)| {
                    for (seq_id, doc, _, _) in docs_ref {
                        if f.index && doc.contains_key(&f.name) {
                            ix.insert_field(*seq_id, doc, f, None);
                        }
                    }
                    if f.track_missing_values {
                        for (seq_id, doc, _, _) in docs_ref {
                            ix.update_missing(*seq_id, doc, std::slice::from_ref(f));
                        }
                    }
                });
            },
            || {
                shards.par_iter_mut().enumerate().for_each(|(shard, maps)| {
                    for (t, _) in texts_ref {
                        for (_, slot, term, offs) in t.of_shard(shard as u16) {
                            let map = &mut maps[*slot as usize];
                            match map.get_mut(term.as_str()) {
                                Some(l) => l.upsert(t.id, offs),
                                None => {
                                    let mut l = PostingList::default();
                                    l.upsert(t.id, offs);
                                    map.insert(term.as_str().into(), l);
                                }
                            }
                        }
                    }
                });
            },
        );
        // Freed on every core (a document's values and tokens are many small allocations).
        rayon::join(|| docs.into_par_iter().for_each(drop), || texts.into_par_iter().for_each(drop));
    }

    /// The index of the documents added, its text fields sealed (`Index::seal` seals the rest; the vector fields
    /// are built by `build_vectors`).
    pub fn finish(self) -> Index {
        let mut ix = Index::new();
        ix.set_vector_dir(self.vector_dir);
        ix.start_loading();
        ix.seq_ids = self.seq_ids;
        ix.points = self.points;
        for f in self.by_field {
            ix.absorb(f);
        }
        let n = self.slots.len();
        let mut per_slot: Vec<Vec<FxHashMap<Box<str>, PostingList>>> =
            (0..n).map(|_| Vec::with_capacity(SHARDS)).collect();
        for shard in self.shards {
            for (slot, map) in shard.into_iter().enumerate() {
                per_slot[slot].push(map);
            }
        }
        let sealed: Vec<Option<(String, TextField)>> = per_slot
            .into_par_iter()
            .zip(self.slots.into_par_iter())
            .zip(self.slot_docs.into_par_iter())
            .zip(self.slot_seen.into_par_iter())
            .map(|(((maps, name), docs), seen)| {
                if !seen {
                    return None;
                }
                let mut terms: Vec<(Box<str>, PostingList)> =
                    Vec::with_capacity(maps.iter().map(std::collections::HashMap::len).sum());
                for m in maps {
                    terms.extend(m);
                }
                terms.par_sort_unstable_by(|a, b| a.0.cmp(&b.0));
                let tf = TextField::sealed(terms, docs);
                crate::purge_memory();
                Some((name, tf))
            })
            .collect();
        ix.text.extend(sealed.into_iter().flatten());
        // Vector fields no document had (`add_fields` makes them at the start of a load).
        ix.add_fields(&self.fields);
        ix
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IndexSettings, TextBatch, points_from_doc};
    use serde_json::json;
    use ts_schema::types;

    fn fields() -> Vec<Field> {
        let mut title = Field::new("title", types::STRING, false);
        title.index = true;
        title.sort = true;
        let mut text = Field::new("text", types::STRING, false);
        text.index = true;
        text.case_sensitive = true;
        text.ingress = true;
        let mut tags = Field::new("tags", types::STRING_ARRAY, true);
        tags.facet = true;
        tags.index = true;
        tags.case_sensitive = true;
        let mut n = Field::new("n", types::INT64, true);
        n.facet = true;
        n.sort = true;
        let mut score = Field::new("score", types::FLOAT, true);
        score.facet = true;
        let mut flag = Field::new("flag", types::BOOL, false);
        flag.index = true;
        let mut ids = Field::new("ids", types::INT64_ARRAY, true);
        ids.facet = true;
        let mut opt = Field::new("opt", types::STRING, false);
        opt.optional = true;
        opt.index = true;
        opt.track_missing_values = true;
        let mut v = Field::new("v", types::FLOAT_ARRAY, false);
        v.num_dim = 4;
        v.optional = true;
        let unused = Field::new("unused", types::FLOAT_ARRAY, false);
        let mut unused_v = unused;
        unused_v.num_dim = 3;
        unused_v.optional = true;
        let mut loc = Field::new("loc", types::GEOPOINT, false);
        loc.optional = true;
        loc.index = true;
        vec![title, text, tags, n, score, flag, ids, opt, v, unused_v, loc]
    }

    fn docs(count: u32) -> Vec<(u32, Map<String, Value>)> {
        let mut s = 0x5EED_1124u64;
        let mut rnd = move |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % n
        };
        // Some words written with a capital (`case_sensitive` fields keep them as written too).
        let word = |i: u64| {
            if i.is_multiple_of(5) { format!("W{}x{}", i % 97, i / 97) } else { format!("w{}x{}", i % 97, i / 97) }
        };
        let mut id = 0u32;
        (0..count)
            .map(|_| {
                id += 1 + rnd(3) as u32;
                // A quarter of the words from 30 common ones: lists of many blocks.
                let words = |r: &mut dyn FnMut(u64) -> u64, n: u64| {
                    (0..n).map(|_| if r(4) == 0 { word(r(30)) } else { word(r(4000)) }).collect::<Vec<_>>().join(" ")
                };
                let title = if rnd(10) == 0 {
                    String::new()
                } else {
                    let k = 1 + rnd(6);
                    words(&mut rnd, k)
                };
                let k = rnd(60);
                let mut text = words(&mut rnd, k);
                // Some texts in paragraphs (`ingress` fields keep where the first one ends).
                if k > 10 && rnd(3) == 0 {
                    let cut = text.match_indices(' ').nth(5).map_or(0, |(i, _)| i);
                    text.replace_range(cut..=cut, "\n\n");
                }
                let mut d = json!({
                    "id": id.to_string(),
                    "title": title,
                    "text": text,
                    "tags": (0..rnd(4)).map(|_| word(rnd(40))).collect::<Vec<_>>(),
                    "n": rnd(50) as i64 - 20,
                    "score": rnd(1000) as f64 / 7.0,
                    "flag": rnd(2) == 0,
                    "ids": (0..rnd(3)).map(|_| rnd(30) as i64).collect::<Vec<_>>(),
                });
                let d = d.as_object_mut().expect("object");
                if rnd(3) == 0 {
                    d.insert("opt".into(), json!(words(&mut rnd, 2)));
                }
                if rnd(4) != 0 {
                    d.insert("v".into(), json!((0..4).map(|_| rnd(200) as f64 / 100.0 - 1.0).collect::<Vec<_>>()));
                }
                if rnd(3) != 0 {
                    d.insert(
                        "loc".into(),
                        json!([rnd(180_000) as f64 / 1000.0 - 90.0, rnd(360_000) as f64 / 1000.0 - 180.0]),
                    );
                }
                (id, d.clone())
            })
            .collect()
    }

    fn settings() -> IndexSettings<'static> {
        IndexSettings { symbols_to_index: &[], token_separators: &[] }
    }

    /// The load before `BulkLoad`: one document at a time, the text postings of each chunk grouped by term.
    fn load_one_core(fields: &[Field], docs: &[(u32, Map<String, Value>)], chunk: usize) -> Index {
        let mut ix = Index::new();
        ix.start_loading();
        ix.add_fields(fields);
        for c in docs.chunks(chunk) {
            let mut analyzed: Vec<(u32, &Map<String, Value>, i64, Analyzed)> = c
                .iter()
                .map(|(id, d)| (*id, d, points_from_doc(d, "n"), Index::analyze_insert(d, fields, &settings())))
                .collect();
            let mut text = TextBatch::default();
            for (id, _, _, a) in &mut analyzed {
                text.take(*id, a, fields);
            }
            for (id, d, points, a) in analyzed {
                ix.insert_analyzed(id, d, fields, points, false, a);
                ix.update_missing(id, d, fields);
            }
            ix.write_text(text);
        }
        ix.seal();
        ix.build_vectors();
        ix
    }

    fn load_bulk(fields: &[Field], docs: &[(u32, Map<String, Value>)], chunk: usize) -> Index {
        let mut b = BulkLoad::new(fields, None);
        for c in docs.chunks(chunk) {
            b.add(
                c.iter()
                    .map(|(id, d)| {
                        (*id, d.clone(), points_from_doc(d, "n"), Index::analyze_insert(d, fields, &settings()))
                    })
                    .collect(),
            );
        }
        let mut ix = b.finish();
        ix.seal();
        ix.build_vectors();
        ix
    }

    fn saved(ix: &Index) -> Vec<u8> {
        let mut b = Vec::new();
        ix.save(&mut b).expect("save");
        b
    }

    /// The index `BulkLoad` makes holds what the load on one core made, and is the same byte for byte (its snapshot)
    /// on 1 and 8 threads and whatever the chunks. (Its text dictionaries number their terms in term order; writes
    /// number them as they come, so the two snapshots differ in their term ids.)
    #[test]
    fn a_bulk_load_makes_the_one_core_index() {
        let fields = fields();
        let docs = docs(3000);
        let want = saved(&load_bulk(&fields, &docs, 1024));
        for (threads, chunk) in [(1, 1024), (8, 1024), (8, 257), (3, 5000)] {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().expect("pool");
            let got = pool.install(|| load_bulk(&fields, &docs, chunk));
            assert!(saved(&got) == want, "{threads} threads, chunks of {chunk}");
            assert!(got.canonical() == load_one_core(&fields, &docs, chunk).canonical());
        }
        let ix = load_bulk(&fields, &docs, 300);
        // What the test covers: several text fields with many terms (in every shard), an empty title, vectors and a
        // vector field no document has, tracked missing values.
        assert!(ix.text["text"].num_terms() > 3000);
        assert!(ix.text["text"].get("w0x0").is_some_and(|p| p.len() > 4 * crate::postings::BLOCK));
        assert!(ix.text.contains_key("title") && ix.vectors.contains_key("v") && ix.vectors.contains_key("unused"));
        assert!(!ix.missing["opt"].is_empty());
        let case = crate::analyze::case_field("text");
        // Every word under its spelling: the capitalised ones and the others.
        assert!(
            ix.text[&case].num_terms() > 100
                && ix.text[&case].get("W0x0").is_some()
                && ix.text[&case].get("w1x0").is_some()
        );
        assert!(ix.text[&case].get("w0x0").is_none() && ix.text["text"].get("w0x0").is_some());
        assert!(ix.text.contains_key(&crate::analyze::case_field("tags")));
        let lead = &ix.sort[&crate::analyze::lead_column("text")];
        assert!(lead.len() > 100 && docs.iter().any(|(id, _)| lead.get(*id) == Some(6)));
    }
}
