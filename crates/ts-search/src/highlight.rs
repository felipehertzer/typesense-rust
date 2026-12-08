//! Result highlighting, as v31 does it per hit:
//! - the searched tokens a field holds: `Collection::process_highlight_fields` (src/collection.cpp:5057);
//! - the `highlight` object and the `highlights` array: `do_highlighting` (:4069), `copy_highlight_doc`
//!   (:4881), `highlight_nested_field` (include/collection.h:1431);
//! - one field: `highlight_result` (:5785); one value: `handle_highlight_text` (:6108); the snippet text:
//!   `highlight_text` (:6566).
//!
//! The token positions come from the field's postings for the hit, through the same `Match` window the
//! text score uses (`text::match_window`).
//!
//! Deviations (v31 is non-deterministic or inconsistent there):
//! - the `highlights` entries are ordered by match score, then field order; v31's comparison compares the
//!   field index with itself (include/collection.h:439) and leaves ties to `std::sort`;
//! - a field's searched tokens are taken in token order; v31 walks a `tsl::htrie_map` in hash order, which
//!   decides which 10 tokens the window sees when a value holds more;
//! - the `highlight` object of a field with its own `symbols_to_index`/`token_separators` is tokenized with
//!   them, like the index and the `highlights` array; v31 uses the collection's there (:5983).
//!
//! Locales: th, ja and the Cyrillic group highlight the text's tokens as written, each passed through a word
//! tokenizer to compare it (v31 `use_word_tokenizer`, :5811); ko highlights its NFKD form (:6128).

use crate::text::{QTokenLeaf, array_token_positions, match_score, match_window};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use ts_index::Index;
use ts_schema::{Field, types};
use ts_text::{Tokenizer, TokenizerOptions};

/// v31 `Collection::MAX_ARRAY_MATCHES`.
const MAX_ARRAY_MATCHES: usize = 5;
const MAX_DISPLACEMENT: u16 = u16::MAX;

/// One field to highlight (v31 `highlight_field_t`).
#[derive(Debug, Clone)]
pub struct HighlightItem {
    pub field: Field,
    pub fully: bool,
    /// The searched tokens this field holds, with how the search reached them.
    pub qtoken_leaves: BTreeMap<String, QTokenLeaf>,
    /// Not in v31: the spellings searched in the field as written (`case_sensitive`: `q` with the `case_sensitive`
    /// parameter, a boolean query's `caseSensitive:`), matched against the words' spellings, not their tokens.
    pub case_leaves: BTreeMap<String, QTokenLeaf>,
    /// The field is searched with `infix` (`always` or `fallback`).
    pub infix: bool,
    /// Not in v31: the terms and spellings of `qtoken_leaves` / `case_leaves` searched only in the field's first
    /// paragraph (a boolean query's `ingress:`): marked there only (an array: its first element).
    pub lead_only: BTreeSet<String>,
}

/// The tail of v31 `process_highlight_fields`: the searched tokens (`qtoken_set`) the field's index (`text_name`:
/// the field's, or its as-written one) holds, then the query's own tokens (`q_tokens`) it holds that the search did
/// not use (dropped ones).
pub fn qtoken_leaves(
    ix: &Index,
    field: &Field,
    text_name: &str,
    qtoken_set: &BTreeMap<String, QTokenLeaf>,
    q_tokens: &[String],
) -> BTreeMap<String, QTokenLeaf> {
    let mut out = BTreeMap::new();
    if !field.is_string() {
        return out;
    }
    let Some(tf) = ix.text.get(text_name) else { return out };
    for (tok, leaf) in qtoken_set {
        if tf.contains_term(tok.as_str()) {
            out.insert(tok.clone(), leaf.clone());
        }
    }
    for q in q_tokens {
        if !qtoken_set.contains_key(q) && tf.contains_term(q.as_str()) {
            out.insert(q.clone(), QTokenLeaf { root_len: q.len(), num_typos: 0, is_prefix_searched: false });
        }
    }
    out
}

/// The end of v31 `process_highlight_fields` (collection.cpp:5174): the typed text of a natural-language search
/// (`original_nl_query`), tokenized like the field, adds the tokens the field's index holds as exact candidates,
/// so terms the model moved into filters still show highlighted.
pub fn add_original_query_leaves(
    ix: &Index,
    field: &Field,
    original: &str,
    symbols: &[u8],
    separators: &[u8],
    leaves: &mut BTreeMap<String, QTokenLeaf>,
) {
    if original.is_empty() || !field.is_string() {
        return;
    }
    let Some(tf) = ix.text.get(&field.name) else { return };
    for t in tokens_of(original, field, symbols, separators) {
        if !leaves.contains_key(&t.text) && tf.contains_term(t.text.as_str()) {
            let root_len = t.text.len();
            leaves.insert(t.text, QTokenLeaf { root_len, num_typos: 0, is_prefix_searched: false });
        }
    }
}

/// A facet value highlighted for the facet query (v31 `populate_facets`, collection.cpp:10360): the value's
/// tokens that the query's searched tokens (`leaves`) reach are wrapped in the tags, with no match window.
/// None when nothing in the value is highlighted.
#[allow(clippy::too_many_arguments)]
pub fn facet_value_snippet(
    ix: &Index,
    value: &str,
    field: &Field,
    symbols: &[u8],
    separators: &[u8],
    leaves: &BTreeMap<String, QTokenLeaf>,
    prefix_token_num_chars: usize,
    affix_num_tokens: usize,
    snippet_threshold: usize,
    start_tag: &str,
    end_tag: &str,
    raw_query: &str,
) -> Option<String> {
    let h = Highlighter {
        index: ix,
        items: &[],
        raw_query,
        phrases: &[],
        enable_nested_fields: false,
        symbols,
        separators,
        snippet_threshold,
        affix_num_tokens,
        start_tag,
        end_tag,
        enable_v1: false,
        highlight_field_names: &[],
        highlight_full_field_names: &[],
        raw_search_fields: &[],
    };
    let none = BTreeMap::new();
    let no_lead = BTreeSet::new();
    let c = ValueCtx {
        field,
        symbols,
        separators,
        leaves,
        case_leaves: &none,
        prefix_token_num_chars,
        fully: false,
        infix_token: None,
        lead_only: &no_lead,
        lead_end: None,
    };
    let m = MatchIndex { offsets: Vec::new(), score: 0, index: 0 };
    let mut highlight = Highlight::default();
    h.handle_highlight_text(value, &c, false, &mut highlight, &m, &h.index_symbols());
    highlight.snippets.into_iter().next()
}

