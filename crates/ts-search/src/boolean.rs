//! Evaluation of a parsed `boolean_query` (`ts_query::boolean`) over a collection's text index: the documents it
//! matches.
//!
//! - A word or a phrase is tokenized as each field indexes its text (locale, symbols, separators, stemmer), as `q`
//!   is; a word that the field's separators split is a phrase of its pieces.
//! - `*` and `?` match against the field's terms: a pattern ending in its only `*` is the run of terms after its
//!   prefix; any other one walks the terms from its literal prefix (the whole dictionary for a leading wildcard).
//!   Pattern pieces are normalized as the field normalizes (case, accents) but not stemmed.
//! - `caseSensitive:(…)` (not in v31) reads a `case_sensitive` field's words as written
//!   (`ts_index::analyze::CASE_SUFFIX`): a word with a capital matches that spelling only (`Apple`, not `apple` nor
//!   `APPLE`), a word without one only where no capital was written (`apple`). Spelling is letters and digits, so
//!   `U.S.` is `US`. On a stemmed field the lowercase form matches the word's stem written in lowercase. The fields
//!   searched are the ones in scope that keep case; none is an error.
//! - `ingress:` (not in v31) searches the first paragraph of the `ingress` fields: up to the text's first line break
//!   (all of it without one), a `string[]`'s first element.
//! - AND, OR and NOT combine document sets; NEAR, ONEAR and a frequency read word positions, only for the documents
//!   both sides (or the operand) already match, and never across fields or array elements.

use rayon::prelude::*;
use roaring::RoaringBitmap;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};
use std::sync::Arc;
use ts_index::analyze::{case_field, cased_form, lead_column};
use ts_index::columns::SortColumn;
use ts_index::postings::Cursor;
use ts_index::{Index, Postings, TextField};
use ts_query::boolean::BoolNode;
use ts_text::{Stemmer, Tokenizer, TokenizerOptions, tokenize};

/// A field a query reads, with what its text was indexed with.
pub struct BoolField<'a> {
    pub name: String,
    pub is_array: bool,
    pub locale: String,
    pub symbols: Vec<u8>,
    pub separators: Vec<u8>,
    pub stemmer: Option<&'a dyn Stemmer>,
    /// The field keeps its words as written (`case_sensitive`), for `caseSensitive:`.
    pub case_sensitive: bool,
    /// `ingress:` searches the field's first paragraph.
    pub ingress: bool,
}

/// The field prefix of the first paragraph (`ingress:`).
pub const INGRESS: &str = "ingress";

/// What a boolean query highlights, by field: the terms of its words and phrases outside NOT, and the spellings of
/// those inside `caseSensitive:` (matched against the words as written).
#[derive(Debug, Default, Clone)]
pub struct BoolHighlight {
    pub terms: HashMap<String, BTreeSet<String>>,
    pub spellings: HashMap<String, BTreeSet<String>>,
    /// Field name → the terms and spellings searched only in its first paragraph (`ingress:`): marked there only.
    pub lead_only: HashMap<String, BTreeSet<String>>,
}

/// A boolean query's word for ranking as `q` ranks (`BoolEval::rank_words`).
#[derive(Default)]
pub struct RankWord<'a> {
    pub per_field: Vec<RankTerms<'a>>,
}

/// A word's terms in one field: their lists (one for a word, a pattern's matches), and with `lead` the field's
/// first-paragraph ends (an `ingress:` word: its positions there only).
pub struct RankTerms<'a> {
    pub field: String,
    pub lists: Vec<Postings<'a>>,
    pub lead: Option<&'a SortColumn>,
}

/// Documents of a non-text field's value (`author:"Ann Lee"`), given by the caller.
pub type MetaLookup<'a> = dyn Fn(&str, &str) -> Result<RoaringBitmap, String> + 'a;

pub struct BoolEval<'a> {
    pub ix: &'a Index,
    /// The query, owned: the caches below are keyed by its nodes' addresses, which a box keeps for its life (a tree
    /// of another query could take the addresses of one dropped).
    node: Box<BoolNode>,
    /// Every text field a query may name, then searched by `default_fields` when it names none.
    pub fields: Vec<BoolField<'a>>,
    pub default_fields: Vec<usize>,
    /// Field names the caller resolves itself (`author`, …).
    pub meta: Option<&'a MetaLookup<'a>>,
    plans: RefCell<HashMap<(usize, usize), Arc<Plan<'a>>>>,
    term_docs: RefCell<HashMap<(usize, usize), RoaringBitmap>>,
    /// The words and phrases inside `caseSensitive:` (their nodes' addresses).
    cased: RefCell<HashSet<usize>>,
    /// The words and phrases inside `ingress:`.
    lead: RefCell<HashSet<usize>>,
    /// Per field, where its documents' first paragraphs end (`ts_index::analyze::LEAD_SUFFIX`).
    leads: Vec<Option<&'a SortColumn>>,
    /// v31's `search_cutoff_ms`: past it the walks over documents stop where they are.
    budget: Option<&'a crate::budget::Budget>,
    /// `set_within`.
    within: Option<&'a RoaringBitmap>,
}

/// Where a match is: a field, an array element, the first and last word positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Span {
    field: usize,
    elem: u32,
    start: u32,
    end: u32,
}

/// One word of a term as a field indexes it: the lists of the terms it stands for (one for a word, those a pattern
/// matches), none when the field has none of them.
#[derive(Clone, Default)]
struct Piece<'a> {
    srcs: Vec<Src<'a>>,
}

/// A term's list.
#[derive(Clone)]
struct Src<'a> {
    /// The field's term (a spelling, in the field as written), for highlighting.
    term: String,
    list: Postings<'a>,
    /// The list's smallest and largest ids (`Postings::id_bounds`): which runs of a walk read it.
    bounds: (u32, u32),
}

/// A term in one field: its words in a row (one for a word, several for a phrase), or nothing to find; with
/// `lead`, only in the first paragraph.
#[derive(Clone, Default)]
struct Plan<'a> {
    pieces: Vec<Piece<'a>>,
    lead: bool,
}

impl<'a> Piece<'a> {
    fn word(term: String, list: Option<Postings<'a>>) -> Self {
        Piece { srcs: list.map(|list| Src::new(term, list)).into_iter().collect() }
    }

    /// The terms it stands for that the field holds.
    fn terms(&self) -> Vec<&str> {
        self.srcs.iter().map(|s| s.term.as_str()).collect()
    }