/// What a whole search shares when highlighting its hits.
/// v31 `Collection::copy_highlight_doc` (collection.cpp): the values the highlighted fields need, copied from the
/// stored document: a field's own key without nesting, else its root object (its flat key when there is no
/// root object).
pub fn copy_highlight_doc<'n>(
    names: impl IntoIterator<Item = &'n str>,
    enable_nested_fields: bool,
    src: &Map<String, Value>,
) -> Map<String, Value> {
    let mut dst = Map::new();
    for name in names {
        if !enable_nested_fields && let Some(v) = src.get(name) {
            dst.insert(name.to_string(), v.clone());
            continue;
        }
        let root = name.split('.').next().unwrap_or(name);
        if dst.contains_key(root) {
            continue;
        }
        if let Some(v) = src.get(root) {
            dst.insert(root.to_string(), v.clone());
        } else if let Some(v) = src.get(name) {
            dst.insert(name.to_string(), v.clone());
        }
    }
    dst
}

pub struct Highlighter<'a> {
    pub index: &'a Index,
    pub items: &'a [HighlightItem],
    pub raw_query: &'a str,
    pub phrases: &'a [Vec<String>],
    pub enable_nested_fields: bool,
    /// The collection's `symbols_to_index` / `token_separators`.
    pub symbols: &'a [u8],
    pub separators: &'a [u8],
    pub snippet_threshold: usize,
    pub affix_num_tokens: usize,
    pub start_tag: &'a str,
    pub end_tag: &'a str,
    pub enable_v1: bool,
    /// `highlight_fields` as given (empty: implicit, from `query_by`).
    pub highlight_field_names: &'a [String],
    pub highlight_full_field_names: &'a [String],
    /// `query_by` as given.
    pub raw_search_fields: &'a [String],
}

/// v31 `highlight_t`.
#[derive(Debug, Clone, Default)]
struct Highlight {
    field_index: usize,
    field: String,
    snippets: Vec<String>,
    values: Vec<String>,
    indices: Vec<usize>,
    match_score: u64,
    matched_tokens: Vec<Vec<String>>,
}

/// v31 `match_index_t`: a value's best window (offsets ascending, `u16::MAX` = outside) and its score.
#[derive(Debug, Clone)]
struct MatchIndex {
    offsets: Vec<u16>,
    score: u64,
    index: usize,
}

fn is_ascii_byte(c: u8) -> bool {
    c < 128
}

fn tokens_of(text: &str, field: &Field, symbols: &[u8], separators: &[u8]) -> Vec<ts_text::Token> {
    tokens_of_n(text, field, symbols, separators, true)
}

fn tokens_of_n(text: &str, field: &Field, symbols: &[u8], separators: &[u8], normalize: bool) -> Vec<ts_text::Token> {
    // v31 `handle_highlight_text` tokenizes the text with the field's stemmer (collection.cpp:6123).
    let opts = TokenizerOptions {
        normalize,
        locale: &field.locale,
        symbols_to_index: symbols,
        separators,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    match Tokenizer::new(text, opts) {
        Ok(t) => t.collect(),
        Err(_) => Vec::new(),
    }
}

/// The tokens `handle_highlight_text` walks (:6121, :6378): with a word tokenizer (th, ja, Cyrillic) the
/// text's tokens unnormalized, each replaced by the first token the word tokenizer makes of it (none: the
/// token is left out and the next takes its index).
fn highlight_tokens_of(text: &str, field: &Field, symbols: &[u8], separators: &[u8]) -> Vec<ts_text::Token> {
    if !ts_text::has_word_tokenizer(&field.locale) {
        return tokens_of(text, field, symbols, separators);
    }
    let opts = |normalize: bool| TokenizerOptions {
        normalize,
        locale: &field.locale,
        symbols_to_index: symbols,
        separators,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    let Ok(raw) = Tokenizer::new(text, opts(false)) else { return Vec::new() };
    let mut out = Vec::new();
    let mut index = 0;
    for mut t in raw {
        let Some(word) = Tokenizer::new(&t.text, opts(true)).ok().and_then(|mut w| w.next()) else { continue };
        t.text = word.text;
        t.index = index;
        index += 1;
        out.push(t);
    }
    out
}

/// v31 `StringUtils::unicode_nfkd` (ko highlights the decomposed text).
fn nfkd(text: &str) -> String {
    match ts_text::icu::icu() {
        Some(icu) => {
            let t16: Vec<u16> = text.encode_utf16().collect();
            icu.nfkd(&t16).map_or_else(|| text.to_string(), |d| String::from_utf16_lossy(&d))
        }
        None => text.to_string(),
    }
}

/// v31 `Collection::highlight_text` (:6566): the text from `start` to `end` (inclusive) with the token
/// ranges at or after `start` wrapped in the tags, trailing ASCII punctuation left outside.
#[allow(clippy::too_many_arguments)]
fn highlight_text(
    start_tag: &str,
    end_tag: &str,
    text: &[u8],
    token_offsets: &BTreeMap<usize, usize>,
    snippet_end: usize,
    matched_tokens: &mut Vec<String>,
    index_symbols: &[bool; 256],
    mut start: usize,
) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(snippet_end.saturating_sub(start) + 32);
    let mut it = token_offsets.range(start..).peekable();
    while start <= snippet_end && start < text.len() {
        if let Some(&(&tok_start, &tok_end)) = it.peek()
            && tok_start == start
        {
            out.extend_from_slice(start_tag.as_bytes());
            let mut end = tok_end;
            while end < text.len() {
                let c = text[end];
                if !c.is_ascii_alphanumeric() && is_ascii_byte(c) && !index_symbols[usize::from(c)] && end > 0 {
                    end -= 1;
                } else {
                    break;
                }
            }
            let token_len = (end + 1).saturating_sub(start);
            let stop = (start + token_len).min(text.len());
            matched_tokens.push(String::from_utf8_lossy(&text[start..stop]).into_owned());
            out.extend_from_slice(&text[start..stop]);
            out.extend_from_slice(end_tag.as_bytes());
            it.next();
            start += token_len;
            continue;
        }
        out.push(text[start]);
        start += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// The arguments of one `handle_highlight_text` call that do not change across a field's values.
struct ValueCtx<'a> {
    field: &'a Field,
    symbols: &'a [u8],
    separators: &'a [u8],
    leaves: &'a BTreeMap<String, QTokenLeaf>,
    case_leaves: &'a BTreeMap<String, QTokenLeaf>,
    prefix_token_num_chars: usize,
    fully: bool,
    /// An infix search: the query's first token, marked wherever a token of a short value contains it.
    infix_token: Option<&'a str>,
    /// `HighlightItem::lead_only`, and where this document's first paragraph ends (its first token past it; None: the
    /// whole value).
    lead_only: &'a BTreeSet<String>,
    lead_end: Option<usize>,
}

impl ValueCtx<'_> {
    /// Whether the token known by `key` at `token_index` of array element `elem` is past the first paragraph that is
    /// all its leaf searches.
    fn past_its_paragraph(&self, key: &str, token_index: usize, elem: usize) -> bool {
        self.lead_only.contains(key)
            && if self.field.is_array() { elem != 0 } else { self.lead_end.is_some_and(|e| token_index >= e) }
    }

    /// Token `t` of `text`'s identity and leaf: its text and the leaf of that, else (leaves searched as written) its
    /// spelling (`ts_index::analyze::cased_form`) and the leaf of that. A possessive is also its word
    /// (`ts_text::Possessive`, indexed at its position): the word's leaf when the token has none.
    fn leaf_of<'t>(
        &self,
        text: &str,
        token: &'t str,
        word: Option<&'t str>,
        start: usize,
        end: usize,
    ) -> (std::borrow::Cow<'t, str>, Option<&QTokenLeaf>) {
        if let Some(l) = self.leaves.get(token) {
            return (std::borrow::Cow::Borrowed(token), Some(l));
        }
        if let Some((w, l)) = word.and_then(|w| self.leaves.get(w).map(|l| (w, l))) {
            return (std::borrow::Cow::Borrowed(w), Some(l));
        }
        if self.case_leaves.is_empty() {
            return (std::borrow::Cow::Borrowed(token), None);
        }
        let (spelling, word) =
            text.get(start..=end).map_or_default(|o| ts_index::analyze::cased_forms(o, self.symbols));
        if self.case_leaves.get(&spelling).is_none()
            && let Some((w, l)) = word.and_then(|w| self.case_leaves.get(&w).map(|l| (w, l)))
        {
            return (std::borrow::Cow::Owned(w), Some(l));
        }
        let leaf = self.case_leaves.get(&spelling);
        (std::borrow::Cow::Owned(spelling), leaf)
    }
}

impl Highlighter<'_> {
    /// Each of `leaves`' offsets in document `seq_id`, by term: from the field's index, or with `case` its
    /// as-written one. Many leaves (a boolean query's patterns, a wide prefix) are found by analyzing the hit's text
    /// as the index did and keeping its terms that are among them: the offsets a lookup of each finds, at the cost
    /// of the text instead of a dictionary lookup per leaf.
    fn leaf_offsets(
        &self,
        leaves: &BTreeMap<String, QTokenLeaf>,
        field: &Field,
        case: bool,
        seq_id: u32,
        document: &Map<String, Value>,
        lead_only: &BTreeSet<String>,
    ) -> Vec<Vec<u32>> {
        // A leaf searched in the first paragraph only: its offsets there (a string's; an array's are left to the
        // marking, which keeps its first element).
        let lead_end = if lead_only.is_empty() || field.is_array() { None } else { self.lead_end(field, seq_id) };
        let cut = |t: &str, o: Vec<u32>| -> Vec<u32> {
            match lead_end {
                Some(e) if lead_only.contains(t) => {
                    o.into_iter().filter(|p| *p == 0 || ((*p - 1) as usize) < e).collect()
                }
                _ => o,
            }
        };
        let name = if case { ts_index::analyze::case_field(&field.name) } else { field.name.clone() };
        let Some(tf) = self.index.text.get(&name).filter(|_| !leaves.is_empty()) else { return Vec::new() };
        const SCAN_FROM: usize = 32;
        let scanned = (leaves.len() > SCAN_FROM
            && field.is_string()
            && document.get(&field.name).is_some_and(|v| v.is_string() || v.is_array()))
        .then(|| {
            if case {
                ts_index::analyze::case_offsets(document, field, self.symbols, self.separators)
            } else {
                ts_index::analyze::field_offsets(document, field, self.symbols, self.separators)
            }
        })
        .flatten();
        match scanned {
            Some(offsets) => {
                let mut own: Vec<(String, Vec<u32>)> =
                    offsets.into_iter().filter(|(t, _)| leaves.contains_key(t)).collect();
                own.sort_unstable_by(|a, b| a.0.cmp(&b.0));
                own.into_iter().map(|(t, o)| cut(&t, o)).filter(|o| !o.is_empty()).collect()
            }
            None => leaves
                .keys()
                .filter_map(|t| tf.get(t.as_str()).and_then(|p| p.offsets(seq_id)).map(|o| cut(t, o)))
                .filter(|o| !o.is_empty())
                .collect(),
        }
    }

    /// Where document `seq_id`'s first paragraph in `field` ends (`ts_index::analyze::lead_column`), None when it is
    /// all one paragraph.
    fn lead_end(&self, field: &Field, seq_id: u32) -> Option<usize> {
        self.index
            .sort
            .get(&ts_index::analyze::lead_column(&field.name))
            .and_then(|c| c.get(seq_id))
            .map(|e| e as usize)
    }

    fn index_symbols(&self) -> [bool; 256] {
        let mut s = [false; 256];
        for c in self.symbols {
            s[usize::from(*c)] = true;
        }
        s
    }

    /// The field's own `symbols_to_index`/`token_separators`, else the collection's.
    fn field_settings(&self, f: &Field) -> (Vec<u8>, Vec<u8>) {
        let own = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
        let sym = own(&f.symbols_to_index);
        let sep = own(&f.token_separators);
        (
            if sym.is_empty() { self.symbols.to_vec() } else { sym },
            if sep.is_empty() { self.separators.to_vec() } else { sep },
        )
    }

    /// v31 `copy_highlight_doc` + `remove_flat_fields` / `remove_reference_helper_fields` / `erase("id")`.
    fn copy_highlight_doc(&self, src: &Map<String, Value>) -> Map<String, Value> {
        let mut dst =
            copy_highlight_doc(self.items.iter().map(|i| i.field.name.as_str()), self.enable_nested_fields, src);
        ts_schema::remove_flat_fields(&mut dst);
        ts_schema::remove_reference_helper_fields(&mut dst);
        dst.remove("id");
        dst
    }

    /// v31 `do_highlighting` for one hit: the `highlight` object and, with `enable_highlight_v1`, the
    /// `highlights` array. `document` is the stored document (flattened keys included).
    pub fn highlight(&self, seq_id: u32, document: &Map<String, Value>) -> (Value, Option<Vec<Value>>) {
        let mut res = if self.items.is_empty() { Map::new() } else { self.copy_highlight_doc(document) };
        let mut highlights: Vec<Highlight> = Vec::new();
        let mut hfield_names: BTreeSet<String> = BTreeSet::new();
        let mut h_full: BTreeSet<String> = BTreeSet::new();
        if !(self.raw_query.is_empty() || self.raw_query == "*") {
            for (i, item) in self.items.iter().enumerate() {
                let (h, found, found_full) = self.highlight_field(item, i, seq_id, document, &mut res);
                if !h.snippets.is_empty() {
                    highlights.push(h);
                }
                if found {
                    hfield_names.insert(item.field.name.clone());
                    if found_full {
                        h_full.insert(item.field.name.clone());
                    }
                }
            }
        }
        let has_prefix = |set: &BTreeSet<String>, p: &str| set.iter().any(|n| n.starts_with(p));
        for name in self.highlight_full_field_names {
            if has_prefix(&h_full, name) {
                h_full.insert(name.clone());
            }
        }
        let parents =
            if self.highlight_field_names.is_empty() { self.raw_search_fields } else { self.highlight_field_names };
        for name in parents {
            if has_prefix(&hfield_names, name) {
                hfield_names.insert(name.clone());
            }
        }
        if hfield_names.is_empty() {
            res.clear();
        } else {
            prune_include(&mut res, &hfield_names, "");
        }
        let v1 = self.enable_v1.then(|| {
            highlights.sort_by(|a, b| b.match_score.cmp(&a.match_score).then(a.field_index.cmp(&b.field_index)));
            let mut out = Vec::new();
            for h in &highlights {
                if self.items.get(h.field_index).is_none_or(|it| it.field.nested) {
                    continue;
                }
                let mut o = Map::new();
                o.insert("field".into(), json!(h.field));
                if !h.indices.is_empty() {
                    o.insert("matched_tokens".into(), json!(h.matched_tokens));
                    o.insert("indices".into(), json!(h.indices));
                    o.insert("snippets".into(), json!(h.snippets));
                    if !h.values.is_empty() {
                        o.insert("values".into(), json!(h.values));
                    }
                } else {
                    o.insert("matched_tokens".into(), json!(h.matched_tokens[0]));
                    o.insert("snippet".into(), json!(h.snippets[0]));
                    if h.values.first().is_some_and(|v| !v.is_empty()) {
                        o.insert("value".into(), json!(h.values[0]));
                    }
                }
                out.push(Value::Object(o));
            }
            out
        });
        (Value::Object(res), v1)
    }

    /// v31 `Collection::highlight_result` (:5785) for field number `field_index`.
    fn highlight_field(
        &self,
        item: &HighlightItem,
        field_index: usize,
        seq_id: u32,
        document: &Map<String, Value>,
        res: &mut Map<String, Value>,
    ) -> (Highlight, bool, bool) {
        let field = &item.field;
        let mut highlight = Highlight::default();
        let mut found = false;
        let mut found_full = false;
        let raw_query_tokens: Vec<String> =
            // Unnormalized for the word-tokenizer locales (collection.cpp:5812).
            tokens_of_n(self.raw_query, field, self.symbols, self.separators, !ts_text::has_word_tokenizer(&field.locale))
                .into_iter()
                .map(|t| t.text)
                .collect();
        let Some(last_raw) = raw_query_tokens.last() else { return (highlight, false, false) };
        let flat_field = res.contains_key(&field.name);
        let path: Vec<String> = if self.enable_nested_fields && !flat_field {
            field.name.split('.').map(str::to_string).collect()
        } else {
            vec![field.name.clone()]
        };
        let prefix_token_num_chars = last_raw.chars().count();
        // v31 highlights an infix-searched field by its values that contain the query's first token
        // (collection.cpp:5835): values under 100 bytes, lowercased (ASCII).
        let is_infix_search = item.infix && !(self.raw_query.is_empty() || self.raw_query == "*");
        let first_raw = raw_query_tokens[0].as_str();

        let mut match_indices: Vec<MatchIndex> = Vec::new();
        if is_infix_search && let Some(v) = document.get(&field.name) {
            let values: Vec<&Value> = match v.as_array() {
                Some(a) => a.iter().collect(),
                None => vec![v],
            };
            let m = match_window(&[], true, false);
            let score = match_score(u64::from(m.words_present), 1, 0, m.distance, m.exact_match, m.max_offset, 0);
            for (i, text) in values.iter().enumerate() {
                let Some(text) = text.as_str() else { continue };
                if text.len() < 100 && text.to_ascii_lowercase().contains(first_raw) {
                    match_indices.push(MatchIndex { offsets: Vec::new(), score, index: i });
                }
            }
        }
        if (!is_infix_search || match_indices.is_empty())
            && !(item.qtoken_leaves.is_empty() && item.case_leaves.is_empty())
        {
            // The leaves' offsets in the field's index, then the spellings' in its as-written index (same positions).
            let mut owned = self.leaf_offsets(&item.qtoken_leaves, field, false, seq_id, document, &item.lead_only);
            owned.extend(self.leaf_offsets(&item.case_leaves, field, true, seq_id, document, &item.lead_only));
            let postings: Vec<&[u32]> = owned.iter().map(Vec::as_slice).collect();
            for (array_index, tps) in array_token_positions(&postings) {
                if tps.is_empty() {
                    continue;
                }
                let m = match_window(&tps, true, true);
                let score = match_score(
                    u64::from(m.words_present),
                    tps.len() as u64,
                    1,
                    m.distance,
                    m.exact_match,
                    m.max_offset,
                    0,
                );
                let mut offsets = m.window;
                offsets.sort_unstable();
                match_indices.push(MatchIndex { offsets, score, index: array_index });
            }
        }
        // v31 `partial_sort` with `match_index_t::operator<`: score desc, then array index.
        match_indices.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
        let max_array_matches = MAX_ARRAY_MATCHES.min(match_indices.len());

        let (fsym, fsep) = self.field_settings(field);
        let index_symbols = self.index_symbols();
        let ctx = ValueCtx {
            field,
            symbols: &fsym,
            separators: &fsep,
            leaves: &item.qtoken_leaves,
            case_leaves: &item.case_leaves,
            prefix_token_num_chars,
            fully: item.fully,
            infix_token: is_infix_search.then_some(first_raw),
            lead_only: &item.lead_only,
            lead_end: self.lead_end(field, seq_id),
        };

        // The `highlight` object (v31 `highlight_nested_field` over the highlight document).
        let mut on_value = |h_obj: &mut Value, is_arr_obj_ele: bool, array_i: usize| {
            if h_obj.is_object() {
                return;
            }
            let Some(text) = h_obj.as_str().map(str::to_string) else {
                let val_back = h_obj.clone();
                let mut o = Map::new();
                o.insert("snippet".into(), json!(ts_json::to_string(&val_back)));
                o.insert("matched_tokens".into(), json!([]));
                if item.fully {
                    o.insert("value".into(), val_back);
                }
                *h_obj = Value::Object(o);
                return;
            };
            let m = if is_arr_obj_ele {
                // Elements of an array of objects have no indexed offsets: look at every token.
                match_indices.clear();
                match_indices.push(MatchIndex { offsets: Vec::new(), score: 0, index: 0 });
                match_indices[0].clone()
            } else {
                match match_indices.iter().find(|m| m.index == array_i) {
                    Some(m) => m.clone(),
                    None => {
                        let mut o = Map::new();
                        o.insert("snippet".into(), json!(text));
                        o.insert("matched_tokens".into(), json!([]));
                        if item.fully {
                            o.insert("value".into(), json!(text));
                        }
                        *h_obj = Value::Object(o);
                        return;
                    }
                }
            };
            let mut ah = Highlight::default();
            self.handle_highlight_text(&text, &ctx, is_arr_obj_ele, &mut ah, &m, &index_symbols);
            let mut o = Map::new();
            if ah.snippets.is_empty() && ah.values.is_empty() {
                o.insert("snippet".into(), json!(text));
                o.insert("matched_tokens".into(), json!([]));
            }
            if !ah.snippets.is_empty() {
                found = true;
                o.insert("snippet".into(), json!(ah.snippets[0]));
                let toks: Vec<&String> = ah.matched_tokens.iter().flatten().collect();
                o.insert("matched_tokens".into(), json!(toks));
            }
            if let Some(v) = ah.values.first() {
                o.insert("value".into(), json!(v));
                found_full = true;
            } else if item.fully {
                o.insert("value".into(), json!(text));
            }
            *h_obj = Value::Object(o);
        };
        walk_path(res, &path, 0, false, 0, &mut on_value);

        if !flat_field
            || !field.is_string()
            || (!is_infix_search && item.qtoken_leaves.is_empty() && item.case_leaves.is_empty())
            || match_indices.is_empty()
        {
            return (highlight, found, found_full);
        }
        // The `highlights` entry (v1): the best `MAX_ARRAY_MATCHES` values.
        for m in match_indices.iter().take(max_array_matches) {
            let Some(v) = document.get(&field.name) else { continue };
            let text = if field.type_ == types::STRING {
                match v.as_str() {
                    Some(s) => s.to_string(),
                    None => continue,
                }
            } else {
                match v.as_array().and_then(|a| a.get(m.index)).and_then(Value::as_str) {
                    Some(s) => s.to_string(),
                    None => continue,
                }
            };
            self.handle_highlight_text(&text, &ctx, false, &mut highlight, m, &index_symbols);
            if !highlight.snippets.is_empty() {
                found = true;
            }
            if !highlight.values.is_empty() {
                found_full = true;
            }
        }
        highlight.field.clone_from(&field.name);
        highlight.field_index = field_index;
        if let Some(m) = match_indices.first() {
            highlight.match_score = m.score;
        }
        (highlight, found, found_full)
    }

    /// One value's snippet (`bytes` from `start` to `end`, `offsets` marked), its matched tokens, its array index and
    /// (when the whole value is wanted) the marked value, added to `highlight`.
    #[allow(clippy::too_many_arguments)]
    fn push_value(
        &self,
        highlight: &mut Highlight,
        c: &ValueCtx<'_>,
        m: &MatchIndex,
        bytes: &[u8],
        offsets: &BTreeMap<usize, usize>,
        (start, end): (usize, usize),
        index_symbols: &[bool; 256],
    ) {
        let mut matched = Vec::new();
        let snippet =
            highlight_text(self.start_tag, self.end_tag, bytes, offsets, end, &mut matched, index_symbols, start);
        highlight.matched_tokens.push(matched);
        highlight.snippets.push(snippet);
        if c.field.type_ == types::STRING_ARRAY {
            highlight.indices.push(m.index);
        }
        if c.fully {
            let mut full = Vec::new();
            highlight.values.push(highlight_text(
                self.start_tag,
                self.end_tag,
                bytes,
                offsets,
                bytes.len().saturating_sub(1),
                &mut full,
                index_symbols,
                0,
            ));
        }
    }

    /// v31 `Collection::handle_highlight_text` (:6108): one value's snippet, matched tokens and full value.
    fn handle_highlight_text(
        &self,
        text: &str,
        c: &ValueCtx<'_>,
        is_arr_obj_ele: bool,
        highlight: &mut Highlight,
        m: &MatchIndex,
        index_symbols: &[bool; 256],
    ) -> bool {
        // v31 tokenizes the value as given; ko's offsets count the decomposed bytes, which the snippet shows. The tokens
        // are read as the walk below goes (it stops once the snippet is complete, mostly well before the end of a long
        // text): all of them up front only for a phrase query (their positions) or a word tokenizer's locale.
        let is_phrase_query = !self.phrases.is_empty();
        let listed = (is_phrase_query || ts_text::has_word_tokenizer(&c.field.locale))
            .then(|| highlight_tokens_of(text, c.field, c.symbols, c.separators));
        let mut stream = if listed.is_none() {
            Tokenizer::new(
                text,
                TokenizerOptions {
                    normalize: true,
                    locale: &c.field.locale,
                    symbols_to_index: c.symbols,
                    separators: c.separators,
                    stemmer: c.field.stemmer.get(),
                    ..Default::default()
                },
            )
            .ok()
        } else {
            None
        };
        let tokens: &[ts_text::Token] = listed.as_deref().unwrap_or_default();
        let decomposed;
        let text = if c.field.locale == "ko" {
            decomposed = nfkd(text);
            decomposed.as_str()
        } else {
            text
        };
        let bytes = text.as_bytes();
        let affix = self.affix_num_tokens;
        let snippet_threshold = self.snippet_threshold;
        let mut use_exact_phrase_highlight = is_phrase_query && is_arr_obj_ele && m.offsets.is_empty();
        let skipper = Tokenizer::new(
            "",
            TokenizerOptions {
                normalize: true,
                locale: &c.field.locale,
                symbols_to_index: c.symbols,
                separators: c.separators,
                stemmer: c.field.stemmer.get(),
                ..Default::default()
            },
        )
        .ok();
        let last_byte = bytes.len().saturating_sub(1);

        let mut phrase_token_offsets: BTreeMap<usize, usize> = BTreeMap::new();
        let mut phrase_positions: Vec<(usize, usize)> = Vec::new();
        let mut found_phrase_match = false;
        let mut first_phrase_token_idx = 0usize;
        if is_phrase_query && !text.is_empty() {
            phrase_positions = tokens.iter().map(|t| (t.start, t.end)).collect();
            let mut by_first: HashMap<String, Vec<Vec<String>>> = HashMap::new();
            for phrase in self.phrases.iter().filter(|p| !p.is_empty()) {
                let lower: Vec<String> = phrase.iter().map(|t| t.to_ascii_lowercase()).collect();
                by_first.entry(lower[0].clone()).or_default().push(lower);
            }
            for i in 0..tokens.len() {
                let Some(candidates) = by_first.get(&tokens[i].text.to_ascii_lowercase()) else { continue };
                for phrase in candidates {
                    if i + phrase.len() > tokens.len() {
                        continue;
                    }
                    if phrase.iter().enumerate().all(|(j, p)| tokens[i + j].text.to_ascii_lowercase() == *p) {
                        if !found_phrase_match {
                            first_phrase_token_idx = i;
                        }
                        found_phrase_match = true;
                        for j in 0..phrase.len() {
                            let (s, e) = phrase_positions[i + j];
                            phrase_token_offsets.insert(s, e);
                        }
                    }
                }
            }
            if !use_exact_phrase_highlight
                && !m.offsets.is_empty()
                && found_phrase_match
                && first_phrase_token_idx != usize::from(m.offsets[0])
            {
                use_exact_phrase_highlight = true;
            }
        }

        let text_len = if bytes.is_empty() {
            0
        } else if is_ascii_byte(bytes[0]) {
            bytes.len()
        } else {
            text.chars().count()
        };

        if use_exact_phrase_highlight && !text.is_empty() {
            if !found_phrase_match {
                return false;
            }
            let mut start_offset = 0usize;
            let mut end_offset = last_byte;
            if let (Some((&first_start, _)), Some((_, &last_end))) =
                (phrase_token_offsets.iter().next(), phrase_token_offsets.iter().next_back())
                && !phrase_positions.is_empty()
            {
                let first_idx = phrase_positions.iter().position(|p| p.0 == first_start).unwrap_or(0);
                let last_idx =
                    phrase_positions.iter().position(|p| p.1 == last_end).unwrap_or(phrase_positions.len() - 1);
                start_offset = if first_idx >= affix { phrase_positions[first_idx - affix].0 } else { 0 };
                end_offset = if last_idx + affix < phrase_positions.len() {
                    phrase_positions[last_idx + affix].1
                } else {
                    last_byte
                };
            }
            if snippet_threshold > 0 && text_len < snippet_threshold {
                start_offset = 0;
                end_offset = last_byte;
            }
            self.push_value(highlight, c, m, bytes, &phrase_token_offsets, (start_offset, end_offset), index_symbols);
            return true;
        }

        // The best window's offsets up to the first one outside it.
        let valid: Vec<u16> = m.offsets.iter().copied().take_while(|o| *o != MAX_DISPLACEMENT).collect();
        let last_valid_offset_index: i64 = valid.len() as i64 - 1;
        let last_valid_offset: usize = valid.last().map_or(0, |o| usize::from(*o));

        let mut valid_phrase_ranges: Vec<(usize, usize)> = Vec::new();
        if is_phrase_query {
            let min_phrase_len = self.phrases.iter().filter(|p| !p.is_empty()).map(Vec::len).min().unwrap_or(0);
            if min_phrase_len > 0 {
                let mut offs: Vec<usize> = m.offsets.iter().map(|o| usize::from(*o)).collect();
                offs.sort_unstable();
                offs.dedup();
                let mut run_start = 0usize;
                for i in 1..=offs.len() {
                    let is_break = i == offs.len() || offs[i] != offs[i - 1] + 1;
                    if !is_break {
                        continue;
                    }
                    let run_end = i - 1;
                    if run_end + 1 - run_start >= min_phrase_len {
                        valid_phrase_ranges.push((offs[run_start], offs[run_end]));
                    }
                    run_start = i;
                }
            }
        }

        let mut token_offsets: BTreeMap<usize, usize> = BTreeMap::new();
        let mut match_offset_index: i64 = 0;
        let mut token_hits: HashSet<String> = HashSet::new();
        let mut snippet_start = 0usize;
        let mut snippet_end = last_byte;
        let mut start_window: VecDeque<usize> = VecDeque::new();
        let mut found_first_match = false;
        let mut first_match_token_index = 0usize;
        let mut valid_phrase_range_idx = 0usize;
        let mut raw_token_index = 0usize;
        let mut listed_at = 0usize;
        loop {
            let (t_text, t_word, at): (&str, Option<&str>, ts_text::TokenAt) = match stream.as_mut() {
                Some(s) => {
                    let Some(at) = s.advance() else { break };
                    (s.text(), s.possessive_word(), at)
                }
                None => {
                    let Some(t) = tokens.get(listed_at) else { break };
                    listed_at += 1;
                    (t.text.as_str(), None, ts_text::TokenAt { index: t.index, start: t.start, end: t.end })
                }
            };
            raw_token_index = at.index;
            let (tok_start, tok_end) = (at.start, at.end);
            if !found_first_match {
                if start_window.len() == affix + 1 {
                    start_window.pop_front();
                }
                start_window.push_back(tok_start);
            }
            // A token is known by its text, or in a field searched as written by its spelling (v31 marks every later
            // occurrence of a token found once: as written, the same spelling only).
            let (hit_key, leaf) = c.leaf_of(text, t_text, t_word, tok_start, tok_end);
            // A leaf searched in the first paragraph only is no match past it (`ingress:`).
            let past = c.past_its_paragraph(hit_key.as_ref(), raw_token_index, m.index);
            let leaf = if past { None } else { leaf };
            let token_already_found = !past && token_hits.contains(hit_key.as_ref());
            let at_offset = match_offset_index <= last_valid_offset_index
                && usize::from(valid[match_offset_index as usize]) == raw_token_index;
            if past && at_offset {
                // A position of a leaf searched in the first paragraph only, past it: passed over, not marked.
                loop {
                    match_offset_index += 1;
                    let mi = match_offset_index as usize;
                    if !(match_offset_index <= last_valid_offset_index && valid[mi - 1] == valid[mi]) {
                        break;
                    }
                }
            }
            let mut match_offset_found = !past && ((found_first_match && token_already_found) || at_offset);
            if match_offset_found && text_len / 4 > 64000 {
                match_offset_found = leaf.is_some();
            }
            if is_phrase_query && match_offset_found {
                while valid_phrase_range_idx < valid_phrase_ranges.len()
                    && raw_token_index > valid_phrase_ranges[valid_phrase_range_idx].1
                {
                    valid_phrase_range_idx += 1;
                }
                let in_range = valid_phrase_ranges
                    .get(valid_phrase_range_idx)
                    .is_some_and(|r| raw_token_index >= r.0 && raw_token_index <= r.1);
                if !in_range {
                    match_offset_found = false;
                }
            }
            let mut raw_token_found = !match_offset_found
                && (c.fully || is_arr_obj_ele || text_len < snippet_threshold * 6)
                && leaf.is_some();
            if is_phrase_query && raw_token_found {
                raw_token_found = false;
            }
            if match_offset_found || raw_token_found {
                match leaf {
                    Some(l) if l.is_prefix_searched && l.root_len < t_text.len() => {
                        // Only the prefix part is highlighted, unless a typo'd token is close in length.
                        let mut k = tok_start;
                        let mut num_letters = 0usize;
                        let mut prefix_end = tok_end;
                        while k <= tok_end && k < bytes.len() {
                            let skip = skipper.as_ref().is_some_and(|s| s.should_skip_char(bytes[k]));
                            k += 1;
                            while k <= tok_end && k < bytes.len() && (bytes[k] & 0xC0) == 0x80 {
                                k += 1;
                            }
                            if !skip {
                                num_letters += 1;
                                if num_letters == c.prefix_token_num_chars {
                                    prefix_end = k - 1;
                                }
                            }
                        }
                        let highlight_whole_typo =
                            l.num_typos != 0 && num_letters - num_letters.min(c.prefix_token_num_chars) <= 3;
                        token_offsets.entry(tok_start).or_insert(if highlight_whole_typo {
                            tok_end
                        } else {
                            prefix_end
                        });
                    }
                    _ => {
                        token_offsets.entry(tok_start).or_insert(tok_end);
                    }
                }
                token_hits.insert(hit_key.into_owned());
                if match_offset_found {
                    loop {
                        match_offset_index += 1;
                        let mi = match_offset_index as usize;
                        if !(match_offset_index <= last_valid_offset_index && valid[mi - 1] == valid[mi]) {
                            break;
                        }
                    }
                    if !found_first_match {
                        snippet_start = *start_window.front().unwrap_or(&0);
                        first_match_token_index = raw_token_index;
                    }
                    found_first_match = true;
                } else if raw_token_found && is_arr_obj_ele {
                    if !found_first_match {
                        snippet_start = *start_window.front().unwrap_or(&0);
                        first_match_token_index = raw_token_index;
                    }
                    found_first_match = true;
                }
            } else if let Some(q) = c.infix_token
                && bytes.len() < 100
                && t_text.contains(q)
            {
                token_offsets.entry(tok_start).or_insert(tok_end);
                token_hits.insert(hit_key.into_owned());
            }
            // The snippet ends `affix` tokens after the first match of an array-of-objects element, or after
            // the last offset of the best window.
            let nested_end = is_arr_obj_ele
                && last_valid_offset_index == -1
                && found_first_match
                && raw_token_index >= first_match_token_index + affix;
            let window_end = last_valid_offset_index != -1 && raw_token_index >= last_valid_offset + affix;
            if (nested_end || window_end) && snippet_end == last_byte {
                snippet_end = tok_end;
            }
            let should_break = raw_token_index >= snippet_threshold
                && match_offset_index > last_valid_offset_index
                && raw_token_index >= last_valid_offset + affix
                && !is_arr_obj_ele
                && !c.fully;
            if should_break {
                break;
            }
        }
        if token_offsets.is_empty() {
            return false;
        }
        if snippet_threshold > 0 && raw_token_index < snippet_threshold {
            snippet_start = 0;
            snippet_end = last_byte;
        }
        self.push_value(highlight, c, m, bytes, &token_offsets, (snippet_start, snippet_end), index_symbols);
        true
    }
}