    /// The documents of its terms. When a pattern matched many, each core marks its share of the terms' documents
    /// in a bitset of the ids (a bitmap per term merged into the union was most of a wide pattern's time), or, when
    /// they hold few documents for the ids' range, sorts them.
    fn docs(&self) -> RoaringBitmap {
        if self.srcs.len() < 64 {
            let mut out = RoaringBitmap::new();
            for s in &self.srcs {
                out |= s.docs();
            }
            return out;
        }
        let max = self.srcs.iter().map(|s| s.bounds.1).max().unwrap_or(0);
        let words = max as usize / 64 + 1;
        let total: usize = self.srcs.iter().map(|s| s.list.len()).sum();
        let each = |s: &Src<'_>, f: &mut dyn FnMut(u32)| s.list.ids().for_each(&mut *f);
        if total < words {
            let mut ids: Vec<u32> = Vec::with_capacity(total);
            for s in &self.srcs {
                each(s, &mut |id| ids.push(id));
            }
            ids.sort_unstable();
            ids.dedup();
            return RoaringBitmap::from_sorted_iter(ids).unwrap_or_default();
        }
        let share = self.srcs.len().div_ceil(rayon::current_num_threads());
        let bits = self
            .srcs
            .par_chunks(share)
            .map(|chunk| {
                let mut bits = vec![0u64; words];
                for s in chunk {
                    each(s, &mut |id| bits[id as usize / 64] |= 1 << (id % 64));
                }
                bits
            })
            .reduce(
                || vec![0u64; words],
                |mut a, b| {
                    for (x, y) in a.iter_mut().zip(b) {
                        *x |= y;
                    }
                    a
                },
            );
        let ids = bits.iter().enumerate().flat_map(|(w, &word)| {
            let mut word = word;
            std::iter::from_fn(move || {
                (word != 0).then(|| {
                    let bit = word.trailing_zeros();
                    word &= word - 1;
                    w as u32 * 64 + bit
                })
            })
        });
        RoaringBitmap::from_sorted_iter(ids).unwrap_or_default()
    }
}

fn ids(p: &Postings<'_>) -> RoaringBitmap {
    RoaringBitmap::from_sorted_iter(p.ids()).unwrap_or_default()
}

impl<'a> Src<'a> {
    fn new(term: String, list: Postings<'a>) -> Self {
        let bounds = list.id_bounds().unwrap_or((u32::MAX, 0));
        Src { term, list, bounds }
    }

    fn docs(&self) -> RoaringBitmap {
        ids(&self.list)
    }
}

/// A term's list read forward (documents asked in ascending order).
struct SrcReader<'a> {
    list: Cursor<'a>,
}

impl SrcReader<'_> {
    /// The occurrences of the entry its cursor is on.
    fn read(&self, is_array: bool, buf: &mut Vec<u32>, out: &mut Vec<(u32, u32)>) {
        buf.clear();
        self.list.append_offsets(buf);
        occurrences(buf, is_array, out);
    }
}

/// A piece's terms read forward. With several terms (a pattern), a heap holds each one's next document, so a
/// document reads only the terms it holds and a term is moved only when the documents asked pass its next one: the
/// cost is each term's list or the documents asked, the smaller, never terms × documents. A term whose first document
/// is past the first one asked goes in the heap at that document, its reader made only when it is reached (no seek, no
/// cursor for the terms a run never gets to).
struct PieceReader<'a> {
    /// The terms with documents in the run, with their first ids (`Src::bounds`).
    lists: Vec<(Postings<'a>, u32)>,
    readers: Vec<Option<SrcReader<'a>>>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
    started: bool,
}

impl<'a> PieceReader<'a> {
    /// The terms with documents in `range` (a walk's run).
    fn new(p: &Piece<'a>, range: (u32, u32)) -> Self {
        let lists: Vec<(Postings<'a>, u32)> = p
            .srcs
            .iter()
            .filter(|s| s.bounds.0 <= range.1 && s.bounds.1 >= range.0)
            .map(|s| (s.list.clone(), s.bounds.0))
            .collect();
        let readers = (0..lists.len()).map(|_| None).collect();
        PieceReader { lists, readers, heap: BinaryHeap::new(), started: false }
    }

    /// Its (array element, position) occurrences in document `d` (asked in ascending order).
    fn occurrences(&mut self, d: u32, is_array: bool, buf: &mut Vec<u32>, out: &mut Vec<(u32, u32)>) {
        if self.lists.len() == 1 {
            let s = self.readers[0].get_or_insert_with(|| SrcReader { list: self.lists[0].0.cursor() });
            if s.list.seek(d) {
                s.read(is_array, buf, out);
            }
            return;
        }
        if !self.started {
            self.started = true;
            for (i, (list, first)) in self.lists.iter().enumerate() {
                if *first >= d {
                    self.heap.push(Reverse((*first, i as u32)));
                    continue;
                }
                let mut r = SrcReader { list: list.cursor() };
                if let Some(id) = r.list.seek_next(d) {
                    self.heap.push(Reverse((id, i as u32)));
                }
                self.readers[i] = Some(r);
            }
        }
        while let Some(&Reverse((id, i))) = self.heap.peek() {
            if id > d {
                break;
            }
            self.heap.pop();
            let fresh = self.readers[i as usize].is_none();
            let s =
                self.readers[i as usize].get_or_insert_with(|| SrcReader { list: self.lists[i as usize].0.cursor() });
            // A reader on `d`'s entry reads it and steps on; one behind (or new) seeks to `d` first.
            let at = if id == d && !fresh { Some(d) } else { s.list.seek_next(d) };
            let next = if at == Some(d) {
                s.read(is_array, buf, out);
                s.list.next_after(d)
            } else {
                at
            };
            if let Some(n) = next {
                self.heap.push(Reverse((n, i)));
            }
        }
    }
}

/// A plan's pieces read forward, from the first document asked, with the buffers each document reuses.
struct PlanReader<'a> {
    pieces: Vec<PieceReader<'a>>,
    last: Option<u32>,
    occ: Vec<Vec<(u32, u32)>>,
    buf: Vec<u32>,
}

impl<'a> PlanReader<'a> {
    fn new(plan: &Plan<'a>, range: (u32, u32)) -> Self {
        let n = plan.pieces.len();
        PlanReader {
            pieces: plan.pieces.iter().map(|p| PieceReader::new(p, range)).collect(),
            last: None,
            occ: vec![Vec::new(); n],
            buf: Vec::new(),
        }
    }
}

/// The readers of one walk over documents in ascending order (the ids in `range`), by term node and field.
struct Pass<'a> {
    readers: HashMap<(usize, usize), PlanReader<'a>>,
    range: (u32, u32),
}

impl<'a> Pass<'a> {
    fn new(range: (u32, u32)) -> Self {
        Pass { readers: HashMap::new(), range }
    }