/// v31 `highlight_nested_field`: calls `f` on each value at `path` (each element of an array on the way).
fn walk_path(
    obj: &mut Map<String, Value>,
    path: &[String],
    i: usize,
    is_arr_obj_ele: bool,
    array_index: usize,
    f: &mut dyn FnMut(&mut Value, bool, usize),
) {
    let Some(v) = obj.get_mut(&path[i]) else { return };
    walk_value(v, path, i + 1, is_arr_obj_ele, array_index, f);
}

fn walk_value(
    v: &mut Value,
    path: &[String],
    i: usize,
    mut is_arr_obj_ele: bool,
    array_index: usize,
    f: &mut dyn FnMut(&mut Value, bool, usize),
) {
    if let Value::Array(a) = v {
        for (k, e) in a.iter_mut().enumerate() {
            is_arr_obj_ele = is_arr_obj_ele || e.is_object();
            descend(e, path, i, is_arr_obj_ele, k, f);
        }
        return;
    }
    let _ = array_index;
    descend(v, path, i, is_arr_obj_ele, 0, f);
}

fn descend(
    v: &mut Value,
    path: &[String],
    i: usize,
    is_arr_obj_ele: bool,
    array_index: usize,
    f: &mut dyn FnMut(&mut Value, bool, usize),
) {
    if i == path.len() {
        f(v, is_arr_obj_ele, array_index);
        return;
    }
    if let Value::Object(o) = v {
        walk_path(o, path, i, is_arr_obj_ele, array_index, f);
    }
}