    fn reader(&mut self, key: (usize, usize), plan: &Plan<'a>) -> &mut PlanReader<'a> {
        let range = self.range;
        self.readers.entry(key).or_insert_with(|| PlanReader::new(plan, range))
    }
}

/// `pattern` (`*`: any run of characters, `?`: one) against `term`.
fn glob(pattern: &[char], term: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    let (mut star, mut mark) = (None::<usize>, 0);
    while t < term.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == term[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            mark = t;
            p += 1;
        } else if let Some(s) = star {
            p = s + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

/// The positions (element, word) of one term in one document, from v31's offset layout (`ts_index::analyze`).
fn occurrences(offs: &[u32], is_array: bool, out: &mut Vec<(u32, u32)>) {
    if !is_array {
        out.extend(offs.iter().filter(|o| **o != 0).map(|o| (0, o - 1)));
        return;
    }
    for (elem, lists) in crate::positions::array_token_positions(&[offs]) {
        for (_, positions) in lists {
            out.extend(positions.into_iter().map(|p| (elem as u32, u32::from(p))));
        }
    }
}

impl<'a> BoolEval<'a> {
    pub fn new(
        ix: &'a Index,
        fields: Vec<BoolField<'a>>,
        default_fields: Vec<usize>,
        meta: Option<&'a MetaLookup<'a>>,
        node: BoolNode,
    ) -> Self {
        let leads = fields.iter().map(|f| if f.ingress { ix.sort.get(&lead_column(&f.name)) } else { None }).collect();
        Self {
            ix,
            node: Box::new(node),
            leads,
            fields,
            default_fields,
            meta,
            plans: RefCell::new(HashMap::new()),
            term_docs: RefCell::new(HashMap::new()),
            cased: RefCell::new(HashSet::new()),
            lead: RefCell::new(HashSet::new()),
            budget: None,
            within: None,
        }
    }

    /// Walks only the documents of `within` (a filter's candidates, the ones the rest of the filter left): the matches
    /// that need positions (NEAR, phrases, frequencies, case, first paragraphs) are looked for there only.
    pub fn set_within(&mut self, within: &'a RoaringBitmap) {
        self.within = Some(within);
    }

    /// Stops the walks over documents when `budget` is spent (v31 `search_cutoff_ms`: what was found is kept, the
    /// search says `search_cutoff`).
    pub fn set_budget(&mut self, budget: &'a crate::budget::Budget) {
        self.budget = Some(budget);
    }

    /// The query's words outside NOT for `q`'s text match (`text::word_text_match_scores`): each word of a word or a
    /// phrase, with its terms' lists in each field it is searched in (a pattern's matches; a `caseSensitive:` word's
    /// spellings in the field as written; an `ingress:` word with the field's first-paragraph ends).
    pub fn rank_words(&self) -> Result<Vec<RankWord<'a>>, String> {
        let mut leaves = Vec::new();
        let fields = self.default_fields.clone();
        self.positive_leaves(&self.node, &fields, false, &mut leaves);
        let mut out = Vec::new();
        for (leaf, fis) in leaves {
            let BoolNode::Term { text, phrase } = leaf else { continue };
            let lead = self.lead.borrow().contains(&(std::ptr::from_ref::<BoolNode>(leaf) as usize));
            // A phrase's k-th word is the k-th piece in each field.
            let mut words: Vec<RankWord<'a>> = Vec::new();
            for fi in fis {
                let plan = self.plan(leaf, text, *phrase, fi)?;
                for (k, piece) in plan.pieces.iter().enumerate() {
                    if words.len() <= k {
                        words.push(RankWord::default());
                    }
                    let lists: Vec<Postings<'a>> = piece.srcs.iter().map(|s| s.list.clone()).collect();
                    if !lists.is_empty() {
                        words[k].per_field.push(RankTerms {
                            field: self.fields[fi].name.clone(),
                            lists,
                            lead: if lead { self.leads[fi] } else { None },
                        });
                    }
                }
            }
            out.extend(words.into_iter().filter(|w| !w.per_field.is_empty()));
        }
        Ok(out)
    }

    /// Field name → the terms of the words and phrases outside NOT that the field holds (the ones a wildcard
    /// matches included): what a hit highlights.
    pub fn highlight_terms(&self) -> Result<BoolHighlight, String> {
        let mut leaves = Vec::new();
        let fields = self.default_fields.clone();
        self.positive_leaves(&self.node, &fields, false, &mut leaves);
        let mut out = BoolHighlight::default();
        // What is searched anywhere in a field, and what only in its first paragraph.
        let mut anywhere: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut lead: HashMap<String, BTreeSet<String>> = HashMap::new();
        for (leaf, fields) in leaves {
            let BoolNode::Term { text, phrase } = leaf else { continue };
            let at = std::ptr::from_ref::<BoolNode>(leaf) as usize;
            let cased = self.cased.borrow().contains(&at);
            let in_lead = self.lead.borrow().contains(&at);
            for fi in fields {
                let plan = self.plan(leaf, text, *phrase, fi)?;
                let name = self.fields[fi].name.clone();
                let terms: Vec<String> =
                    plan.pieces.iter().flat_map(|p| p.terms().into_iter().map(str::to_string)).collect();
                if cased { &mut out.spellings } else { &mut out.terms }
                    .entry(name.clone())
                    .or_default()
                    .extend(terms.iter().cloned());
                if in_lead { &mut lead } else { &mut anywhere }.entry(name).or_default().extend(terms);
            }
        }
        for (name, set) in lead {
            let only: BTreeSet<String> = match anywhere.get(&name) {
                Some(a) => set.difference(a).cloned().collect(),
                None => set,
            };
            if !only.is_empty() {
                out.lead_only.insert(name, only);
            }
        }
        out.terms.retain(|_, v| !v.is_empty());
        out.spellings.retain(|_, v| !v.is_empty());
        Ok(out)
    }

    /// The words and phrases outside NOT as plain text (wildcards dropped): what the highlighter reads as the
    /// query of a boolean search without `q`.
    pub fn highlight_query(&self) -> String {
        let mut leaves = Vec::new();
        let fields = self.default_fields.clone();
        self.positive_leaves(&self.node, &fields, false, &mut leaves);
        let words: Vec<String> = leaves
            .iter()
            .filter_map(|(n, _)| match n {
                BoolNode::Term { text, .. } => Some(text.replace(['*', '?'], " ")),
                _ => None,
            })
            .collect();
        words.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The words and phrases outside NOT, each with the fields it searches.
    fn positive_leaves<'n>(
        &self,
        node: &'n BoolNode,
        fields: &[usize],
        negated: bool,
        out: &mut Vec<(&'n BoolNode, Vec<usize>)>,
    ) {
        match node {
            BoolNode::Term { .. } => {
                if !negated {
                    out.push((node, fields.to_vec()));
                }
            }
            BoolNode::And(kids) | BoolNode::Or(kids) => {
                for k in kids {
                    self.positive_leaves(k, fields, negated, out);
                }
            }
            BoolNode::Not(n) => self.positive_leaves(n, fields, !negated, out),
            BoolNode::Near { left, right, .. } => {
                self.positive_leaves(left, fields, negated, out);
                self.positive_leaves(right, fields, negated, out);
            }
            BoolNode::Freq { node: n, .. } => self.positive_leaves(n, fields, negated, out),
            BoolNode::CaseSensitive(n) => {
                self.mark(&self.cased, n);
                self.positive_leaves(n, &self.case_fields(fields), negated, out);
            }
            BoolNode::Field { field, node: n } => {
                if let Some(fi) = self.field_index(field) {
                    self.positive_leaves(n, &[fi], negated, out);
                } else if field == INGRESS {
                    self.mark(&self.lead, n);
                    let fields: Vec<usize> = (0..self.fields.len()).filter(|fi| self.fields[*fi].ingress).collect();
                    self.positive_leaves(n, &fields, negated, out);
                }
            }
        }
    }

    /// A term's documents in one field (computed once per term and field).
    fn term_docs(&self, node: &BoolNode, text: &str, phrase: bool, fi: usize) -> Result<RoaringBitmap, String> {
        let key = (std::ptr::from_ref::<BoolNode>(node) as usize, fi);
        if let Some(d) = self.term_docs.borrow().get(&key) {
            return Ok(d.clone());
        }
        let plan = self.plan(node, text, phrase, fi)?;
        let d = self.plan_docs(node, &plan, fi);
        self.term_docs.borrow_mut().insert(key, d.clone());
        Ok(d)
    }

    /// The documents `node` matches.
    pub fn docs(&self) -> Result<RoaringBitmap, String> {
        let fields = self.default_fields.clone();
        self.docs_in(&self.node, &fields)
    }

    /// The names of the fields searched when a query names none.
    pub fn default_field_names(&self) -> Vec<String> {
        self.default_fields.iter().map(|fi| self.fields[*fi].name.clone()).collect()
    }

    fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    fn text_field(&self, fi: usize) -> Option<&'a TextField> {
        self.ix.text.get(&self.fields[fi].name)
    }

    fn opts(&self, fi: usize, stem: bool) -> TokenizerOptions<'_> {
        let f = &self.fields[fi];
        TokenizerOptions {
            normalize: true,
            locale: &f.locale,
            symbols_to_index: &f.symbols,
            separators: &f.separators,
            stemmer: if stem { f.stemmer } else { None },
            ..Default::default()
        }
    }

    /// The term's plan in field `fi` (built once per term and field).
    fn plan(&self, node: &BoolNode, text: &str, phrase: bool, fi: usize) -> Result<Arc<Plan<'a>>, String> {
        let key = (std::ptr::from_ref::<BoolNode>(node) as usize, fi);
        if let Some(p) = self.plans.borrow().get(&key) {
            return Ok(Arc::clone(p));
        }
        let cased = self.cased.borrow().contains(&key.0);
        let mut plan =
            if cased { self.build_cased_plan(text, phrase, fi)? } else { self.build_plan(text, phrase, fi)? };
        plan.lead = self.lead.borrow().contains(&key.0);
        let plan = Arc::new(plan);
        self.plans.borrow_mut().insert(key, Arc::clone(&plan));
        Ok(plan)
    }

    fn build_plan(&self, text: &str, phrase: bool, fi: usize) -> Result<Plan<'a>, String> {
        let Some(tf) = self.text_field(fi) else { return Ok(Plan::default()) };
        let words: Vec<&str> = if phrase { text.split_whitespace().collect() } else { vec![text] };
        let mut pieces = Vec::new();
        for word in words {
            if word.contains(['*', '?']) {
                let srcs = self
                    .expand(tf, word, fi, false)?
                    .into_iter()
                    .map(|(t, list)| Src::new(t.to_string(), list))
                    .collect();
                pieces.push(Piece { srcs });
                continue;
            }
            for t in tokenize(word, self.opts(fi, true)).unwrap_or_default() {
                let postings = tf.get(&t);
                pieces.push(Piece::word(t, postings));
            }
        }
        Ok(Plan { pieces, lead: false })
    }

    /// Adds the words and phrases under `node` to `set` (`cased`, `lead`).
    fn mark(&self, set: &RefCell<HashSet<usize>>, node: &BoolNode) {
        match node {
            BoolNode::Term { .. } => {
                set.borrow_mut().insert(std::ptr::from_ref::<BoolNode>(node) as usize);
            }
            BoolNode::And(kids) | BoolNode::Or(kids) => kids.iter().for_each(|k| self.mark(set, k)),
            BoolNode::Near { left, right, .. } => {
                self.mark(set, left);
                self.mark(set, right);
            }
            BoolNode::Not(n)
            | BoolNode::Freq { node: n, .. }
            | BoolNode::Field { node: n, .. }
            | BoolNode::CaseSensitive(n) => self.mark(set, n),
        }
    }

    /// `ingress:`: the fields whose first paragraph it searches, an error when there are none.
    fn ingress_scope(&self, node: &BoolNode) -> Result<Vec<usize>, String> {
        self.mark(&self.lead, node);
        let fields: Vec<usize> = (0..self.fields.len()).filter(|fi| self.fields[*fi].ingress).collect();
        if fields.is_empty() {
            return Err(
                "`ingress:` needs a field with `\"ingress\": true` (the body whose first paragraph it searches)."
                    .into(),
            );
        }
        Ok(fields)
    }

    /// The fields of `fields` that keep case.
    fn case_fields(&self, fields: &[usize]) -> Vec<usize> {
        fields.iter().copied().filter(|fi| self.fields[*fi].case_sensitive).collect()
    }

    /// `caseSensitive:` over `fields`: the ones that keep case, an error when none does.
    fn case_scope(&self, node: &BoolNode, fields: &[usize]) -> Result<Vec<usize>, String> {
        self.mark(&self.cased, node);
        let kept = self.case_fields(fields);
        if kept.is_empty() {
            let names: Vec<&str> = fields.iter().map(|fi| self.fields[*fi].name.as_str()).collect();
            return Err(format!(
                "`caseSensitive:` needs a field with `\"case_sensitive\": true`; none of `{}` has it.",
                names.join("`, `")
            ));
        }
        Ok(kept)
    }

    /// A term inside `caseSensitive:` in field `fi`: its words' spellings looked up in the field as written
    /// (`ts_index::analyze::CASE_SUFFIX`), a pattern matched against the spellings.
    fn build_cased_plan(&self, text: &str, phrase: bool, fi: usize) -> Result<Plan<'a>, String> {
        let f = &self.fields[fi];
        if !f.case_sensitive {
            return Err(format!("`caseSensitive:` needs `\"case_sensitive\": true` on field `{}`.", f.name));
        }
        // None: the field holds no words yet.
        let Some(ctf) = self.ix.text.get(&case_field(&f.name)) else { return Ok(Plan::default()) };
        let words: Vec<&str> = if phrase { text.split_whitespace().collect() } else { vec![text] };
        let mut pieces = Vec::new();
        for word in words {
            if word.contains(['*', '?']) {
                let srcs = self
                    .expand(ctf, word, fi, true)?
                    .into_iter()
                    .map(|(t, list)| Src::new(t.to_string(), list))
                    .collect();
                pieces.push(Piece { srcs });
                continue;
            }
            for spelling in self.spellings(word, fi) {
                let list = ctf.get(&spelling);
                pieces.push(Piece::word(spelling, list));
            }
        }
        Ok(Plan { pieces, lead: false })
    }

    /// The spellings of `word` as field `fi` keeps them as written: its tokens' letters and digits with their case
    /// (`ts_index::analyze::cased_form`), unstemmed.
    fn spellings(&self, word: &str, fi: usize) -> Vec<String> {
        let Ok(tok) = Tokenizer::new(word, self.opts(fi, false)) else { return Vec::new() };
        tok.filter_map(|t| word.get(t.start..=t.end).map(|o| cased_form(o, &self.fields[fi].symbols)))
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// The postings of the terms `word` (with `*`/`?`) matches in `tf`: the field's terms, or with `cased` the
    /// spellings of the field as written (the pattern's letters keep their case).
    fn expand(
        &self,
        tf: &'a TextField,
        word: &str,
        fi: usize,
        cased: bool,
    ) -> Result<Vec<(&'a str, Postings<'a>)>, String> {
        // Each literal run normalized as the field normalizes it (or as written), unstemmed; it has to stay one piece
        // of a word.
        let mut pattern: Vec<char> = Vec::new();
        let mut literal = String::new();
        let flush = |literal: &mut String, pattern: &mut Vec<char>| -> Result<(), String> {
            if literal.is_empty() {
                return Ok(());
            }
            let toks = if cased {
                self.spellings(literal, fi)
            } else {
                tokenize(literal, self.opts(fi, false)).unwrap_or_default()
            };
            if toks.len() > 1 {
                return Err(format!(
                    "`{word}`: a word with `*` or `?` cannot hold a separator; quote the words apart (\"a b*\")."
                ));
            }
            pattern.extend(toks.concat().chars());
            literal.clear();
            Ok(())
        };
        for c in word.chars() {
            if c == '*' || c == '?' {
                flush(&mut literal, &mut pattern)?;
                if !(c == '*' && pattern.last() == Some(&'*')) {
                    pattern.push(c);
                }
            } else {
                literal.push(c);
            }
        }
        flush(&mut literal, &mut pattern)?;
        if pattern.iter().all(|c| *c == '*') {
            return Err(format!("`{word}` matches every word; give it some letters."));
        }
        let prefix: String = pattern.iter().take_while(|c| **c != '*' && **c != '?').collect();
        let only_trailing_star = pattern.len() == prefix.chars().count() + 1 && pattern.last() == Some(&'*');
        // The terms of [from, to) under the prefix that the pattern matches; postings only for those.
        // Stops with the search's time budget (a leading `*` walks the whole dictionary: `search_cutoff_ms` cuts it
        // as it cuts the walks over documents), the clock read every 1024 terms.
        let budget = self.budget;
        let walk_range = |from: &str, to: Option<&str>| -> Vec<(&'a str, Postings<'a>)> {
            let (mut out, mut chars) = (Vec::new(), Vec::new());
            let mut walk = tf.walk(from);
            let mut seen = 0u32;
            while let Some(term) = walk.next_term() {
                if to.is_some_and(|t| term >= t) || !term.starts_with(prefix.as_str()) {
                    break;
                }
                seen = seen.wrapping_add(1);
                if seen.is_multiple_of(1024) && budget.is_some_and(|b| b.tick(1)) {
                    break;
                }
                if !only_trailing_star {
                    chars.clear();
                    chars.extend(term.chars());
                    if !glob(&pattern, &chars) {
                        continue;
                    }
                }
                if let Some(p) = walk.postings() {
                    out.push((term, p));
                }
            }
            out
        };
        // A leading wildcard walks the whole dictionary: by ranges on every core, as the typo walk does.
        Ok(if prefix.is_empty() { crate::text::walk_dictionary(tf, walk_range) } else { walk_range(&prefix, None) })
    }

    fn docs_in(&self, node: &BoolNode, fields: &[usize]) -> Result<RoaringBitmap, String> {
        Ok(match node {
            BoolNode::Term { text, phrase } => {
                let mut out = RoaringBitmap::new();
                for &fi in fields {
                    out |= self.term_docs(node, text, *phrase, fi)?;
                }
                out
            }
            BoolNode::Or(kids) => {
                let mut out = RoaringBitmap::new();
                for k in kids {
                    out |= self.docs_in(k, fields)?;
                }
                out
            }
            BoolNode::And(kids) => {
                let (neg, pos): (Vec<&BoolNode>, Vec<&BoolNode>) =
                    kids.iter().partition(|k| matches!(k, BoolNode::Not(_)));
                let mut acc = if pos.is_empty() { self.ix.seq_ids.clone() } else { RoaringBitmap::new() };
                for (i, k) in pos.iter().enumerate() {
                    let d = self.docs_in(k, fields)?;
                    acc = if i == 0 { d } else { acc & d };
                    if acc.is_empty() {
                        return Ok(acc);
                    }
                }
                for k in neg {
                    let BoolNode::Not(inner) = k else { unreachable!("partitioned") };
                    acc -= self.docs_in(inner, fields)?;
                }
                acc
            }
            BoolNode::Not(inner) => &self.ix.seq_ids - &self.docs_in(inner, fields)?,
            BoolNode::Near { left, right, distance, ordered } => {
                let cand = self.docs_in(left, fields)? & self.docs_in(right, fields)?;
                let ctx = self.walk_ctx(node, fields)?;
                ctx.walk(&cand, |d, pass| {
                    let (a, b) = (ctx.spans(left, d, fields, pass), ctx.spans(right, d, fields, pass));
                    !near_pairs(&a, &b, *distance, *ordered, true).is_empty()
                })
            }
            BoolNode::Freq { node: inner, min, max } => {
                let cand = self.docs_in(inner, fields)?;
                let ctx = self.walk_ctx(inner, fields)?;
                ctx.walk(&cand, |d, pass| {
                    let n = ctx.spans(inner, d, fields, pass).len() as u32;
                    n >= *min && max.is_none_or(|m| n <= m)
                })
            }
            BoolNode::Field { field, node: inner } => match self.field_index(field) {
                Some(fi) => self.docs_in(inner, &[fi])?,
                None if field == INGRESS => {
                    let fields = self.ingress_scope(inner)?;
                    self.docs_in(inner, &fields)?
                }
                None => self.meta_docs(field, inner)?,
            },
            BoolNode::CaseSensitive(inner) => {
                let fields = self.case_scope(inner, fields)?;
                self.docs_in(inner, &fields)?
            }
        })
    }

    /// A metadata field's operand: its words and phrases are values, combined by AND, OR and NOT.
    fn meta_docs(&self, field: &str, node: &BoolNode) -> Result<RoaringBitmap, String> {
        let Some(meta) = self.meta else { return Err(format!("Unknown field `{field}`.")) };
        Ok(match node {
            BoolNode::Term { text, .. } => meta(field, text)?,
            BoolNode::Or(kids) => {
                let mut out = RoaringBitmap::new();
                for k in kids {
                    out |= self.meta_docs(field, k)?;
                }
                out
            }
            BoolNode::And(kids) => {
                let mut acc: Option<RoaringBitmap> = None;
                for k in kids {
                    let d = match k {
                        BoolNode::Not(inner) => &self.ix.seq_ids - &self.meta_docs(field, inner)?,
                        other => self.meta_docs(field, other)?,
                    };
                    acc = Some(match acc {
                        None => d,
                        Some(a) => a & d,
                    });
                }
                acc.unwrap_or_default()
            }
            BoolNode::Not(inner) => &self.ix.seq_ids - &self.meta_docs(field, inner)?,
            _ => return Err(format!("`{field}:` takes values, OR, AND and NOT, not word positions.")),
        })
    }

    /// The documents of a term's plan in one field: a word's lists, or the documents holding a phrase's words in a
    /// row; in the first paragraph for `lead`.
    fn plan_docs(&self, node: &BoolNode, plan: &Arc<Plan<'a>>, fi: usize) -> RoaringBitmap {
        let is_array = self.fields[fi].is_array;
        let mut cand: Option<RoaringBitmap> = None;
        for p in &plan.pieces {
            let d = p.docs();
            cand = Some(match cand {
                None => d,
                Some(c) => c & d,
            });
            if cand.as_ref().is_some_and(RoaringBitmap::is_empty) {
                return RoaringBitmap::new();
            }
        }
        let Some(cand) = cand else { return RoaringBitmap::new() };
        if plan.pieces.len() == 1 && !plan.lead {
            return cand;
        }
        let key = (std::ptr::from_ref::<BoolNode>(node) as usize, fi);
        let ctx = self.ctx_with(HashMap::from([(key, Arc::clone(plan))]));
        ctx.walk(&cand, |d, pass| {
            // A word in a document that is all first paragraph needs no positions.
            if plan.pieces.len() == 1 && !is_array && ctx.lead_end(fi, d).is_none() {
                return true;
            }
            let range = pass.range;
            !ctx.plan_spans(pass.reader(key, plan), plan, fi, d, range).is_empty()
        })
    }

    /// The plans of the words and phrases under `node` (searched in `fields`), built, for a walk over documents.
    fn prepare(
        &self,
        node: &BoolNode,
        fields: &[usize],
        plans: &mut HashMap<(usize, usize), Arc<Plan<'a>>>,
    ) -> Result<(), String> {
        match node {
            BoolNode::Term { text, phrase } => {
                for &fi in fields {
                    plans.insert(
                        (std::ptr::from_ref::<BoolNode>(node) as usize, fi),
                        self.plan(node, text, *phrase, fi)?,
                    );
                }
            }
            BoolNode::Or(kids) => {
                for k in kids {
                    self.prepare(k, fields, plans)?;
                }
            }
            BoolNode::Near { left, right, .. } => {
                self.prepare(left, fields, plans)?;
                self.prepare(right, fields, plans)?;
            }
            BoolNode::Field { field, node: inner } => match self.field_index(field) {
                Some(fi) => self.prepare(inner, &[fi], plans)?,
                None if field == INGRESS => {
                    let fields = self.ingress_scope(inner)?;
                    self.prepare(inner, &fields, plans)?;
                }
                None => {
                    return Err(format!("`{field}:` has no word positions; it cannot be inside NEAR or a frequency."));
                }
            },
            BoolNode::CaseSensitive(inner) => {
                let fields = self.case_scope(inner, fields)?;
                self.prepare(inner, &fields, plans)?;
            }
            _ => return Err("NEAR and a frequency take words, phrases, OR groups and NEARs.".into()),
        }
        Ok(())
    }

    /// A walk over documents for `node` (in `fields`), its plans built.
    fn walk_ctx(&self, node: &BoolNode, fields: &[usize]) -> Result<WalkCtx<'a>, String> {
        let mut plans = HashMap::new();
        self.prepare(node, fields, &mut plans)?;
        Ok(self.ctx_with(plans))
    }

    fn ctx_with(&self, plans: HashMap<(usize, usize), Arc<Plan<'a>>>) -> WalkCtx<'a> {
        WalkCtx {
            plans,
            names: self.fields.iter().map(|f| f.name.clone()).collect(),
            is_array: self.fields.iter().map(|f| f.is_array).collect(),
            case_sensitive: self.fields.iter().map(|f| f.case_sensitive).collect(),
            ingress: (0..self.fields.len()).filter(|fi| self.fields[*fi].ingress).collect(),
            leads: self.leads.clone(),
            budget: self.budget,
            within: self.within,
        }
    }
}