/// v31 `Collection::prune_doc` with an include list and no exclusions (:7743).
fn prune_include(doc: &mut Map<String, Value>, include: &BTreeSet<String>, parent: &str) {
    let keys: Vec<String> = doc.keys().cloned().collect();
    for key in keys {
        let nested = if parent.is_empty() { key.clone() } else { format!("{parent}.{key}") };
        if !include.iter().any(|n| n.starts_with(&nested)) {
            doc.remove(&key);
            continue;
        }
        if include.contains(&nested) {
            continue;
        }
        let Some(v) = doc.get_mut(&key) else { continue };
        match v {
            Value::Object(o) => {
                let was_empty = o.is_empty();
                prune_include(o, include, &nested);
                if o.is_empty() && !was_empty {
                    doc.remove(&key);
                }
            }
            Value::Array(a) => {
                let mut any = false;
                for e in a.iter_mut() {
                    if let Value::Object(o) = e {
                        prune_include(o, include, &nested);
                        any = true;
                    }
                }
                if !any {
                    doc.remove(&key);
                }
            }
            _ => {
                doc.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index_with(field: &Field, docs: &[(u32, &str)]) -> Index {
        let mut ix = Index::new();
        let settings = ts_index::IndexSettings { symbols_to_index: &[], token_separators: &[] };
        for (id, text) in docs {
            let mut d = Map::new();
            d.insert(field.name.clone(), json!(text));
            ix.insert(*id, &d, std::slice::from_ref(field), 0, false, &settings);
        }
        ix
    }

    fn highlighter<'a>(ix: &'a Index, items: &'a [HighlightItem], q: &'a str, fields: &'a [String]) -> Highlighter<'a> {
        Highlighter {
            index: ix,
            items,
            raw_query: q,
            phrases: &[],
            enable_nested_fields: false,
            symbols: &[],
            separators: &[],
            snippet_threshold: 30,
            affix_num_tokens: 4,
            start_tag: "<mark>",
            end_tag: "</mark>",
            enable_v1: true,
            highlight_field_names: &[],
            highlight_full_field_names: &[],
            raw_search_fields: fields,
        }
    }

    fn leaves(tokens: &[&str]) -> BTreeMap<String, QTokenLeaf> {
        tokens
            .iter()
            .map(|t| (t.to_string(), QTokenLeaf { root_len: t.len(), num_typos: 0, is_prefix_searched: false }))
            .collect()
    }

    /// Many terms (over `SCAN_FROM`) are found by analyzing the hit's text instead of a lookup per term: the same
    /// highlight, for a text and for an array, with the terms the hit holds or with those and 40 it does not.
    #[test]
    fn many_terms_highlight_as_a_lookup_of_each() {
        for (name, kind, value) in [
            (
                "text",
                types::STRING,
                json!("The Reserve Bank kept rates on hold, and the bank said rates may rise; banking stocks rose."),
            ),
            (
                "tags",
                types::STRING_ARRAY,
                json!(["reserve bank", "rates on hold", "the bank and the rates", "nothing here"]),
            ),
        ] {
            let mut f = Field::new(name, kind, false);
            f.index = true;
            let mut ix = Index::new();
            let settings = ts_index::IndexSettings { symbols_to_index: &[], token_separators: &[] };
            let mut d = Map::new();
            d.insert(name.into(), value.clone());
            ix.insert(3, &d, std::slice::from_ref(&f), 0, false, &settings);
            let present = ["bank", "rates", "hold", "banking"];
            let absent: Vec<String> = (0..40).map(|i| format!("zz{i}")).collect();
            let mut big: Vec<&str> = present.to_vec();
            big.extend(absent.iter().map(String::as_str));
            let fields = vec![name.to_string()];
            let run = |terms: &[&str]| {
                let items = vec![HighlightItem {
                    field: f.clone(),
                    fully: true,
                    qtoken_leaves: leaves(terms),
                    case_leaves: BTreeMap::new(),
                    infix: false,
                    lead_only: BTreeSet::new(),
                }];
                let h = highlighter(&ix, &items, "bank rates", &fields);
                let mut doc = Map::new();
                doc.insert("id".into(), json!("3"));
                doc.insert(name.into(), value.clone());
                h.highlight(3, &doc)
            };
            let (small, large) = (run(&present), run(&big));
            assert!(small.0.to_string().contains("<mark>"), "{name}: {}", small.0);
            assert_eq!(small, large, "{name}");
        }
    }

    #[test]
    fn title_words_like_v31() {
        // v31 golden admin.support_search.title_words.
        let f = Field::new("title", types::STRING, false);
        let title = "Honeywell Forecasts Faster Fleet Growth As Bizav Builds Momentum";
        let ix = index_with(&f, &[(7, title)]);
        let items = vec![HighlightItem {
            field: f,
            fully: false,
            qtoken_leaves: leaves(&["honeywell", "forecasts", "faster", "fleet"]),
            case_leaves: BTreeMap::new(),
            infix: false,
            lead_only: BTreeSet::new(),
        }];
        let fields = vec!["title".to_string()];
        let h = highlighter(&ix, &items, "Honeywell Forecasts Faster Fleet", &fields);
        let mut doc = Map::new();
        doc.insert("id".into(), json!("1"));
        doc.insert("title".into(), json!(title));
        let (v2, v1) = h.highlight(7, &doc);
        let snippet = "<mark>Honeywell</mark> <mark>Forecasts</mark> <mark>Faster</mark> <mark>Fleet</mark> Growth As Bizav Builds Momentum";
        assert_eq!(
            ts_json::to_string(&v2),
            ts_json::to_string(
                &json!({"title": {"matched_tokens": ["Honeywell", "Forecasts", "Faster", "Fleet"], "snippet": snippet}})
            )
        );
        assert_eq!(
            ts_json::to_string(&Value::Array(v1.unwrap())),
            ts_json::to_string(
                &json!([{"field": "title", "matched_tokens": ["Honeywell", "Forecasts", "Faster", "Fleet"], "snippet": snippet}])
            )
        );
    }

    #[test]
    fn long_text_gets_a_snippet_window() {
        let f = Field::new("text", types::STRING, false);
        let words: Vec<String> = (0..60).map(|i| format!("w{i}")).collect();
        let mut text = words.join(" ");
        text.push_str(" election day is here and then more words follow for a while longer still");
        let ix = index_with(&f, &[(1, &text)]);
        let items = vec![HighlightItem {
            field: f,
            fully: false,
            qtoken_leaves: leaves(&["election"]),
            case_leaves: BTreeMap::new(),
            infix: false,
            lead_only: BTreeSet::new(),
        }];
        let fields = vec!["text".to_string()];
        let h = highlighter(&ix, &items, "election", &fields);
        let mut doc = Map::new();
        doc.insert("text".into(), json!(text));
        let (v2, _) = h.highlight(1, &doc);
        assert_eq!(v2["text"]["snippet"], json!("w56 w57 w58 w59 <mark>election</mark> day is here and"));
    }
}