/// What a walk over documents reads, shared by its threads: the plans of the words and phrases (built before, by
/// `BoolEval::prepare`, which also turned away what has no positions) and each field's layout.
struct WalkCtx<'a> {
    plans: HashMap<(usize, usize), Arc<Plan<'a>>>,
    names: Vec<String>,
    is_array: Vec<bool>,
    case_sensitive: Vec<bool>,
    ingress: Vec<usize>,
    leads: Vec<Option<&'a SortColumn>>,
    budget: Option<&'a crate::budget::Budget>,
    within: Option<&'a RoaringBitmap>,
}

impl<'a> WalkCtx<'a> {
    /// The documents of `cand` that `keep` accepts. Each walk reads the documents in ascending order with readers of
    /// its own; a big candidate set is split in runs walked on every core. Stops when the budget is spent.
    fn walk(&self, cand: &RoaringBitmap, keep: impl Fn(u32, &mut Pass<'a>) -> bool + Sync) -> RoaringBitmap {
        let narrowed;
        let cand = match self.within {
            Some(w) => {
                narrowed = cand & w;
                &narrowed
            }
            None => cand,
        };
        // The budget's clock read every 1024 documents of each run (a shared counter bumped per document by every
        // thread was contended).
        let run = |range: (u32, u32), ids: &mut dyn Iterator<Item = u32>| {
            let (mut out, mut pass) = (RoaringBitmap::new(), Pass::new(range));
            for (i, d) in ids.enumerate() {
                if i.is_multiple_of(1024) && self.budget.is_some_and(|b| b.tick(1)) {
                    break;
                }
                if keep(d, &mut pass) {
                    out.insert(d);
                }
            }
            out
        };
        const RUN: usize = 2048;
        let n = cand.len() as usize;
        let (Some(lo), Some(hi)) = (cand.min(), cand.max()) else { return RoaringBitmap::new() };
        if n < 2 * RUN {
            return run((lo, hi), &mut cand.iter());
        }
        // A run per core: a run sets up the readers of the terms in its range, each run's terms once.
        let size = n.div_ceil(rayon::current_num_threads()).max(RUN);
        let ids: Vec<u32> = cand.iter().collect();
        ids.par_chunks(size)
            .map(|c| run((c[0], c[c.len() - 1]), &mut c.iter().copied()))
            .reduce(RoaringBitmap::new, |a, b| a | b)
    }

    /// Where document `d`'s first paragraph in field `fi` ends (the first token past it), None when it is all one.
    fn lead_end(&self, fi: usize, d: u32) -> Option<u32> {
        self.leads[fi].and_then(|c| c.get(d)).map(|e| e as u32)
    }

    /// Where a term's plan matches in document `d`: a word's positions, or the runs of a phrase's words. Each
    /// position holds one word, so the spans come out distinct.
    fn plan_spans(
        &self,
        reader: &mut PlanReader<'a>,
        plan: &Plan<'a>,
        fi: usize,
        d: u32,
        range: (u32, u32),
    ) -> Vec<Span> {
        let is_array = self.is_array[fi];
        if reader.last.is_some_and(|l| d < l) {
            *reader = PlanReader::new(plan, range);
        }
        reader.last = Some(d);
        let PlanReader { pieces, occ, buf, .. } = reader;
        // A piece missing from `d` ends it; the pieces not read catch up at the next document (readers seek).
        for (p, o) in pieces.iter_mut().zip(occ.iter_mut()) {
            o.clear();
            p.occurrences(d, is_array, buf, o);
            if o.is_empty() {
                return Vec::new();
            }
        }
        let Some((first, rest)) = occ.split_first_mut() else { return Vec::new() };
        for o in rest.iter_mut() {
            o.sort_unstable();
        }
        let mut out: Vec<Span> = first
            .iter()
            .filter(|(e, p)| rest.iter().enumerate().all(|(k, o)| o.binary_search(&(*e, p + 1 + k as u32)).is_ok()))
            .map(|(e, p)| Span { field: fi, elem: *e, start: *p, end: p + rest.len() as u32 })
            .collect();
        if plan.lead {
            match (is_array, self.lead_end(fi, d)) {
                (true, _) => out.retain(|s| s.elem == 0),
                (false, Some(end)) => out.retain(|s| s.end < end),
                (false, None) => {}
            }
        }
        out
    }

    /// Where `node` matches in document `d` (words, phrases, OR groups, NEARs, with a field prefix).
    fn spans(&self, node: &BoolNode, d: u32, fields: &[usize], pass: &mut Pass<'a>) -> Vec<Span> {
        match node {
            BoolNode::Term { .. } => {
                let mut out = Vec::new();
                for &fi in fields {
                    let key = (std::ptr::from_ref::<BoolNode>(node) as usize, fi);
                    let Some(plan) = self.plans.get(&key) else { continue };
                    let range = pass.range;
                    out.extend(self.plan_spans(pass.reader(key, plan), plan, fi, d, range));
                }
                out
            }
            BoolNode::Or(kids) => {
                let mut out = Vec::new();
                for k in kids {
                    out.extend(self.spans(k, d, fields, pass));
                }
                out.sort_unstable_by_key(|s| (s.field, s.elem, s.start, s.end));
                out.dedup();
                out
            }
            BoolNode::Near { left, right, distance, ordered } => {
                let (a, b) = (self.spans(left, d, fields, pass), self.spans(right, d, fields, pass));
                near_pairs(&a, &b, *distance, *ordered, false)
            }
            BoolNode::Field { field, node: inner } => match self.names.iter().position(|n| n == field) {
                Some(fi) => self.spans(inner, d, &[fi], pass),
                None => self.spans(inner, d, &self.ingress, pass),
            },
            BoolNode::CaseSensitive(inner) => {
                let kept: Vec<usize> = fields.iter().copied().filter(|fi| self.case_sensitive[*fi]).collect();
                self.spans(inner, d, &kept, pass)
            }
            // `prepare` turned the rest away.
            _ => Vec::new(),
        }
    }
}

/// The spans joining one of `a` and one of `b` in the same field and element, `b` within `distance` words of `a`
/// (after it with `ordered`), the two not overlapping; with `first_only`, stops at the first. `b` is sorted once and
/// each `x` of `a` reads only the window of `b` that can be within `distance` of it: pairs of two common words in a
/// long text were |a|×|b| comparisons per document.
fn near_pairs(a: &[Span], b: &[Span], distance: u32, ordered: bool, first_only: bool) -> Vec<Span> {
    let mut out = Vec::new();
    if a.is_empty() || b.is_empty() {
        return out;
    }
    let mut bs: Vec<&Span> = b.iter().collect();
    bs.sort_unstable_by_key(|s| (s.field, s.elem, s.start));
    // A span of `b` ending within `distance` before `x` starts at most this much before `x`.
    let longest = b.iter().map(|s| s.end - s.start).max().unwrap_or(0);
    for x in a {
        let from = if ordered {
            x.end.saturating_add(1)
        } else {
            x.start.saturating_sub(distance.saturating_add(longest).saturating_add(1))
        };
        let to = x.end.saturating_add(distance);
        let lo = bs.partition_point(|y| (y.field, y.elem, y.start) < (x.field, x.elem, from));
        for y in &bs[lo..] {
            if (y.field, y.elem) != (x.field, x.elem) || y.start > to {
                break;
            }
            let gap = if y.start > x.end {
                y.start - x.end
            } else if !ordered && x.start > y.end {
                x.start - y.end
            } else {
                continue;
            };
            if gap <= distance {
                out.push(Span { field: x.field, elem: x.elem, start: x.start.min(y.start), end: x.end.max(y.end) });
                if first_only {
                    return out;
                }
            }
        }
    }
    out.sort_unstable_by_key(|s| (s.field, s.elem, s.start, s.end));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Walks over many documents (runs on every core, patterns' terms read through the heap) find what the words'
    /// positions say: NEAR, ONEAR, phrases of patterns and frequencies, against a plain reading of each document.
    #[test]
    fn walks_over_many_documents_find_what_positions_say() {
        use ts_schema::{Field, types};
        let mut text = Field::new("text", types::STRING, false);
        text.index = true;
        let mut tags = Field::new("tags", types::STRING_ARRAY, false);
        tags.index = true;
        let schema = vec![text, tags];
        let settings = ts_index::IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let vocab: Vec<String> = (0..300).map(|i| format!("{}{}x", ["al", "be", "ca", "da", "ex"][i % 5], i)).collect();
        let mut rnd = crate::xorshift(0x5EED_B001u64);
        let mut ix = Index::new();
        // Per document: its fields, each a list of elements (one for the text), each a list of words.
        let mut docs: Vec<[Vec<Vec<String>>; 2]> = Vec::new();
        for id in 0..20_000u32 {
            let words = |rnd: &mut dyn FnMut(u64) -> u64, n: u64| {
                (0..n).map(|_| vocab[rnd(vocab.len() as u64) as usize].clone()).collect::<Vec<_>>()
            };
            let n = rnd(40);
            let mut t = words(&mut rnd, n);
            // A word of its own in one document of 97: a pattern of many terms with one document each.
            if id % 97 == 0 {
                let at = rnd(t.len() as u64 + 1) as usize;
                t.insert(at, format!("rare{id}x"));
            }
            let tg: Vec<Vec<String>> = (0..rnd(3))
                .map(|_| {
                    let n = 1 + rnd(4);
                    words(&mut rnd, n)
                })
                .collect();
            let doc =
                serde_json::json!({"text": t.join(" "), "tags": tg.iter().map(|e| e.join(" ")).collect::<Vec<_>>()});
            ix.insert(id, doc.as_object().expect("object"), &schema, 0, false, &settings);
            docs.push([vec![t], tg]);
        }
        let field = |name: &str, is_array: bool| BoolField {
            name: name.into(),
            is_array,
            locale: String::new(),
            symbols: Vec::new(),
            separators: Vec::new(),
            stemmer: None,
            case_sensitive: false,
            ingress: false,
        };
        let eval = |query: &str| {
            BoolEval::new(
                &ix,
                vec![field("text", false), field("tags", true)],
                vec![0, 1],
                None,
                ts_query::boolean::parse(query, &|_| true).expect("parses"),
            )
        };
        let m = |p: &str, w: &str| glob(&p.chars().collect::<Vec<_>>(), &w.chars().collect::<Vec<_>>());
        // The documents where `pred(element words)` holds in some element of some field.
        let brute = |pred: &dyn Fn(&[String]) -> bool| -> RoaringBitmap {
            docs.iter()
                .enumerate()
                .filter(|(_, fs)| fs.iter().flatten().any(|e| pred(e)))
                .map(|(i, _)| i as u32)
                .collect()
        };
        let near = |a: &'static str, b: &'static str, dist: usize, ordered: bool| {
            move |e: &[String]| {
                (0..e.len()).any(|i| {
                    m(a, &e[i])
                        && (0..e.len()).any(|j| {
                            j != i
                                && m(b, &e[j])
                                && if ordered { j > i && j - i <= dist } else { i.abs_diff(j) <= dist }
                        })
                })
            }
        };
        let q = |query: &str| eval(query).docs().expect("evaluates");
        let cases: Vec<(&str, RoaringBitmap)> = vec![
            ("al* NEAR/3 be*", brute(&near("al*", "be*", 3, false))),
            ("al* ONEAR/3 be*", brute(&near("al*", "be*", 3, true))),
            ("*5x NEAR/2 ca*", brute(&near("*5x", "ca*", 2, false))),
            ("al1?x NEAR/5 *x", brute(&near("al1?x", "*x", 5, false))),
            ("\"al* be*\"", brute(&|e: &[String]| e.windows(2).any(|w| m("al*", &w[0]) && m("be*", &w[1])))),
            (
                "\"*0x ex* ca*\"",
                brute(&|e: &[String]| e.windows(3).any(|w| m("*0x", &w[0]) && m("ex*", &w[1]) && m("ca*", &w[2]))),
            ),
            ("rare* NEAR/3 al*", brute(&near("rare*", "al*", 3, false))),
            ("rare*", brute(&|e: &[String]| e.iter().any(|w| m("rare*", w)))),
        ];
        for (query, want) in &cases {
            let got = q(query);
            assert!(got.len() > 100, "{query}: a walk over many documents ({})", got.len());
            if &got != want {
                let extra: Vec<u32> = (&got - want).iter().take(2).collect();
                let missing: Vec<u32> = (want - &got).iter().take(2).collect();
                panic!(
                    "{query}: extra {extra:?} {:?}, missing {missing:?} {:?}",
                    extra.iter().map(|d| &docs[*d as usize]).collect::<Vec<_>>(),
                    missing.iter().map(|d| &docs[*d as usize]).collect::<Vec<_>>()
                );
            }
        }
        // A frequency counts the positions over both fields.
        let count = |p: &str, fs: &[Vec<Vec<String>>; 2]| fs.iter().flatten().flatten().filter(|w| m(p, w)).count();
        let want: RoaringBitmap =
            docs.iter().enumerate().filter(|(_, fs)| count("al*", fs) >= 4).map(|(i, _)| i as u32).collect();
        assert_eq!(q("al*{4,}"), want);
        let want: RoaringBitmap = docs
            .iter()
            .enumerate()
            .filter(|(_, fs)| (1..=2).contains(&count("*7x", fs)))
            .map(|(i, _)| i as u32)
            .collect();
        assert_eq!(q("*7x{1,2}"), want);
    }

    #[test]
    fn glob_matches_like_shell_patterns() {
        let g = |p: &str, t: &str| glob(&p.chars().collect::<Vec<_>>(), &t.chars().collect::<Vec<_>>());
        assert!(g("universit*", "university"));
        assert!(g("universit*", "universities"));
        assert!(!g("universit*", "univers"));
        assert!(g("colo?r", "colour"));
        assert!(!g("colo?r", "color"));
        assert!(g("*ing", "sailing"));
        assert!(g("s*l*g", "sailing"));
        assert!(!g("s*l*g", "sailboat"));
        assert!(g("a*", "a"));
    }

    #[test]
    fn near_counts_words_between() {
        let s = |start, end| Span { field: 0, elem: 0, start, end };
        // "a x b": b is 2 words after a.
        assert!(!near_pairs(&[s(0, 0)], &[s(2, 2)], 2, false, true).is_empty());
        assert!(near_pairs(&[s(0, 0)], &[s(2, 2)], 1, false, true).is_empty());
        // ONEAR keeps the order.
        assert!(near_pairs(&[s(2, 2)], &[s(0, 0)], 5, true, true).is_empty());
        assert!(!near_pairs(&[s(2, 2)], &[s(0, 0)], 5, false, true).is_empty());
        // A phrase "c d" at 3..4 and a word at 6: 2 apart.
        assert!(!near_pairs(&[s(3, 4)], &[s(6, 6)], 2, true, true).is_empty());
        // Overlapping spans are not near each other.
        assert!(near_pairs(&[s(3, 4)], &[s(4, 4)], 5, false, true).is_empty());
        // Other field or element: never.
        assert!(near_pairs(&[s(0, 0)], &[Span { field: 1, elem: 0, start: 1, end: 1 }], 5, false, true).is_empty());
        assert!(near_pairs(&[s(0, 0)], &[Span { field: 0, elem: 1, start: 1, end: 1 }], 5, false, true).is_empty());
    }

    /// The windowed NEAR finds the pairs a comparison of every pair finds, in random layouts of words and phrases over
    /// fields and array elements, both orders, every distance.
    #[test]
    fn near_pairs_find_what_every_pair_finds() {
        fn every_pair(a: &[Span], b: &[Span], distance: u32, ordered: bool) -> Vec<Span> {
            let mut out = Vec::new();
            for x in a {
                for y in b {
                    if x.field != y.field || x.elem != y.elem {
                        continue;
                    }
                    let gap = if y.start > x.end {
                        y.start - x.end
                    } else if !ordered && x.start > y.end {
                        x.start - y.end
                    } else {
                        continue;
                    };
                    if gap <= distance {
                        out.push(Span {
                            field: x.field,
                            elem: x.elem,
                            start: x.start.min(y.start),
                            end: x.end.max(y.end),
                        });
                    }
                }
            }
            out.sort_unstable_by_key(|s| (s.field, s.elem, s.start, s.end));
            out.dedup();
            out
        }
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        fn spans(rnd: &mut impl FnMut(u64) -> u64) -> Vec<Span> {
            let k = 1 + rnd(12);
            (0..k)
                .map(|_| {
                    let start = rnd(60) as u32;
                    Span { field: rnd(2) as usize, elem: rnd(2) as u32, start, end: start + rnd(3) as u32 }
                })
                .collect()
        }
        for _ in 0..3000 {
            let (a, b) = (spans(&mut rnd), spans(&mut rnd));
            let (distance, ordered) = (rnd(8) as u32, rnd(2) == 0);
            assert_eq!(
                near_pairs(&a, &b, distance, ordered, false),
                every_pair(&a, &b, distance, ordered),
                "{a:?} {b:?} {distance} {ordered}"
            );
            assert_eq!(
                near_pairs(&a, &b, distance, ordered, true).is_empty(),
                every_pair(&a, &b, distance, ordered).is_empty()
            );
        }
    }
}
