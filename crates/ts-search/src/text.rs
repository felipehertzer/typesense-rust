//! Keyword search, as v31 does it:
//! - query parsing: `Collection::parse_search_query` / `process_tokens` (src/collection.cpp:5479, 5370);
//! - typo and prefix candidates: `art_fuzzy_search_i` / `art_fuzzy_recurse` / `fuzzy_search_state` /
//!   `levenshtein_dist` / `art_topk_iter` / `validate_and_add_leaf` (src/art.cpp:1825, 1597, 1494, 1412,
//!   1144, 1004);
//! - the typo-cost loop: `Index::fuzzy_search_fields` (src/index.cpp:4944) and `popular_fields_of_token`;
//! - suggestions: `search_all_candidates` / `next_suggestion2` (index.cpp:1802, 7387);
//! - matching and scoring: `search_across_fields`, `get_field_token_its`, `compute_aggregated_score`,
//!   `score_results2` (index.cpp:5460, 5658, 5302, 7211), `Match` (include/match_score.h) and the posting
//!   offset helpers (src/posting_list.cpp:828, 919, 1900);
//! - dropping tokens when too few results: `Index::search` (index.cpp:4046).
//!
//! The term dictionary is walked term by term in sorted order, with the Levenshtein rows of the shared
//! prefix reused, which takes the same accept/reject decisions as v31's trie walk.
//!
//! Deviations (v31 is non-deterministic or wrong there):
//! - candidates with equal frequency (or max score) are ordered by token, not by `std::sort`'s whim;
//!   all matching terms are ranked, where v31 stops after `4 × max_candidates` leaves in trie order;
//! - v31 compares a compressed trie path beyond 10 bytes against the query instead of the key
//!   (art.cpp:1716, `c = term[depth]`), so it can return a term that is not within the typo cost; here
//!   every byte of the term is compared;
//! - a query token is cut to 100 bytes at a character boundary (v31 can split a UTF-8 character);
//! - fields tied on the previous token's document count keep their `query_by` order;
//! - `_text_match:asc` sorts ascending (v31 overwrites the negated score with the raw one,
//!   index.cpp:5569).

use crate::rank::Scored;
use roaring::RoaringBitmap;
use std::collections::{BTreeMap, HashMap, HashSet};
#[cfg(test)]
use ts_index::PostingList;
use ts_index::postings::Cursor;
use ts_index::{Index, Postings, TextField};
use ts_query::params::{DropTokensMode, DropTokensParam, Enable, TextMatchType};
use ts_text::{TokenizerOptions, tokenize};

/// `Index::FIELD_MAX_WEIGHT`.
pub const FIELD_MAX_WEIGHT: i64 = 15;
const COMBINATION_MIN_LIMIT: i64 = 10;
const COMBINATION_MAX_LIMIT: i64 = 10_000;
/// v31 `WINDOW_SIZE`.
pub const WINDOW_SIZE: usize = 10;
/// v31 `MAX_DISPLACEMENT`: a token offset outside the best window.
pub const MAX_DISPLACEMENT: u16 = u16::MAX;

// ---------------------------------------------------------------------------------------------------
// Query parsing

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    pub include: Vec<String>,
    pub exclude: Vec<Vec<String>>,
    pub phrases: Vec<Vec<String>>,
    /// With a stemmer, the include tokens as typed (v31 `q_unstemmed_tokens`: synonyms match these).
    pub unstemmed: Vec<String>,
}

fn tok(text: &str, locale: &str, symbols: &[u8], separators: &[u8]) -> Vec<String> {
    tok_stemmed(text, locale, symbols, separators, None)
}

fn tok_stemmed(
    text: &str,
    locale: &str,
    symbols: &[u8],
    separators: &[u8],
    stemmer: Option<&dyn ts_text::Stemmer>,
) -> Vec<String> {
    let opts = TokenizerOptions {
        normalize: true,
        locale,
        symbols_to_index: symbols,
        separators,
        stemmer,
        ..Default::default()
    };
    tokenize(text, opts).unwrap_or_default()
}

/// The tokens of `text` as written (not in v31): each token's letters, digits and indexed symbols with their case,
/// accents dropped (`ts_index::analyze::cased_form`), unstemmed; how a `case_sensitive` field's as-written index
/// holds its words.
fn tok_as_written(text: &str, locale: &str, symbols: &[u8], separators: &[u8]) -> Vec<String> {
    let opts =
        TokenizerOptions { normalize: true, locale, symbols_to_index: symbols, separators, ..Default::default() };
    let Ok(tok) = ts_text::Tokenizer::new(text, opts) else { return Vec::new() };
    tok.filter_map(|t| text.get(t.start..=t.end).map(|o| ts_index::analyze::cased_form(o, symbols)))
        .filter(|s| !s.is_empty())
        .collect()
}

/// Cuts `s` to at most `n` bytes at a character boundary.
fn truncate_bytes(s: &mut String, n: usize) {
    if s.len() > n {
        let mut end = n;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
}

/// `parse_search_query`'s settings past the query.
#[derive(Debug, Default, Clone, Copy)]
pub struct QueryOptions<'a> {
    pub locale: &'a str,
    /// The most weighted field's `symbols_to_index` when it has its own, else the collection's.
    pub symbols: &'a [u8],
    /// Likewise for `token_separators`.
    pub separators: &'a [u8],
    /// Tokens equal to one of these are dropped.
    pub stopwords: Option<&'a std::collections::BTreeSet<String>>,
    /// `pre_segmented_query`: the query is cut at spaces only, not tokenized.
    pub already_segmented: bool,
    /// The most weighted field's stemmer.
    pub stemmer: Option<&'a dyn ts_text::Stemmer>,
    /// Not in v31: the tokens as written (`case_sensitive` search of a field's as-written index), unstemmed.
    pub as_written: bool,
}

/// v31 `Collection::parse_search_query`.
pub fn parse_search_query(query: &str, o: &QueryOptions) -> ParsedQuery {
    let QueryOptions { locale, symbols, separators, stopwords, already_segmented, stemmer, as_written } = *o;
    let stemmer = if as_written { None } else { stemmer };
    let mut out = ParsedQuery::default();
    if query == "*" {
        out.include = vec![query.to_string()];
        return out;
    }
    if query.is_empty() {
        out.include = vec!["*".to_string()];
        return out;
    }
    // v31 keeps a read's ill-formed UTF-8 bytes in `q` and its tokenizer leaves them out of the tokens (`ab\xFFc`
    // finds `abc`, `\xFF` alone nothing); here they arrive as U+FFFD (`url_decode_read`), left out the same way,
    // after the empty check, so a query of only such bytes matches nothing rather than everything.
    let cleaned;
    let query = if query.contains('\u{FFFD}') {
        cleaned = query.replace('\u{FFFD}', "");
        cleaned.as_str()
    } else {
        query
    };
    let mut unstemmed: Option<Vec<String>> = None;
    let mut phrase_stemmer = None;
    let mut tokens = if already_segmented {
        split_spaces(query)
    } else {
        let mut custom_symbols: Vec<u8> = symbols.to_vec();
        custom_symbols.push(b'"');
        if query.split_ascii_whitespace().any(|w| w.starts_with('-')) {
            custom_symbols.push(b'-');
        }
        match stemmer {
            _ if as_written => tok_as_written(query, locale, &custom_symbols, separators),
            // Deviation (typesense#2672): v31's tokenizer leaves a phrase's words unstemmed, so a phrase never
            // matches a stemmed field. They are stemmed in `process_tokens` once their quotes are off. ICU
            // locales already stem every word.
            Some(stemmer) if ts_text::uses_default_path(locale) => {
                let typed = tok(query, locale, &custom_symbols, separators);
                let stemmed = stem_outside_phrases(&typed, stemmer);
                unstemmed = Some(typed);
                phrase_stemmer = Some(stemmer);
                stemmed
            }
            Some(_) => {
                unstemmed = Some(tok(query, locale, &custom_symbols, separators));
                tok_stemmed(query, locale, &custom_symbols, separators, stemmer)
            }
            None => tok(query, locale, &custom_symbols, separators),
        }
    };
    if let Some(stopwords) = stopwords {
        // Stopwords are lowercase; a word as written is one in any case.
        tokens.retain(|t| !(stopwords.contains(t) || as_written && stopwords.contains(&t.to_lowercase())));
        if let Some(u) = unstemmed.as_mut() {
            u.retain(|t| !stopwords.contains(t));
        }
    }
    process_tokens(tokens, &mut out, o, phrase_stemmer);
    if let Some(u) = unstemmed {
        let mut plain = ParsedQuery::default();
        process_tokens(u, &mut plain, o, None);
        out.unstemmed = plain.include;
    }
    out
}

/// The default tokenizer's stemmed tokens from its unstemmed ones, except that a token carrying a quote is left as
/// typed too (the tokenizer stems the one closing a phrase with its quote attached). A last token stemmed to
/// nothing is dropped, as the tokenizer drops it.
fn stem_outside_phrases(typed: &[String], stemmer: &dyn ts_text::Stemmer) -> Vec<String> {
    let mut in_phrase = false;
    let mut out: Vec<String> = typed
        .iter()
        .map(|t| {
            let quotes = t.bytes().filter(|&b| b == b'"').count();
            let token = if in_phrase || quotes > 0 { t.clone() } else { stemmer.stem(t) };
            in_phrase ^= quotes % 2 == 1;
            token
        })
        .collect();
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// `StringUtils::split(s, out, " ")`: pieces between spaces, empty ones dropped.
fn split_spaces(s: &str) -> Vec<String> {
    s.split(' ').filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// v31 `Collection::process_tokens`; with `phrase_stemmer`, a phrase's words are stemmed (see `parse_search_query`).
fn process_tokens(
    tokens: Vec<String>,
    out: &mut ParsedQuery,
    o: &QueryOptions,
    phrase_stemmer: Option<&dyn ts_text::Stemmer>,
) {
    let QueryOptions { locale, symbols, separators, already_segmented, as_written, .. } = *o;
    let has_minus = symbols.contains(&b'-');
    let mut exclude_prior = false;
    let mut phrase_prior = false;
    let mut phrase: Vec<String> = Vec::new();
    for mut token in tokens {
        let mut end_of_phrase = false;
        if token == "-" && !has_minus {
            if !matches!(locale, "en" | "de_en" | "") {
                exclude_prior = true;
            }
            continue;
        } else if token.starts_with('-') && !has_minus {
            exclude_prior = true;
            token.remove(0);
        }
        if token.starts_with('"') && token.len() > 1 {
            phrase_prior = true;
            token.remove(0);
        }
        if !token.is_empty() && (token.ends_with('"') || token == "\"") {
            if phrase_prior {
                end_of_phrase = true;
                token.pop();
            } else if token == "\"" {
                phrase_prior = true;
            }
        }
        // Retokenized with the field's settings (hyphens inside the query). v31 keeps a Japanese token as
        // the first pass left it: its normalization is not idempotent.
        let subs = if already_segmented {
            split_spaces(&token)
        } else if locale == "ja" && !token.is_empty() && !token.contains('"') && (has_minus || !token.contains('-')) {
            vec![token]
        } else if ts_text::has_word_tokenizer(locale) {
            // typesense#3026: a word tokenizer's own tokens are not segmented again (Thai normalization decomposes
            // SARA AM, and a second segmentation splits the word there); only the ASCII the field does not index
            // (a phrase's quote) is dropped.
            token.retain(|c| !c.is_ascii() || c.is_ascii_alphanumeric() || symbols.contains(&(c as u8)));
            if token.is_empty() { Vec::new() } else { vec![token] }
        } else if as_written {
            tok_as_written(&token, locale, symbols, separators)
        } else {
            tok(&token, locale, symbols, separators)
        };
        for mut sub in subs {
            if phrase_prior && let Some(stemmer) = phrase_stemmer {
                sub = stemmer.stem(&sub);
            }
            truncate_bytes(&mut sub, 100);
            if exclude_prior {
                if phrase_prior {
                    phrase.push(sub);
                } else {
                    out.exclude.push(vec![sub]);
                    exclude_prior = false;
                }
            } else if phrase_prior {
                phrase.push(sub);
            } else {
                out.include.push(sub);
            }
        }
        if end_of_phrase && phrase_prior {
            if exclude_prior {
                out.exclude.push(std::mem::take(&mut phrase));
            } else if !phrase.is_empty() {
                out.phrases.push(std::mem::take(&mut phrase));
            }
            phrase_prior = false;
            exclude_prior = false;
            phrase.clear();
        }
    }
    if !phrase.is_empty() {
        if exclude_prior {
            out.exclude.push(phrase);
        } else {
            out.include.extend(phrase);
        }
    }
    if out.include.is_empty() {
        if !out.exclude.is_empty() || !out.phrases.is_empty() {
            out.include.push("*".to_string());
        } else {
            out.include.push("##hrhdh##".to_string());
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// Typo and prefix matching of one term

/// v31 `levenshtein_dist` (art.cpp:1412): one optimal-string-alignment row, as many of its columns as `krow` holds
/// (each needs only those before it).
fn levenshtein_row(depth: usize, p: u8, c: u8, term: &[u8], irow: &[i32], jrow: &[i32], krow: &mut [i32]) {
    krow[0] = jrow[0] + 1;
    for column in 1..krow.len() {
        let cost = i32::from(c != term[column - 1]);
        let delete_cost = jrow[column] + 1;
        let insert_cost = krow[column - 1] + 1;
        let substitution_cost = jrow[column - 1] + cost;
        krow[column] = insert_cost.min(delete_cost).min(substitution_cost);
        if depth > 1 && column > 1 && c == term[column - 2] && p == term[column - 1] {
            krow[column] = krow[column].min(irow[column - 2] + 1);
        }
    }
}

/// A row of `levenshtein_row` as bit vectors (Hyyrö's bit-parallel optimal-string-alignment rows, for queries of up to
/// 64 bytes): `base` is its first column, `vp` holds the columns one more than the column before, `vn` those one
/// less; `d0` and `pm` are what the next row's transposition test reads. A whole row costs a few word operations
/// instead of a cell each (the rows were most of a 2-typo walk's time).
#[derive(Clone, Copy, Default)]
struct BitRow {
    base: i32,
    vp: u64,
    vn: u64,
    d0: u64,
    pm: u64,
}

impl BitRow {
    /// The row after one more key byte, at `depth`, whose columns matching the query are `pm` (`levenshtein_row`,
    /// transposition from the third key byte on as there).
    fn next(&self, pm: u64, depth: usize, mask: u64) -> BitRow {
        let tr = if depth > 1 { ((!self.d0 & pm) << 1) & self.pm } else { 0 };
        let d0 = ((((pm & self.vp).wrapping_add(self.vp)) ^ self.vp) | pm | self.vn | tr) & mask;
        let hp = self.vn | !(d0 | self.vp);
        let hn = d0 & self.vp;
        let x = (hp << 1) | 1;
        BitRow { base: self.base + 1, vp: ((hn << 1) | !(x | d0)) & mask, vn: x & d0 & mask, d0, pm }
    }

    /// The cost at `column` of this row.
    fn cost(&self, column: usize) -> i32 {
        let below = if column >= 64 { u64::MAX } else { (1u64 << column) - 1 };
        self.base + (self.vp & below).count_ones() as i32 - (self.vn & below).count_ones() as i32
    }
}

/// The query side of a typo walk.
#[derive(Clone, Copy)]
struct FuzzyBounds<'a> {
    prefix: bool,
    query: &'a [u8],
    min_cost: i32,
    max_cost: i32,
}

/// v31 `fuzzy_search_state` (art.cpp:1494): 1 = accept, -1 = reject, 0 = continue.
fn fuzzy_search_state(m: &FuzzyBounds<'_>, key_index: usize, p: u8, c: u8, cost_row: impl Fn(usize) -> i32) -> i32 {
    let FuzzyBounds { prefix, query, min_cost, max_cost } = *m;
    let query_len = query.len();
    let last_key_char = c == 0;
    let key_len = if last_key_char { key_index } else { key_index + 1 };
    let in_range = |x: i32| x >= min_cost && x <= max_cost;
    if last_key_char {
        if in_range(cost_row(query_len)) {
            return 1;
        }
        // q=strawberries on key=strawberry
        if key_len > 5
            && query_len > key_len
            && (query_len - key_len) as i32 <= max_cost
            && cost_row(key_len) >= min_cost
            && cost_row(key_len) < max_cost
        {
            return 1;
        }
        return -1;
    }
    let cost = cost_row(key_len.min(query_len));
    if key_len >= query_len && prefix && in_range(cost) {
        return 1;
    }
    if cost <= max_cost {
        return 0;
    }
    let ki = key_index;
    if cost == 2 || cost == 3 {
        let letter_more = ki + 1 < query_len && query[ki + 1] == c;
        let letter_less = ki > 0 && ki - 1 < query_len && query[ki - 1] == c;
        if letter_more || letter_less {
            return 0;
        }
    }
    if cost == 3 || cost == 4 {
        let extra = ki + 1 < query_len && p == query[ki + 1] && ki + 2 < query_len && c == query[ki + 2];
        if extra {
            return 0;
        }
        let two_less = ki > 1 && ki - 2 < query_len && query[ki - 2] == c;
        if two_less {
            return 0;
        }
    }
    -1
}

/// Walks sorted terms, reusing the rows of the prefix shared with the previous term (borrowed: the terms
/// stay where the walk found them).
struct FuzzyMatcher<'k> {
    /// The query bytes; for a non-prefix search the terminating NUL is part of it (v31 `term_len + 1`).
    term: Vec<u8>,
    prefix: bool,
    min_cost: i32,
    max_cost: i32,
    /// rows[d] = the row after `d` key bytes (queries longer than 64 bytes).
    rows: Vec<Vec<i32>>,
    /// For queries of up to 64 bytes, bit rows instead (bits[d] = the row after `d` key bytes), and each byte's
    /// columns in the query.
    bits: Vec<BitRow>,
    peq: Option<Box<[u64; 256]>>,
    mask: u64,
    prev: &'k [u8],
    /// Bytes of `prev` whose rows are valid.
    valid: usize,
    /// The previous term's decision and the depth (key bytes consumed, inclusive) where it was taken.
    decided: Option<(usize, bool)>,
    /// The previous term was rejected at a byte (`fuzzy_search_state`), not at the length v31 stops at.
    rejected_at_byte: bool,
    /// The token's bytes, ascending, once each.
    bytes: Vec<u8>,
    /// A row `skip` tries bytes with.
    scratch: Vec<i32>,
}

/// Where a typo walk goes past a rejected term (`FuzzyMatcher::skip`).
enum Skip {
    /// Past every term starting with the term's first bytes, this many.
    Under(usize),
    /// To the term's first bytes, this many, followed by the byte.
    To(usize, u8),
}

impl<'k> FuzzyMatcher<'k> {
    /// After `accepts` returned false: the length of the key prefix whose every extension is rejected too
    /// (None when the decision was taken on the whole key).
    fn rejected_prefix(&self) -> Option<usize> {
        match self.decided {
            Some((depth, false)) if depth < self.prev.len() => Some(depth + 1),
            _ => None,
        }
    }

    /// After `accepts` returned false: the next term that may be accepted (None when it is the next term). A key
    /// rejected at its byte `c` after the bytes before it, `head`, is rejected for any byte after `head` but those of
    /// the token: a byte not in the token has the costs of a mismatch at every column, at least those of any byte
    /// (a match costs less, a transposition is one more way down), and none of the rules that keep a byte of the
    /// token (`fuzzy_search_state`: the byte before or after in the token). So the next term worth reading is `head`
    /// and the smallest byte of the token above `c` that `fuzzy_search_state` does not reject after `head` (its row
    /// costs less than seeking to it), and with none, the first past `head`: a walk read each byte after a rejected
    /// `head` (`q=zxqvw` with a typo read every two-letter start of 190k terms).
    fn skip(&mut self) -> Option<Skip> {
        let n = self.rejected_prefix()?;
        if !self.rejected_at_byte {
            return Some(Skip::Under(n));
        }
        let d = n - 1;
        let (c, p) = (self.prev[d], if d == 0 { 0 } else { self.prev[d - 1] });
        let bounds =
            FuzzyBounds { prefix: self.prefix, query: &self.term, min_cost: self.min_cost, max_cost: self.max_cost };
        if let Some(peq) = &self.peq {
            for &b in self.bytes.iter().filter(|&&b| b > c) {
                let row = self.bits[d].next(peq[usize::from(b)], d, self.mask);
                if fuzzy_search_state(&bounds, d, p, b, |i| row.cost(i)) != -1 {
                    return Some(Skip::To(d, b));
                }
            }
            return Some(Skip::Under(d));
        }
        let (irow, jrow) = (if d == 0 { &self.rows[0] } else { &self.rows[d - 1] }, &self.rows[d]);
        // `fuzzy_search_state` reads one cell of a byte's row (not the last byte of a key): the columns up to it.
        self.scratch.resize(self.term.len() + 1, 0);
        let row = &mut self.scratch[..=(d + 1).min(self.term.len())];
        for &b in self.bytes.iter().filter(|&&b| b > c) {
            levenshtein_row(d, p, b, &self.term, irow, jrow, row);
            if fuzzy_search_state(&bounds, d, p, b, |i| row[i]) != -1 {
                return Some(Skip::To(d, b));
            }
        }
        Some(Skip::Under(d))
    }

    fn new(token: &str, prefix: bool, cost: i32) -> Self {
        let mut term = token.as_bytes().to_vec();
        let mut bytes = term.clone();
        bytes.sort_unstable();
        bytes.dedup();
        if !prefix {
            term.push(0);
        }
        let init: Vec<i32> = (0..=term.len() as i32).collect();
        let (peq, mask, bits) = if term.len() <= 64 {
            let mut peq = Box::new([0u64; 256]);
            for (i, &b) in term.iter().enumerate() {
                peq[usize::from(b)] |= 1 << i;
            }
            let mask = if term.len() == 64 { u64::MAX } else { (1u64 << term.len()) - 1 };
            (Some(peq), mask, vec![BitRow { vp: mask, ..BitRow::default() }])
        } else {
            (None, 0, Vec::new())
        };
        Self {
            term,
            prefix,
            min_cost: cost,
            max_cost: cost,
            bits,
            peq,
            mask,
            rows: if mask == 0 { vec![init] } else { Vec::new() },
            prev: &[],
            valid: 0,
            decided: None,
            rejected_at_byte: false,
            bytes,
            scratch: Vec::new(),
        }
    }

    fn accepts(&mut self, key: &'k [u8]) -> bool {
        let shared = key.iter().zip(self.prev).take_while(|(a, b)| a == b).count();
        if let Some((depth, decision)) = self.decided
            && shared > depth
        {
            return decision;
        }
        let start = shared.min(self.valid);
        self.prev = key;
        self.valid = start;
        self.decided = None;
        let cols = self.term.len() + 1;
        // v31 stops iterating a leaf at `min(key_len, term_len + max_cost)` (key_len counts the NUL).
        let iter_len = (key.len() + 1).min(self.term.len() + self.max_cost.max(0) as usize);
        let mut d = start;
        while d < iter_len {
            let c = key.get(d).copied().unwrap_or(0);
            let p = if d == 0 { 0 } else { key[d - 1] };
            let last_key_char = c == 0;
            let bounds = FuzzyBounds {
                prefix: self.prefix,
                query: &self.term,
                min_cost: self.min_cost,
                max_cost: self.max_cost,
            };
            let action = if let Some(peq) = &self.peq {
                let row = if !self.prefix || !last_key_char {
                    self.bits[d].next(peq[usize::from(c)], d, self.mask)
                } else {
                    self.bits[d]
                };
                self.bits.truncate(d + 1);
                self.bits.push(row);
                fuzzy_search_state(&bounds, d, p, c, |i| row.cost(i))
            } else {
                if self.rows.len() <= d + 1 {
                    self.rows.resize(d + 2, vec![0; cols]);
                }
                if !self.prefix || !last_key_char {
                    let (before, after) = self.rows.split_at_mut(d + 1);
                    let irow = if d == 0 { &before[0] } else { &before[d - 1] };
                    levenshtein_row(d, p, c, &self.term, irow, &before[d], &mut after[0]);
                } else {
                    let (before, after) = self.rows.split_at_mut(d + 1);
                    after[0].copy_from_slice(&before[d]);
                }
                fuzzy_search_state(&bounds, d, p, c, |i| self.rows[d + 1][i])
            };
            if action != 0 {
                let accept = action == 1;
                self.decided = Some((d, accept));
                self.rejected_at_byte = !accept;
                self.valid = d;
                return accept;
            }
            d += 1;
            self.valid = d;
        }
        self.decided = Some((iter_len.saturating_sub(1), false));
        self.rejected_at_byte = false;
        false
    }
}

/// Whether `key` is within `max_cost` typos of `token` (any cost from 0), as v31's typo walk decides for one
/// tree leaf (`art_fuzzy_search` with `min_cost` 0); with `prefix`, keys extending such a prefix too.
pub fn fuzzy_accepts(token: &str, key: &str, prefix: bool, max_cost: u32) -> bool {
    let mut m = FuzzyMatcher::new(token, prefix, max_cost as i32);
    m.min_cost = 0;
    m.accepts(key.as_bytes())
}

// ---------------------------------------------------------------------------------------------------
// Candidates of one token in one field

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenOrder {
    Frequency,
    MaxScore,
}

/// Whether the list has a document in the filter: walks the smaller side, seeking in the list when the
/// filter is the smaller.
fn has_doc_in(postings: &Postings<'_>, filter: Option<&RoaringBitmap>) -> bool {
    match filter {
        None => !postings.is_empty(),
        Some(f) if (f.len() as usize) < postings.len() => {
            let mut c = postings.cursor();
            f.iter().any(|id| c.seek(id))
        }
        Some(f) => postings.ids().any(|id| f.contains(id)),
    }
}

/// Whether two lists share a document within the filter, walking the smallest of the three.
fn has_common_doc(a: &Postings<'_>, b: &Postings<'_>, filter: Option<&RoaringBitmap>) -> bool {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if let Some(f) = filter
        && (f.len() as usize) < small.len()
    {
        let (mut cs, mut cl) = (small.cursor(), large.cursor());
        return f.iter().any(|id| cs.seek(id) && cl.seek(id));
    }
    let mut c = large.cursor();
    small.ids().any(|id| c.seek(id) && filter.is_none_or(|f| f.contains(id)))
}

/// The documents holding every token in at least one of its fields, within `filter`, minus `excluded`.
/// The walk starts from the smallest of the filter and the tokens' lists and seeks the others with
/// cursors (v31 `or_iterator_t::intersect` with `skip_to`), so a few filtered documents never decode a
/// common token's whole list.
#[cfg(test)]
fn intersect_tokens(
    token_its: &[Vec<(usize, Postings<'_>)>],
    filter: Option<&RoaringBitmap>,
    excluded: &RoaringBitmap,
) -> RoaringBitmap {
    intersect_tokens_counted(token_its, filter, excluded, false).0
}

/// `intersect_tokens`, and with `count_all` also v31's `num_keyword_matches` (or_iterator.h:84): the
/// documents holding every token, the excluded ones included.
fn intersect_tokens_counted(
    token_its: &[Vec<(usize, Postings<'_>)>],
    filter: Option<&RoaringBitmap>,
    excluded: &RoaringBitmap,
    count_all: bool,
) -> (RoaringBitmap, usize) {
    let size = |its: &Vec<(usize, Postings<'_>)>| its.iter().map(|(_, p)| p.len()).sum::<usize>();
    let Some((lead, lead_size)) = token_its.iter().enumerate().map(|(i, its)| (i, size(its))).min_by_key(|x| x.1)
    else {
        return (RoaringBitmap::new(), 0);
    };
    let from_filter = filter.is_some_and(|f| (f.len() as usize) < lead_size);
    let mut driver = match filter {
        Some(f) if from_filter => f.clone(),
        _ => {
            let mut b = RoaringBitmap::new();
            for (_, p) in &token_its[lead] {
                b |= RoaringBitmap::from_sorted_iter(p.ids()).unwrap_or_default();
            }
            if let Some(f) = filter {
                b &= f;
            }
            b
        }
    };
    if !count_all {
        driver -= excluded;
    }
    let mut cursors: Vec<Vec<Cursor<'_>>> = token_its
        .iter()
        .enumerate()
        .filter(|(i, _)| from_filter || *i != lead)
        .map(|(_, its)| its.iter().map(|(_, p)| p.cursor()).collect())
        .collect();
    let mut out = RoaringBitmap::new();
    let mut matched = 0usize;
    'doc: for id in &driver {
        for token in &mut cursors {
            let mut held = false;
            for c in token.iter_mut() {
                held |= c.seek(id);
            }
            if !held {
                continue 'doc;
            }
        }
        matched += 1;
        if !count_all || !excluded.contains(id) {
            out.insert(id);
        }
    }
    (out, matched)
}

pub struct CandidateQuery<'a> {
    pub token: &'a str,
    pub cost: i32,
    pub max_words: usize,
    pub order: TokenOrder,
    pub prefix: bool,
    pub prev_token: Option<&'a str>,
    pub filter: Option<&'a RoaringBitmap>,
    pub universe: Option<&'a Universe>,
}

/// A search run with its filter evaluated only within `ids` (the documents of the query's own tokens), the
/// filter's full result being that one within `ids` (`Collection`'s lazy filter, v31 issue #858): `escaped` is set
/// when a term the search weighs against the filter holds a document outside `ids` (a typo, a synonym, a split
/// token), whose filter result is then not known; the caller searches again with the whole filter. A search that
/// did not escape saw only documents of `ids`, where the two filters agree, so it gives what the whole one gives.
#[derive(Debug, Default)]
pub struct Universe {
    pub ids: RoaringBitmap,
    pub escaped: std::sync::atomic::AtomicBool,
}

impl Universe {
    pub fn new(ids: RoaringBitmap) -> Self {
        Self { ids, escaped: Default::default() }
    }

    pub fn escaped(&self) -> bool {
        self.escaped.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn escape(&self) {
        self.escaped.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Marks an escape when `p` holds a document outside `ids`.
    fn check(&self, p: &Postings<'_>) {
        if self.escaped() {
            return;
        }
        if p.len() > self.ids.len() as usize || p.ids().any(|id| !self.ids.contains(id)) {
            self.escape();
        }
    }
}

/// The terms within `cost` typos of `token` (v31's typo walk of the term tree), in term order. The walk
/// skips every term under a prefix the matcher has already rejected, as the tree walk does, instead of
/// visiting each one, and past a rejected byte goes straight to the next byte of the token (`FuzzyMatcher::skip`).
/// One walk across the segments: it decides each term once, where a walk of each segment on its own read the
/// shallow prefixes every segment shares once per segment (a typo walk over 3 segments: 1.2–1.3× the CPU).
fn typo_matches<'t>(
    tf: &'t TextField,
    token: &str,
    prefix: bool,
    cost: i32,
    exact: Option<&str>,
) -> Vec<(&'t str, Postings<'t>)> {
    // The terms in [from, to) the walk accepts, in order, with their postings.
    let walk_range = |from: &str, to: Option<&str>| -> Vec<(&'t str, Postings<'t>)> {
        let mut out = Vec::new();
        let mut walk = tf.walk(from);
        let mut m = FuzzyMatcher::new(token, prefix, cost);
        let mut next: Vec<u8> = Vec::new();
        while let Some(term) = walk.next_term() {
            if to.is_some_and(|t| term >= t) {
                break;
            }
            if Some(term) == exact {
                continue;
            }
            if m.accepts(term.as_bytes()) {
                // A term the dictionary keeps with no live document left has none.
                if let Some(p) = walk.postings() {
                    out.push((term, p));
                }
                continue;
            }
            match m.skip() {
                None => {}
                Some(Skip::Under(0)) => break,
                Some(Skip::Under(n)) => walk.skip_prefix(&term.as_bytes()[..n]),
                Some(Skip::To(n, b)) => {
                    next.clear();
                    next.extend_from_slice(&term.as_bytes()[..n]);
                    next.push(b);
                    walk.seek_bytes(&next);
                }
            }
        }
        out
    };
    walk_dictionary(tf, walk_range)
}

/// `walk_range(from, to)` over the whole dictionary of `tf`, its results in term order. A big dictionary is walked by
/// ranges of first bytes: for walks where a term's acceptance depends on the term alone, the ranges' results in range
/// order are the whole walk's. Most walks prune most of the dictionary and end within a fraction of a millisecond, on
/// this thread. A walk still going after `WALK_ALONE` (a 2-typo prefix over the 300,000 terms of 100k documents'
/// texts, or a boolean query's leading wildcard, walks most of it) and with enough left at its pace so far to pay
/// for waking helpers (`WORTH_WAKES`) has its remaining ranges taken by as many of them as it pays for too
/// (`crate::helpers`), each taking the next range left until none is: the rayon pool did that walk in
/// parallel too, but its threads spin for a while before they sleep again, and every walk woke them all (a 2-typo
/// search spent 6.3 ms of CPU for 1.7 ms of answer, 1.5 ms on one core); threads started per walk cost more still.
pub(crate) fn walk_dictionary<T: Send>(
    tf: &TextField,
    walk_range: impl Fn(&str, Option<&str>) -> Vec<T> + Sync,
) -> Vec<T> {
    const PARALLEL_FROM: usize = 20_000;
    const WALK_ALONE: std::time::Duration = std::time::Duration::from_micros(250);
    // The helpers are worth waking for this many times what waking them costs (`helpers::wake_cost`) of walk left.
    const WORTH_WAKES: f64 = 4.0;
    if tf.term_slots() < PARALLEL_FROM {
        return walk_range("", None);
    }
    const BOUNDS: [&str; 38] = [
        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l",
        "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "{", "\u{80}",
    ];
    let ranges: Vec<(&str, Option<&str>)> = std::iter::once(("", Some(BOUNDS[0])))
        .chain(BOUNDS.windows(2).map(|w| (w[0], Some(w[1]))))
        .chain(std::iter::once((BOUNDS[BOUNDS.len() - 1], None)))
        .collect();
    let start = std::time::Instant::now();
    let mut out = Vec::new();
    let mut decided = false;
    for (k, &(from, to)) in ranges.iter().enumerate() {
        out.extend(walk_range(from, to));
        let rest = &ranges[k + 1..];
        if decided || rest.len() < 2 || start.elapsed() <= WALK_ALONE {
            continue;
        }
        decided = true;
        // The time left, from the terms walked so far and those left (a walk's pace over a range of its terms).
        let walked = tf.term_slots_between("", ranges[k].1).max(1);
        let left = tf.term_slots_between(rest[0].0, None);
        // As many helpers as the walk left pays for: with this thread, each takes `WORTH_WAKES` wakes' worth of it.
        let worth = WORTH_WAKES * crate::helpers::wake_cost().as_secs_f64();
        let helpers = ((start.elapsed().as_secs_f64() * left as f64 / walked as f64 / worth) as usize)
            .saturating_sub(1)
            .min(crate::helpers::available());
        if helpers > 0 {
            let next = std::sync::atomic::AtomicUsize::new(0);
            let done: std::sync::Mutex<Vec<(usize, Vec<T>)>> = std::sync::Mutex::new(Vec::with_capacity(rest.len()));
            crate::helpers::run(
                &|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(from, to)) = rest.get(i) else { break };
                        mine.push((i, walk_range(from, to)));
                    }
                    done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).extend(mine);
                },
                helpers,
            );
            let mut done = done.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
            done.sort_unstable_by_key(|(i, _)| *i);
            out.extend(done.into_iter().flat_map(|(_, v)| v));
            break;
        }
    }
    out
}

/// The documents whose terms hold `token` inside (v31's infix match, index.cpp:6404): at most `max_extra_prefix`
/// bytes before it and `max_extra_suffix` after.
fn infix_ids(tf: &TextField, token: &str, o: &TextOptions) -> RoaringBitmap {
    let mut ids = RoaringBitmap::new();
    let mut walk = tf.walk("");
    while let Some(term) = walk.next_term() {
        let Some(start) = term.find(token) else { continue };
        if start <= o.max_extra_prefix
            && term.len() - (start + token.len()) <= o.max_extra_suffix
            && let Some(p) = walk.postings()
        {
            ids |= RoaringBitmap::from_sorted_iter(p.ids()).unwrap_or_default();
        }
    }
    ids
}

/// The terms a dictionary walk found, by (the field's terms, token, prefix, cost): the same for every query of a
/// search, so walked once (a 20-word query dropped its words one at a time and walked each again: 75% of it).
pub type WalkCache<'a> = HashMap<(usize, String, bool, i32), Vec<(&'a str, Postings<'a>)>>;

/// v31 `art_fuzzy_search_i` with `min_cost == max_cost == cost`.
fn fuzzy_leaves<'a>(
    ix: &Index,
    tf: &'a TextField,
    q: &CandidateQuery<'_>,
    exclude: &mut HashSet<String>,
    walks: &mut WalkCache<'a>,
) -> Vec<String> {
    let exact = tf.contains_term(q.token).then_some(q.token);
    let prev_leaf = q.prev_token.and_then(|p| tf.get(p));
    let matched: Vec<(&str, Postings<'_>)> = if q.cost == 0 && !q.prefix {
        Vec::new()
    } else {
        let key = (std::ptr::from_ref::<TextField>(tf) as usize, q.token.to_string(), q.prefix, q.cost);
        walks
            .entry(key)
            .or_insert_with(|| {
                if q.cost == 0 {
                    let mut m = Vec::new();
                    for (term, postings) in tf.range_from(q.token) {
                        if !term.starts_with(q.token) {
                            break;
                        }
                        if Some(term) != exact {
                            m.push((term, postings));
                        }
                    }
                    m
                } else {
                    typo_matches(tf, q.token, q.prefix, q.cost, exact)
                }
            })
            .clone()
    };
    let valid = |postings: &Postings<'_>| match (q.prev_token, &prev_leaf) {
        (Some(_), Some(prev)) => has_common_doc(prev, postings, q.filter),
        _ => has_doc_in(postings, q.filter),
    };
    let mut ranked: Vec<(&str, Postings<'_>)> = matched
        .into_iter()
        .filter(|(t, p)| {
            if exclude.contains(*t) {
                return false;
            }
            if let Some(u) = q.universe {
                u.check(p);
            }
            valid(p)
        })
        .collect();
    match q.order {
        TokenOrder::Frequency => ranked.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0))),
        TokenOrder::MaxScore => {
            // A term whose documents have no points (no default sorting field, or none set on them) scores its
            // document count, as v31's leaf does (`USE_FREQUENCY_SCORE`, art.cpp:430): it ranked those by term.
            let score = |p: &Postings<'_>| match ix.max_points(p) {
                i64::MIN => p.len() as i64,
                s => s,
            };
            let mut keyed: Vec<(i64, &str, Postings<'_>)> =
                ranked.into_iter().map(|(t, p)| (score(&p), t, p)).collect();
            keyed.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
            ranked = keyed.into_iter().map(|(_, t, p)| (t, p)).collect();
        }
    }
    ranked.truncate(q.max_words * 4);
    let mut results: Vec<String> = Vec::with_capacity(ranked.len() + 1);
    for (t, _) in &ranked {
        exclude.insert((*t).to_string());
        results.push((*t).to_string());
    }
    if let Some(e) = exact
        && q.cost == 0
        && !exclude.contains(e)
    {
        if let (Some(u), Some(p)) = (q.universe, tf.get(e)) {
            u.check(&p);
        }
        results.insert(0, e.to_string());
        exclude.insert(e.to_string());
    }
    results.truncate(q.max_words);
    results
}

// ---------------------------------------------------------------------------------------------------
// Scoring

/// One query token as searched (v31 `token_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QToken {
    pub position: usize,
    pub value: String,
    pub is_prefix_searched: bool,
    pub root_len: usize,
    pub num_typos: u32,
}

/// A `query_by` field after weighting (v31 `search_field_t`).
#[derive(Debug, Clone)]
pub struct SearchField {
    pub name: String,
    /// The index key (`Field::faceted_name`).
    pub str_name: String,
    pub weight: i64,
    pub num_typos: u32,
    pub prefix: bool,
    pub is_array: bool,
    pub locale: String,
    /// `infix` for this field (`off`, `always`, `fallback`).
    pub infix: Enable,
    /// The schema field has `infix: true` (v31 keeps an infix index for it).
    pub infix_index: bool,
}

#[derive(Debug, Clone)]
pub struct TextOptions {
    pub match_type: TextMatchType,
    pub prioritize_exact_match: bool,
    pub prioritize_token_position: bool,
    pub prioritize_num_matching_fields: bool,
    pub token_order: TokenOrder,
    pub typo_tokens_threshold: usize,
    pub drop_tokens_threshold: usize,
    pub drop_tokens_mode: DropTokensParam,
    pub max_candidates: usize,
    pub min_len_1typo: usize,
    pub min_len_2typo: usize,
    pub exhaustive_search: bool,
    pub enable_typos_for_numerical_tokens: bool,
    pub enable_typos_for_alpha_numerical_tokens: bool,
    /// `split_join_tokens`.
    pub split_join_tokens: Enable,
    /// `max_extra_prefix` / `max_extra_suffix`: how many bytes an infix match may have before / after the query.
    pub max_extra_prefix: usize,
    pub max_extra_suffix: usize,
    /// The search's stopword set (`stopwords`), already taken out of the typed query; the tokens a split or a join
    /// of them makes go through it too.
    pub stopwords: Option<std::collections::BTreeSet<String>>,
}

impl TextOptions {
    /// Whether `token` is one of the search's stopwords, as the query's parse reads them (a field kept as written
    /// compares its token lowercased).
    pub fn is_stopword(&self, token: &str) -> bool {
        self.stopwords.as_ref().is_some_and(|s| s.contains(token) || s.contains(&token.to_lowercase()))
    }
}

/// v31 `token_positions_t`.
#[derive(Debug, Clone, Default)]
pub struct TokenPositions {
    pub last_token: bool,
    pub positions: Vec<u16>,
}

/// v31 `posting_list_t::get_offsets(its, array_token_pos)` (posting_list.cpp:828) for one document.
pub(crate) fn array_token_positions(postings: &[&[u32]]) -> BTreeMap<usize, Vec<TokenPositions>> {
    let mut out: BTreeMap<usize, Vec<TokenPositions>> = BTreeMap::new();
    for p in postings {
        let offsets: &[u32] = p;
        let end = offsets.len();
        let mut i = 0;
        let mut positions: Vec<u16> = Vec::new();
        let mut prev_pos: i64 = -1;
        let mut is_last_token = false;
        while i < end {
            let pos = offsets[i];
            i += 1;
            if pos == 0 {
                is_last_token = true;
                i += 1;
                continue;
            }
            if i64::from(pos) == prev_pos {
                if !positions.is_empty() {
                    let array_index = offsets.get(i).copied().unwrap_or(0) as usize;
                    is_last_token = false;
                    if i + 1 < end && offsets[i + 1] == 0 {
                        is_last_token = true;
                        i += 1;
                    }
                    out.entry(array_index)
                        .or_default()
                        .push(TokenPositions { last_token: is_last_token, positions: std::mem::take(&mut positions) });
                }
                i += 1;
                prev_pos = -1;
                continue;
            }
            prev_pos = i64::from(pos);
            positions.push((pos as u16).wrapping_sub(1));
        }
        if !positions.is_empty() {
            out.entry(0).or_default().push(TokenPositions { last_token: is_last_token, positions });
        }
    }
    out
}

/// v31 `posting_list_t::get_first_offset` (posting_list.cpp:1900).
fn first_offset(o: &[u32], is_array: bool) -> usize {
    if is_array {
        let mut prev: i64 = -1;
        let mut min = usize::MAX;
        let mut i = 0;
        while i < o.len() {
            let pos = o[i];
            i += 1;
            if (pos as usize) < min {
                min = pos as usize;
            }
            if i64::from(pos) == prev {
                if i + 1 < o.len() && o[i + 1] == 0 {
                    i += 1;
                }
                i += 1;
                prev = -1;
                continue;
            }
            prev = i64::from(pos);
        }
        if min == usize::MAX { 0 } else { min }
    } else {
        o.first().copied().unwrap_or(0) as usize
    }
}

/// What v31 `Match` (include/match_score.h) works out for one document's token positions.
#[derive(Debug, Clone, Default)]
pub struct MatchInfo {
    pub words_present: u8,
    pub distance: u8,
    pub max_offset: u8,
    pub exact_match: u8,
    /// With `populate_window`: per token id, its offset in the best window, `u16::MAX` when outside it.
    pub window: Vec<u16>,
}

/// v31 `Match(doc_id, token_offsets, populate_window, check_exact_match)`.
pub fn match_window(token_offsets: &[TokenPositions], populate_window: bool, check_exact_match: bool) -> MatchInfo {
    #[derive(Clone, Copy)]
    struct TokenOffset {
        token_id: usize,
        offset: u16,
        offset_index: usize,
    }
    let tokens_size = token_offsets.len().min(WINDOW_SIZE);
    let mut window: Vec<TokenOffset> = (0..tokens_size)
        .map(|t| TokenOffset { token_id: t, offset: token_offsets[t].positions[0], offset_index: 0 })
        .collect();
    let mut best_window: Vec<u16> =
        if populate_window { window.iter().map(|t| t.offset).collect() } else { Vec::new() };
    let mut best_num_match = 1usize;
    let mut best_displacement = MAX_DISPLACEMENT as usize;
    let mut max_offset: u8 = 0;
    let mut prev_min_offset: i64 = -1;
    while window.len() > 1 {
        // Descending by offset, ties placed as v31's `sort2`/`sort3`/`std::sort` place them (insertion sort
        // below 17 elements, so stable).
        if window.len() == 3 {
            sort3(&mut window, |t| t.offset);
        } else {
            window.sort_by_key(|t| std::cmp::Reverse(t.offset));
        }
        let min_offset = window[window.len() - 1].offset as usize;
        if (min_offset as i64) < prev_min_offset {
            break;
        }
        prev_min_offset = min_offset as i64;
        let mut this_displacement = 0usize;
        let mut this_num_match = 0usize;
        let mut this_window: Vec<u16> = if populate_window { vec![MAX_DISPLACEMENT; tokens_size] } else { Vec::new() };
        for i in 0..window.len() {
            if (window[i].offset as usize - min_offset) <= WINDOW_SIZE {
                let next_offset = if i == window.len() - 1 { window[i].offset } else { window[i + 1].offset };
                this_displacement += (window[i].offset - next_offset) as usize;
                this_num_match += 1;
                if populate_window {
                    this_window[window[i].token_id] = window[i].offset;
                }
            }
        }
        if this_num_match > best_num_match
            || (this_num_match == best_num_match && this_displacement < best_displacement)
        {
            best_displacement = this_displacement;
            best_num_match = this_num_match;
            max_offset = window[0].offset.min(255) as u8;
            if populate_window {
                best_window = this_window;
            }
        }
        if best_num_match == tokens_size && best_displacement == window.len() - 1 {
            break;
        }
        let smallest = window.pop().expect("window has more than one entry");
        let offs = &token_offsets[smallest.token_id].positions;
        if smallest.offset == *offs.last().expect("positions are not empty") {
            continue;
        }
        let next = smallest.offset_index + 1;
        window.push(TokenOffset { token_id: smallest.token_id, offset: offs[next], offset_index: next });
    }
    if best_displacement == MAX_DISPLACEMENT as usize {
        best_displacement = 0;
    }
    let mut m = MatchInfo {
        words_present: best_num_match as u8,
        distance: best_displacement as u8,
        max_offset,
        exact_match: 0,
        window: best_window,
    };
    if check_exact_match {
        let n = token_offsets.len();
        let distance = m.distance as usize;
        if distance > n - 1 {
            return m;
        }
        let mut last_token_index: i64 = -1;
        let mut total_offsets = 0usize;
        for tp in token_offsets {
            if tp.last_token && !tp.positions.is_empty() {
                last_token_index = i64::from(*tp.positions.last().expect("not empty"));
            }
            total_offsets += tp.positions.len();
            if total_offsets > n && distance == n - 1 {
                return m;
            }
        }
        if last_token_index == n as i64 - 1 && ((total_offsets == n && distance == n - 1) || distance < n - 1) {
            m.exact_match = 1;
        }
    }
    m
}

/// v31 `Match::sort3`: three elements in descending order through its comparison network.
fn sort3<T: Copy>(a: &mut [T], key: impl Fn(&T) -> u16) {
    let (x, y, z) = (key(&a[0]), key(&a[1]), key(&a[2]));
    if x > y {
        if y > z {
        } else if x > z {
            a.swap(1, 2);
        } else {
            let t = a[0];
            a[0] = a[2];
            a[2] = a[1];
            a[1] = t;
        }
    } else if x > z {
        a.swap(0, 1);
    } else if z > y {
        a.swap(0, 2);
    } else {
        let t = a[0];
        a[0] = a[1];
        a[1] = a[2];
        a[2] = t;
    }
}

/// `Match::get_match_score`.
pub(crate) fn match_score(
    words_present: u64,
    unique_words: u64,
    total_cost: u32,
    distance: u8,
    exact: u8,
    max_offset: u8,
    synonym: u8,
) -> u64 {
    (words_present << 40)
        | (unique_words << 32)
        | (u64::from(255 - total_cost.min(255)) << 24)
        | (u64::from(100u8.wrapping_sub(distance)) << 16)
        | (u64::from(exact) << 12)
        | (u64::from(255 - max_offset) << 4)
        | u64::from(synonym)
}

/// How a query relates to the synonym variants of the search (v31's `syn_orig_num_tokens`, `orig_num_tokens`,
/// `is_synonym_query` and `demote_synonym_match` arguments).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SynCtx {
    /// -1 without synonym variants, else the longest of the query and its variants.
    pub syn_orig_num_tokens: i64,
    pub orig_num_tokens: usize,
    pub is_synonym_query: bool,
    pub demote_synonym_match: bool,
}

impl SynCtx {
    pub const NONE: SynCtx =
        SynCtx { syn_orig_num_tokens: -1, orig_num_tokens: 0, is_synonym_query: false, demote_synonym_match: false };
}

/// v31 `Index::score_results2` (index.cpp:7211): one field's match score.
fn score_field(
    postings: &[&[u32]],
    is_array: bool,
    total_cost: u32,
    single_exact_query_token: bool,
    num_query_tokens: usize,
    o: &TextOptions,
    syn: &SynCtx,
) -> i64 {
    let score = score_field_parts(postings, is_array, total_cost, single_exact_query_token, num_query_tokens, o, syn);
    if syn.is_synonym_query && syn.demote_synonym_match {
        // typesense#3195: a demoted synonym match keeps its words, unique words and typos, and its proximity,
        // verbatim and position parts are compressed below the least proximity a direct match has (90), so the
        // query's own matches rank first when those are equal (v31: a closer synonym window outranked them).
        const LOW_QUALITY: i64 = (1 << 24) - 1;
        (score & !LOW_QUALITY) | ((score & LOW_QUALITY) >> 4)
    } else {
        score
    }
}

fn score_field_parts(
    postings: &[&[u32]],
    is_array: bool,
    total_cost: u32,
    single_exact_query_token: bool,
    num_query_tokens: usize,
    o: &TextOptions,
    syn: &SynCtx,
) -> i64 {
    let synonym_score = u8::from(!(syn.is_synonym_query && syn.demote_synonym_match));
    // A synonym variant counts as the whole original query; not in its dropped-token searches, which have no
    // original length (typesense#3195).
    let normalize_synonym = syn.is_synonym_query && syn.syn_orig_num_tokens != -1;
    if postings.len() <= 1 {
        let p = postings[0];
        let verbatim = u8::from(
            o.prioritize_exact_match
                && single_exact_query_token
                && crate::positions::single_token_verbatim(p, is_array),
        );
        // A one-token synonym variant counts as the whole original query.
        let (words_present, distance) = if num_query_tokens == 1 && normalize_synonym {
            (syn.syn_orig_num_tokens as u64, (syn.syn_orig_num_tokens - 1) as u8)
        } else {
            (1, 0)
        };
        let max_offset = if o.prioritize_token_position {
            let first = first_offset(p, is_array);
            if first == 0 { 0 } else { (first - 1).min(255) as u8 }
        } else {
            255
        };
        // `Match(words_present, …)` keeps the count in a byte.
        return match_score(
            words_present & 0xFF,
            words_present,
            total_cost,
            distance,
            verbatim,
            max_offset,
            synonym_score,
        ) as i64;
    }
    let mut best: u64 = 0;
    for token_positions in array_token_positions(postings).values() {
        if token_positions.is_empty() {
            continue;
        }
        let m = match_window(token_positions, false, o.prioritize_exact_match);
        let s = match_score(
            u64::from(m.words_present),
            postings.len() as u64,
            total_cost,
            m.distance,
            m.exact_match,
            m.max_offset,
            synonym_score,
        );
        let mut this_words_present = (s >> 40) & 0xFF;
        let mut unique_words = if is_array { this_words_present } else { (s >> 32) & 0xFF };
        let mut typo_score = (s >> 24) & 0xFF;
        let mut proximity = (s >> 16) & 0xFF;
        let verbatim = (s >> 12) & 0xF;
        let mut offset_score = if o.prioritize_token_position { (s >> 4) & 0xFF } else { 0 };
        let synonym_score = s & 0xF;
        if normalize_synonym && num_query_tokens == postings.len() {
            // Only a window that covers every word counts as the whole synonym: words far apart fall outside it, and
            // made a spread-out synonym match outrank an exact one (typesense#3129).
            let n = postings.len() as u64;
            if unique_words == n {
                unique_words = syn.syn_orig_num_tokens as u64;
            }
            if this_words_present == n {
                this_words_present = syn.syn_orig_num_tokens as u64;
            }
        }
        if syn.is_synonym_query && syn.syn_orig_num_tokens > 0 && syn.orig_num_tokens > 0 {
            // Scaled to the original query's length (index.cpp:7292), with v31's unsigned arithmetic.
            let rel = syn.orig_num_tokens as f64 / syn.syn_orig_num_tokens as f64;
            let scale = |v: u64| -> u64 { (v as f64 * rel).min(255.0) as u64 };
            this_words_present = scale(this_words_present);
            unique_words = scale(unique_words);
            typo_score = 255u64.wrapping_sub(scale(255u64.wrapping_sub(typo_score)));
            proximity = 100u64.wrapping_sub(scale(100u64.wrapping_sub(proximity)));
            let reversed_offset = scale(255u64.wrapping_sub(offset_score));
            offset_score = if o.prioritize_token_position { 255u64.wrapping_sub(reversed_offset) } else { 0 };
        }
        let m = (this_words_present << 40)
            | (unique_words << 32)
            | (typo_score << 24)
            | (proximity << 16)
            | (verbatim << 12)
            | (offset_score << 4)
            | synonym_score;
        best = best.max(m);
    }
    best as i64
}

// ---------------------------------------------------------------------------------------------------
// The search

/// What the searched tokens were (v31 `token_leaf` in `qtoken_set`), for highlighting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QTokenLeaf {
    pub root_len: usize,
    pub num_typos: u32,
    pub is_prefix_searched: bool,
}

/// A map from seq ids: hashed with FxHash (one lookup per candidate document; SipHash cost more than the lookup).
pub type IdMap<V> = HashMap<u32, V, rustc_hash::FxBuildHasher>;

#[derive(Debug, Default)]
pub struct TextResults {
    /// Best result per document (the topster keeps the highest per key).
    pub best: IdMap<Scored>,
    /// Every matching document (`all_result_ids`).
    pub ids: RoaringBitmap,
    pub searched_query_tokens: Vec<Vec<String>>,
    /// The query (index in `searched_query_tokens`) that gave each document its best result (v31 `KV::query_index`).
    pub query_index: IdMap<u32>,
    pub qtoken_set: BTreeMap<String, QTokenLeaf>,
    /// `best` holds only the `TextSearch::top_only` best documents (every other match ranks below all of them).
    pub top_only: bool,
}

impl TextResults {
    /// Room for the first batch of `n` candidates in the per-document maps (they grew a rehash at a time: 8% of a
    /// short prefix's search over 7.7M documents). Only while empty: a later batch repeats documents already in, so
    /// reserving its size again could hold far more than the documents found; those grow as before.
    fn reserve(&mut self, n: usize) {
        if self.best.is_empty() {
            self.best.reserve(n);
            self.query_index.reserve(n);
        }
    }
}

#[derive(Debug, Clone)]
struct TokCandidates {
    token: QToken,
    cost: u32,
    prefix_search: bool,
    candidates: Vec<String>,
}

pub struct TextSearch<'a, F: FnMut(u32, i64) -> Scored> {
    pub ix: &'a Index,
    pub fields: &'a [SearchField],
    pub filter: Option<&'a RoaringBitmap>,
    /// With a filter evaluated within these documents only (see `Universe`).
    pub universe: Option<&'a Universe>,
    pub excluded: &'a RoaringBitmap,
    pub opts: &'a TextOptions,
    /// Sort scores for a document given its aggregated text-match score.
    pub scorer: F,
    pub results: TextResults,
    /// Under group_by, `typo_tokens_threshold` counts groups (index.cpp:5254).
    pub group: Option<&'a crate::group::GroupSpec<'a>>,
    /// The query's synonym variants (v31 `q_synonyms`, from `synonym_reduction`).
    pub synonyms: Vec<Vec<String>>,
    pub demote_synonym_match: bool,
    /// Whether the search has curated documents (v31 `curated_ids`, left out like `excluded`).
    pub has_curated: bool,
    /// The curated documents themselves (the infix matches leave them out, not the `-` exclusions).
    pub curated_ids: Option<&'a RoaringBitmap>,
    /// v31 `search_cutoff_ms`: past it the search stops and keeps what it found.
    pub budget: Option<&'a crate::budget::Budget>,
    /// Whether `scorer` uses the text-match score (a `_text_match` sort). When not, a document's sort scores are the
    /// same whichever query matched it (the first is kept, as when they tie) and its text match is not reported, so
    /// it is not computed: `U.S.` sorted by date over 8.85M documents scored 1.8M of them for nothing.
    pub text_score_needed: bool,
    /// Only the token lists the search tries are wanted (`results.searched_query_tokens`, a prefix filter's candidates),
    /// with the matches each finds (its choices depend on how many there are): no document is scored or kept.
    pub searched_only: bool,
    /// When the first sort is not the text match (`sort_by=start_date:desc`, text match only breaking ties), the
    /// number of results the ranking keeps (the topster's size): the matches are then only recorded, and at the end
    /// the text match is computed for the documents whose first sort value can reach that many (`finish_lazy`); the
    /// others keep no best score (the ranking scores them with a text match of 0, which cannot change their place).
    /// `U.S.` sorted by date over 8.85M documents computed it for 1.8M of them to keep 250.
    pub lazy_top: Option<usize>,
    lazy: Vec<LazyQuery>,
    /// When the text match is the first sort: keep only this many best documents in `results.best` (v31's topster),
    /// each document with its best score over the queries; a document left out has that many better ones, so the
    /// ranking needs no more. Searching `ab` in the titles of 8.85M documents kept 4.7M best scores and ranked them all.
    pub top_only: Option<usize>,
    /// The kept documents' scores, lowest first (entries of documents since improved or evicted are skipped).
    top_heap: std::collections::BinaryHeap<std::cmp::Reverse<Scored>>,
    /// Under `top_only`, the scores of the running query, cut to its `top_only` best whenever it fills: a document
    /// outside its query's best cannot be in the overall best (as many documents beat it there), and offering every
    /// score to the topster evicted one document per match (they come in ascending ids, which win ties).
    pending: Vec<Scored>,
    /// Postings looked up by (search field, term): a long query repeats words, and every query of the search (typo
    /// costs, dropped tokens) looked each one up again in every field's dictionary.
    lookups: Vec<HashMap<String, Option<Postings<'a>>>>,
    /// Dictionary walks for typo and prefix candidates, done once per search (`WalkCache`).
    walks: WalkCache<'a>,
    /// v31 `num_keyword_matches`: the last candidate combination's matches, excluded ones included.
    num_keyword_matches: usize,
    query_hashes: HashSet<Vec<String>>,
}

/// v31 `Index::get_bounded_typo_cost` (index.cpp:7168).
fn bounded_typo_cost(max_cost: usize, token: &str, o: &TextOptions) -> usize {
    if !o.enable_typos_for_alpha_numerical_tokens && token.bytes().any(|c| !c.is_ascii_alphanumeric()) {
        return 0;
    }
    if !o.enable_typos_for_numerical_tokens && token.bytes().all(|c| c.is_ascii_digit()) {
        return 0;
    }
    let len = token.len();
    if len < o.min_len_1typo {
        return 0;
    }
    if len < o.min_len_2typo {
        return max_cost.min(1);
    }
    max_cost.min(2)
}

impl<'a, F: FnMut(u32, i64) -> Scored> TextSearch<'a, F> {
    pub fn new(
        ix: &'a Index,
        fields: &'a [SearchField],
        filter: Option<&'a RoaringBitmap>,
        excluded: &'a RoaringBitmap,
        opts: &'a TextOptions,
        scorer: F,
    ) -> Self {
        Self {
            ix,
            fields,
            filter,
            universe: None,
            excluded,
            opts,
            scorer,
            results: TextResults::default(),
            group: None,
            synonyms: Vec::new(),
            demote_synonym_match: false,
            has_curated: false,
            curated_ids: None,
            budget: None,
            text_score_needed: true,
            searched_only: false,
            lazy_top: None,
            lazy: Vec::new(),
            top_only: None,
            top_heap: std::collections::BinaryHeap::new(),
            pending: Vec::new(),
            lookups: Vec::new(),
            walks: HashMap::new(),
            num_keyword_matches: 0,
            query_hashes: HashSet::new(),
        }
    }

    fn field_terms(&self, f: &SearchField) -> Option<&'a TextField> {
        self.ix.text.get(&f.str_name)
    }

    /// v31 `Index::do_infix_search` (index.cpp:6377), after `run`: for each field searched with `infix: always`
    /// (or `fallback` while nothing matched), the documents holding a term that contains the query's first
    /// token at most `max_extra_prefix` bytes in and with at most `max_extra_suffix` bytes after it. They are
    /// scored with a text match of 100 (a document the keyword search found keeps its better score), the
    /// curated documents left out and the filter applied.
    pub fn run_infix(&mut self, tokens: &[QToken]) -> Result<(), String> {
        let Some(first_token) = tokens.first().map(|t| t.value.as_str()) else { return Ok(()) };
        let o = self.opts;
        // An infix match is any term of the dictionary: not within a lazy filter's documents.
        if let Some(u) = self.universe {
            u.escape();
        }
        // Deviation (v31 issue #2374): v31 adds every document a field's term holds the first token in, whatever the
        // other tokens, so `thomas name` with `drop_tokens_threshold: 0` found `Thomas Smith` through
        // `thomas.smith@…`. Here a query of several tokens first takes the documents every token reaches, in a field
        // as a word (or the last token's prefix) or inside a word of an infix field; the first token alone (v31's, a
        // query with its other tokens dropped) follows unless `drop_tokens_threshold` is 0.
        // A field asked for infix without an infix index answers with v31's error, below.
        let asked =
            |f: &SearchField, none_yet: bool| f.infix == Enable::Always || (f.infix == Enable::Fallback && none_yet);
        let none_yet = self.results.ids.is_empty();
        if tokens.len() > 1 && self.fields.iter().all(|f| !asked(f, none_yet) || f.infix_index) {
            let infix_fields: Vec<&SearchField> = self.fields.iter().filter(|f| asked(f, none_yet)).collect();
            if !infix_fields.is_empty() && !self.filter.is_some_and(RoaringBitmap::is_empty) {
                let mut all: Option<RoaringBitmap> = None;
                for t in tokens {
                    let mut reach = RoaringBitmap::new();
                    for f in self.fields {
                        let Some(tf) = self.field_terms(f) else { continue };
                        if t.is_prefix_searched && f.prefix {
                            for (term, postings) in tf.range_from(&t.value) {
                                if !term.starts_with(t.value.as_str()) {
                                    break;
                                }
                                reach |= RoaringBitmap::from_sorted_iter(postings.ids()).unwrap_or_default();
                            }
                        } else if let Some(postings) = tf.get(&t.value) {
                            reach |= RoaringBitmap::from_sorted_iter(postings.ids()).unwrap_or_default();
                        }
                    }
                    for f in &infix_fields {
                        if let Some(tf) = self.field_terms(f) {
                            reach |= infix_ids(tf, &t.value, o);
                        }
                    }
                    let next = match all {
                        None => reach,
                        Some(a) => a & reach,
                    };
                    let empty = next.is_empty();
                    all = Some(next);
                    if empty {
                        break;
                    }
                }
                let mut ids = all.unwrap_or_default();
                if let Some(c) = self.curated_ids {
                    ids -= c;
                }
                if let Some(fl) = self.filter {
                    ids &= fl;
                }
                if !ids.is_empty() {
                    if self.top_only.is_none() {
                        self.results.reserve(ids.len() as usize);
                    }
                    let q = self.results.searched_query_tokens.len() as u32;
                    for seq_id in &ids {
                        let kv = (self.scorer)(seq_id, 100);
                        self.offer(seq_id, kv, q);
                    }
                    self.results.ids |= &ids;
                    self.results.searched_query_tokens.push(Vec::new());
                }
            }
            if o.drop_tokens_threshold == 0 && !o.exhaustive_search {
                return Ok(());
            }
        }
        for f in self.fields {
            let wanted = f.infix == Enable::Always || (f.infix == Enable::Fallback && self.results.ids.is_empty());
            if !wanted {
                continue;
            }
            // A filter that matched nothing is not applied to another result set (index.cpp:6410).
            if self.filter.is_some_and(RoaringBitmap::is_empty) {
                continue;
            }
            if !f.infix_index {
                return Err(format!(
                    "Could not find `{}` in the infix index. Make sure to enable infix search by specifying `infix: true` in the schema.",
                    f.name
                ));
            }
            let mut ids = RoaringBitmap::new();
            if let Some(tf) = self.field_terms(f) {
                ids = infix_ids(tf, first_token, o);
            }
            if ids.is_empty() {
                continue;
            }
            if let Some(c) = self.curated_ids {
                ids -= c;
            }
            if let Some(fl) = self.filter {
                ids &= fl;
            }
            if self.top_only.is_none() {
                self.results.reserve(ids.len() as usize);
            }
            for seq_id in &ids {
                let kv = (self.scorer)(seq_id, 100);
                let q = self.results.searched_query_tokens.len() as u32;
                self.offer(seq_id, kv, q);
            }
            self.results.ids |= &ids;
            self.results.searched_query_tokens.push(Vec::new());
        }
        Ok(())
    }

    /// v31 `Index::search` for a non-wildcard query without infix (index.cpp:3880): the typo loop, split/joined
    /// tokens, the synonym variants (`synonyms`, from the search's synonym sets), then dropping tokens of the
    /// query and of each variant while fewer than `drop_tokens_threshold` documents matched.
    pub fn run(&mut self, query_tokens: &[QToken]) {
        self.run_queries(query_tokens);
        self.finish_lazy();
    }

    fn run_queries(&mut self, query_tokens: &[QToken]) {
        if self.filter.is_some_and(RoaringBitmap::is_empty) || self.budget.is_some_and(crate::budget::Budget::expired) {
            return;
        }
        let n = query_tokens.len();
        let o = self.opts;
        // index.cpp:3893: the variants, and `syn_orig_num_tokens` = the longest of the query and its variants.
        let mut syn_orig_num_tokens: i64 = if self.synonyms.is_empty() { -1 } else { n as i64 };
        let last_orig = query_tokens.last().map(|t| t.value.as_str());
        let syn_queries: Vec<Vec<QToken>> = self
            .synonyms
            .iter()
            .filter(|sv| !sv.is_empty())
            .map(|sv| {
                let last = sv.len() - 1;
                sv.iter()
                    .enumerate()
                    .map(|(j, v)| QToken {
                        position: j,
                        value: v.clone(),
                        // Prefix only on a last token that is the query's own last token.
                        is_prefix_searched: j == last && Some(sv[last].as_str()) == last_orig,
                        root_len: v.len(),
                        num_typos: 0,
                    })
                    .collect()
            })
            .collect();
        for sq in &syn_queries {
            syn_orig_num_tokens = syn_orig_num_tokens.max(sq.len() as i64);
        }
        let orig = SynCtx {
            syn_orig_num_tokens,
            orig_num_tokens: n,
            is_synonym_query: false,
            demote_synonym_match: self.demote_synonym_match,
        };
        self.fuzzy_search_fields(query_tokens, &[], orig, o.typo_tokens_threshold);
        // index.cpp:3972: split or joined tokens, when nothing matched (`fallback`) or always; the first field
        // that resolves gives the query.
        if o.split_join_tokens == Enable::Always
            || (self.results.ids.is_empty() && o.split_join_tokens == Enable::Fallback)
        {
            let orig_values: Vec<String> = query_tokens.iter().map(|t| t.value.clone()).collect();
            let resolved = self.fields.iter().find_map(|f| self.resolve_space_as_typos(&orig_values, f));
            // A split or a join is the query's words too, so a stopword it makes goes as the typed ones did (v31
            // searched and highlighted it: typesense#3210, `zoeken` split into `zoek en` with `en` a stopword).
            let resolved = resolved.map(|r| r.into_iter().filter(|t| !o.is_stopword(t)).collect::<Vec<_>>());
            if let Some(resolved) = resolved.filter(|r| !r.is_empty()) {
                let last = resolved.len() - 1;
                let tokens: Vec<QToken> = resolved
                    .iter()
                    .enumerate()
                    .map(|(j, v)| QToken {
                        position: j,
                        value: v.clone(),
                        is_prefix_searched: j == last && orig_values.last() == Some(v),
                        root_len: v.len(),
                        num_typos: 0,
                    })
                    .collect();
                let ctx = SynCtx { orig_num_tokens: tokens.len(), ..orig };
                self.fuzzy_search_fields(&tokens, &[], ctx, o.typo_tokens_threshold);
            }
        }
        // v31 `do_synonym_search` (index.cpp:6321): each variant on its own, stopping at the first typo cost
        // that finds anything (`typo_tokens_threshold` 0).
        for sq in &syn_queries {
            self.query_hashes.clear();
            let ctx = SynCtx { is_synonym_query: true, ..orig };
            self.fuzzy_search_fields(sq, &[], ctx, 0);
        }
        if !(o.exhaustive_search || (self.results.ids.len() as usize) < o.drop_tokens_threshold) {
            return;
        }
        let all_queries: Vec<&[QToken]> =
            std::iter::once(query_tokens).chain(syn_queries.iter().map(Vec::as_slice)).collect();
        for (qi, q) in all_queries.into_iter().enumerate() {
            self.drop_tokens(q, qi != 0);
        }
    }

    /// index.cpp:4044: one query's dropped-token searches, right to left then left to right (or both sides). A
    /// synonym variant's stay synonym matches (typesense#3195; v31 scored them as the query's own).
    fn drop_tokens(&mut self, query_tokens: &[QToken], is_synonym_query: bool) {
        let o = self.opts;
        let orig_size = query_tokens.len().min(20);
        let mut curr = o.drop_tokens_mode.mode;
        let mut drop_both_sides = false;
        if o.drop_tokens_mode.mode == DropTokensMode::BothSides {
            if orig_size <= o.drop_tokens_mode.token_limit {
                drop_both_sides = true;
            } else {
                curr = DropTokensMode::RightToLeft;
            }
        }
        let mut num_dropped = 0usize;
        let mut dirs_done = 0usize;
        while o.exhaustive_search || (self.results.ids.len() as usize) < o.drop_tokens_threshold || drop_both_sides {
            if num_dropped >= orig_size.saturating_sub(1) {
                curr = if curr == DropTokensMode::RightToLeft {
                    DropTokensMode::LeftToRight
                } else {
                    DropTokensMode::RightToLeft
                };
                num_dropped = 0;
                dirs_done += 1;
            }
            if !(orig_size > 1 && dirs_done < 2) {
                break;
            }
            let (truncated, dropped): (Vec<QToken>, Vec<QToken>) = if curr == DropTokensMode::RightToLeft {
                let keep = orig_size - num_dropped - 1;
                (query_tokens[..keep].to_vec(), query_tokens[keep..orig_size].to_vec())
            } else {
                let start = num_dropped + 1;
                (query_tokens[start..orig_size].to_vec(), query_tokens[..start].to_vec())
            };
            num_dropped += 1;
            let ctx = SynCtx {
                orig_num_tokens: truncated.len(),
                is_synonym_query,
                demote_synonym_match: self.demote_synonym_match,
                ..SynCtx::NONE
            };
            self.fuzzy_search_fields(&truncated, &dropped, ctx, o.typo_tokens_threshold);
        }
    }

    /// v31 `Index::resolve_space_as_typos` (index.cpp:8239) on `f`'s terms: all tokens joined into one, then two
    /// neighbours joined (from three tokens), then one token split in two whose parts follow each other in a
    /// document; the first form whose tokens occur together in a document. Only the first 5 tokens are tried.
    fn resolve_space_as_typos(&self, qtokens: &[String], f: &SearchField) -> Option<Vec<String>> {
        let tf = self.field_terms(f)?;
        // v31 `common_results_exist`: the lists intersect (with `phrase`, in consecutive positions).
        let common = |lists: &[Postings<'_>], phrase: bool| {
            if lists.is_empty() {
                return false;
            }
            ts_index::postings::any_common(lists, |offs| !phrase || crate::positions::phrase_match(offs))
        };
        let lists =
            |tokens: &[String]| -> Vec<Postings<'_>> { tokens.iter().map_while(|t| tf.get(t.as_str())).collect() };
        let n = qtokens.len();
        let size = n.min(5);
        if n > 1 {
            let all = qtokens.concat();
            if tf.contains_term(all.as_str()) {
                return Some(vec![all]);
            }
            for i in 0..size.saturating_sub(1) {
                if size <= 2 {
                    break;
                }
                let mut cand: Vec<String> = qtokens[..i].to_vec();
                cand.push(format!("{}{}", qtokens[i], qtokens[i + 1]));
                cand.extend_from_slice(&qtokens[i + 2..]);
                let l = lists(&cand);
                if l.len() == cand.len() && common(&l, false) {
                    return Some(cand);
                }
            }
        }
        for i in 0..size {
            let token = &qtokens[i];
            // A cut inside a character finds no term (terms are valid UTF-8), as in v31.
            let split = (1..token.len())
                .map(|ci| token.len() - ci)
                .filter(|cut| token.is_char_boundary(*cut))
                .find_map(|cut| {
                    let (first, second) = token.split_at(cut);
                    let (a, b) = (tf.get(first)?, tf.get(second)?);
                    common(&[a, b], true).then(|| (first.to_string(), second.to_string()))
                });
            let Some((first, second)) = split else { continue };
            let mut cand: Vec<String> = qtokens[..i].to_vec();
            cand.push(first);
            cand.push(second);
            cand.extend_from_slice(&qtokens[i + 1..]);
            // v31 intersects the tokens found up to the first missing one.
            if common(&lists(&cand), false) {
                return Some(cand);
            }
        }
        None
    }

    /// Only the typo loop of the query (v31 `Index::fuzzy_search_fields` called on its own, as the facet query
    /// search does, index.cpp:6723): no split/joined tokens, no dropped tokens.
    pub fn fuzzy_only(&mut self, query_tokens: &[QToken]) {
        if self.filter.is_some_and(RoaringBitmap::is_empty) {
            return;
        }
        let syn = SynCtx { syn_orig_num_tokens: 0, orig_num_tokens: query_tokens.len(), ..SynCtx::NONE };
        self.fuzzy_search_fields(query_tokens, &[], syn, self.opts.typo_tokens_threshold);
    }

    /// v31 `Index::fuzzy_search_fields`.
    fn fuzzy_search_fields(
        &mut self,
        query_tokens: &[QToken],
        dropped: &[QToken],
        syn: SynCtx,
        typo_tokens_threshold: usize,
    ) {
        let o = self.opts;
        let mut token_cost_cache: HashMap<String, Vec<String>> = HashMap::new();
        let mut token_to_costs: Vec<Vec<u32>> =
            query_tokens.iter().map(|t| (0..=bounded_typo_cost(2, &t.value, o) as u32).collect()).collect();
        let num_search_fields = self.fields.len().min(100);
        let product = |v: &Vec<Vec<u32>>| v.iter().fold(1i64, |a, c| a.saturating_mul(c.len() as i64));
        let mut big_n: i64 = if token_to_costs.len() > 30 { 1 } else { product(&token_to_costs) };
        let combination_limit = if o.exhaustive_search { COMBINATION_MAX_LIMIT } else { COMBINATION_MIN_LIMIT };
        let mut n: i64 = 0;
        while n < big_n && n < combination_limit {
            let mut costs = vec![0u32; token_to_costs.len()];
            let mut quot = n;
            for i in (0..token_to_costs.len()).rev() {
                let len = token_to_costs[i].len() as i64;
                let rem = quot % len;
                quot /= len;
                costs[i] = token_to_costs[i][rem as usize];
            }
            let mut unique_tokens: HashSet<String> = HashSet::new();
            let mut cands: Vec<TokCandidates> = Vec::new();
            let mut restart = false;
            let mut token_index = 0usize;
            while token_index < query_tokens.len() {
                let qt = &query_tokens[token_index];
                let token = qt.value.as_str();
                let cache_key = format!("{token}{}", costs[token_index]);
                let mut leaf_tokens: Vec<String> = Vec::new();
                if let Some(c) = token_cost_cache.get(&cache_key) {
                    leaf_tokens.clone_from(c);
                } else {
                    let last_token =
                        query_tokens.len() > 1 && dropped.is_empty() && token_index == query_tokens.len() - 1;
                    let all_fields: Vec<usize> = (0..num_search_fields).collect();
                    let prev_token: Option<String> =
                        if last_token { cands.last().map(|c| c.candidates[0].clone()) } else { None };
                    let field_ids: Vec<usize> = if last_token {
                        let popular =
                            self.popular_fields_of_token(prev_token.as_deref().unwrap_or(""), num_search_fields);
                        if popular.is_empty() {
                            break;
                        }
                        popular
                    } else {
                        all_fields.clone()
                    };
                    let mut done = false;
                    for &fid in &field_ids {
                        let f = &self.fields[fid];
                        let prefix_search = f.prefix && qt.is_prefix_searched;
                        let mut field_num_typos = f.num_typos;
                        if matches!(f.locale.as_str(), "zh" | "ko" | "ja") {
                            field_num_typos = 0;
                        }
                        if costs[token_index] > field_num_typos {
                            continue;
                        }
                        let Some(tf) = self.field_terms(f) else { continue };
                        let cq = CandidateQuery {
                            token,
                            cost: costs[token_index] as i32,
                            max_words: o.max_candidates,
                            order: o.token_order,
                            prefix: prefix_search,
                            prev_token: if last_token { prev_token.as_deref() } else { None },
                            filter: self.filter,
                            universe: self.universe,
                        };
                        let leaves = fuzzy_leaves(self.ix, tf, &cq, &mut unique_tokens, &mut self.walks);
                        if leaves.is_empty() {
                            continue;
                        }
                        leaf_tokens.extend(leaves);
                        token_cost_cache.entry(cache_key.clone()).or_insert_with(|| leaf_tokens.clone());
                        if leaf_tokens.len() >= o.max_candidates {
                            done = true;
                            break;
                        }
                    }
                    if !done && last_token && num_search_fields > 1 && leaf_tokens.len() < o.max_candidates {
                        for &fid in &all_fields {
                            let f = &self.fields[fid];
                            let prefix_search = f.prefix && qt.is_prefix_searched;
                            let mut field_num_typos = f.num_typos;
                            if !f.locale.is_empty()
                                && !matches!(f.locale.as_str(), "en" | "de_en" | "th")
                                && !ts_text::is_cyrillic(&f.locale)
                            {
                                field_num_typos = 0;
                            }
                            if costs[token_index] > field_num_typos {
                                continue;
                            }
                            let Some(tf) = self.ix.text.get(&f.str_name) else { continue };
                            let cq = CandidateQuery {
                                token,
                                cost: costs[token_index] as i32,
                                max_words: o.max_candidates,
                                order: o.token_order,
                                prefix: prefix_search,
                                prev_token: None,
                                filter: self.filter,
                                universe: self.universe,
                            };
                            let leaves = fuzzy_leaves(self.ix, tf, &cq, &mut unique_tokens, &mut self.walks);
                            if leaves.is_empty() {
                                continue;
                            }
                            leaf_tokens.extend(leaves);
                            token_cost_cache.entry(cache_key.clone()).or_insert_with(|| leaf_tokens.clone());
                            if leaf_tokens.len() >= o.max_candidates {
                                break;
                            }
                        }
                    }
                }
                if !leaf_tokens.is_empty() {
                    cands.push(TokCandidates {
                        token: qt.clone(),
                        cost: costs[token_index],
                        prefix_search: qt.is_prefix_searched,
                        candidates: leaf_tokens,
                    });
                } else {
                    let costs_of = &mut token_to_costs[token_index];
                    if let Some(pos) = costs_of.iter().position(|c| *c == costs[token_index]) {
                        costs_of.remove(pos);
                        if costs_of.is_empty() {
                            return;
                        }
                    }
                    n = -1;
                    big_n = product(&token_to_costs);
                    restart = true;
                    break;
                }
                token_index += 1;
            }
            if !restart && cands.len() == query_tokens.len() {
                self.search_all_candidates(&cands, dropped, syn);
            }
            let results_count = match self.group {
                Some(spec) => crate::group::count_groups(self.ix, spec, self.results.ids.iter()),
                None => self.results.ids.len() as usize,
            };
            // With curated hits overlapping every match the results stay empty: v31 counts the keyword matches
            // so it does not go looking for typos then (index.cpp:5255).
            if !o.exhaustive_search
                && (results_count >= typo_tokens_threshold
                    || (self.has_curated && self.num_keyword_matches >= typo_tokens_threshold))
            {
                return;
            }
            n += 1;
        }
    }

    /// v31 `Index::popular_fields_of_token`: fields holding `prev`, most documents first. A field is looked up in
    /// the index it is searched in (a `case_sensitive` field's as-written words), where `prev` was found.
    fn popular_fields_of_token(&self, prev: &str, num_search_fields: usize) -> Vec<usize> {
        let mut counts: Vec<(usize, usize)> = Vec::new();
        for i in 0..num_search_fields {
            if let Some(postings) = self.field_terms(&self.fields[i]).and_then(|tf| tf.get(prev)) {
                counts.push((i, postings.len()));
            }
        }
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        counts.into_iter().map(|c| c.0).collect()
    }

    /// v31 `Index::search_all_candidates` + `next_suggestion2`.
    fn search_all_candidates(&mut self, cands: &[TokCandidates], dropped: &[QToken], syn: SynCtx) {
        let o = self.opts;
        let big_n: i64 = cands.iter().fold(1i64, |a, c| a.saturating_mul(c.candidates.len() as i64));
        let num_search_fields = self.fields.len().min(100);
        let first_prefix = self.fields.first().is_some_and(|f| f.prefix);
        let combination_limit: i64 = if num_search_fields == 1 && first_prefix {
            o.max_candidates as i64
        } else {
            COMBINATION_MIN_LIMIT.max(o.max_candidates as i64)
        };
        let mut n = 0i64;
        while n < big_n && n < combination_limit {
            if self.budget.is_some_and(crate::budget::Budget::expired) {
                break;
            }
            let mut quot = n;
            let mut total_cost = 0u32;
            let mut suggestion: Vec<QToken> = Vec::with_capacity(cands.len());
            for (i, tc) in cands.iter().enumerate() {
                let len = tc.candidates.len() as i64;
                let rem = (quot % len) as usize;
                quot /= len;
                let candidate = &tc.candidates[rem];
                let token_size = tc.token.value.len();
                let mut typo_cost = tc.cost;
                if candidate.len() > 1
                    && let Some(ch) = candidate.chars().next()
                    && !ch.is_ascii()
                    && (0x600..=0x6ff).contains(&(ch as u32))
                    && typo_cost == 1
                {
                    typo_cost = 2;
                }
                let is_prefix_searched = tc.prefix_search && candidate.len() > token_size + typo_cost as usize;
                total_cost += 2 * typo_cost + u32::from(is_prefix_searched);
                suggestion.push(QToken {
                    position: i,
                    value: candidate.clone(),
                    is_prefix_searched,
                    root_len: token_size,
                    num_typos: typo_cost,
                });
            }
            let key: Vec<String> = suggestion.iter().map(|t| t.value.clone()).collect();
            if !self.query_hashes.contains(&key) {
                self.search_across_fields(&suggestion, dropped, total_cost, syn);
                self.query_hashes.insert(key);
            }
            n += 1;
        }
    }

    /// v31 `Index::search_across_fields` (no grouping here: groups are formed from the results).
    fn search_across_fields(&mut self, query_tokens: &[QToken], dropped: &[QToken], total_cost: u32, syn: SynCtx) {
        let ix = self.ix;
        let fields = self.fields;
        let num_search_fields = fields.len().min(100);
        // get_field_token_its: per token, the postings in each field that may hold it.
        if self.lookups.len() < fields.len() {
            self.lookups.resize_with(fields.len(), HashMap::new);
        }
        let mut lookup = |i: usize, term: &str| -> Option<Postings<'a>> {
            let m = &mut self.lookups[i];
            if let Some(p) = m.get(term) {
                return p.clone();
            }
            let p = ix.text.get(&fields[i].str_name).and_then(|tf| tf.get(term));
            m.insert(term.to_string(), p.clone());
            p
        };
        let mut token_its: Vec<Vec<(usize, Postings<'a>)>> = Vec::new();
        for qt in query_tokens {
            let mut its = Vec::new();
            for (i, f) in fields.iter().enumerate().take(num_search_fields) {
                if qt.num_typos > f.num_typos || (qt.is_prefix_searched && !f.prefix) {
                    continue;
                }
                if let Some(p) = lookup(i, qt.value.as_str()) {
                    its.push((i, p));
                }
            }
            if !its.is_empty() {
                token_its.push(its);
            }
        }
        let mut dropped_its: Vec<Vec<(usize, Postings<'a>)>> = Vec::new();
        for dt in dropped {
            let mut its = Vec::new();
            for i in 0..fields.len() {
                if let Some(p) = lookup(i, dt.value.as_str()) {
                    its.push((i, p));
                }
            }
            dropped_its.push(its);
        }
        if token_its.is_empty() {
            return;
        }
        // or_iterator_t::intersect: documents holding every token (in any field), filtered.
        let (ids, matched) = intersect_tokens_counted(&token_its, self.filter, self.excluded, self.has_curated);
        self.num_keyword_matches = matched;
        if ids.is_empty() {
            return;
        }
        if self.searched_only {
            self.record_query(query_tokens, ids);
            return;
        }
        if self.lazy_top.is_some() && self.text_score_needed {
            self.lazy.push(LazyQuery {
                tokens: query_tokens.to_vec(),
                dropped: dropped.to_vec(),
                total_cost,
                syn,
                ids: ids.clone(),
                index: self.results.searched_query_tokens.len() as u32,
            });
            self.record_query(query_tokens, ids);
            return;
        }
        let o = self.opts;
        let cursors = |its: &[Vec<(usize, Postings<'a>)>]| -> Vec<Vec<(usize, Cursor<'a>)>> {
            its.iter().map(|v| v.iter().map(|(i, p)| (*i, p.cursor())).collect()).collect()
        };
        let (mut token_cursors, mut dropped_cursors) = (cursors(&token_its), cursors(&dropped_its));
        let mut scratch = ScoreScratch::default();
        if self.top_only.is_none() {
            self.results.reserve(ids.len() as usize);
        }
        for seq_id in &ids {
            // v31's posting list loop checks the clock every 65536 documents (posting_list.h:253).
            if self.budget.is_some_and(|b| b.tick(65_536)) {
                break;
            }
            let aggregated = if self.text_score_needed {
                compute_aggregated_score(
                    &mut token_cursors,
                    &mut dropped_cursors,
                    fields,
                    num_search_fields,
                    query_tokens.len(),
                    total_cost,
                    seq_id,
                    o,
                    &syn,
                    &mut scratch,
                )
            } else {
                0
            };
            let kv = (self.scorer)(seq_id, aggregated);
            match self.top_only {
                Some(k) => {
                    self.pending.push(kv);
                    if self.pending.len() >= 4 * k.max(256) {
                        keep_best(&mut self.pending, k);
                    }
                }
                None => {
                    let q = self.results.searched_query_tokens.len() as u32;
                    self.offer(seq_id, kv, q);
                }
            }
        }
        if let Some(k) = self.top_only {
            keep_best(&mut self.pending, k);
            let q = self.results.searched_query_tokens.len() as u32;
            for kv in std::mem::take(&mut self.pending) {
                self.offer(kv.seq_id, kv, q);
            }
        }
        self.record_query(query_tokens, ids);
    }

    /// A document's score from query `query`: kept when better than the one it has (the first of equal ones stays),
    /// within `top_only` documents when set.
    fn offer(&mut self, seq_id: u32, kv: Scored, query: u32) {
        let r = &mut self.results;
        if r.best.get(&seq_id).is_some_and(|e| kv <= *e) {
            return;
        }
        let Some(k) = self.top_only else {
            r.best.insert(seq_id, kv);
            r.query_index.insert(seq_id, query);
            return;
        };
        r.top_only = true;
        if !r.best.contains_key(&seq_id) && r.best.len() >= k {
            // The lowest kept score (entries of improved or evicted documents dropped on the way).
            while let Some(std::cmp::Reverse(low)) = self.top_heap.peek() {
                if r.best.get(&low.seq_id) == Some(low) {
                    break;
                }
                self.top_heap.pop();
            }
            match self.top_heap.peek() {
                Some(std::cmp::Reverse(low)) if kv > *low => {
                    let out = low.seq_id;
                    self.top_heap.pop();
                    r.best.remove(&out);
                    r.query_index.remove(&out);
                }
                _ => return,
            }
        }
        r.best.insert(seq_id, kv);
        r.query_index.insert(seq_id, query);
        self.top_heap.push(std::cmp::Reverse(kv));
    }

    /// The end of `search_across_fields`: its matches and query kept.
    fn record_query(&mut self, query_tokens: &[QToken], ids: RoaringBitmap) {
        self.results.ids |= &ids;
        self.results.searched_query_tokens.push(query_tokens.iter().map(|t| t.value.clone()).collect());
        for qt in query_tokens {
            self.results.qtoken_set.entry(qt.value.clone()).or_insert(QTokenLeaf {
                root_len: qt.root_len,
                num_typos: qt.num_typos,
                is_prefix_searched: qt.is_prefix_searched,
            });
        }
    }

    /// `lazy_top`'s end: the documents whose first sort value is at least the `lazy_top`-th highest (ties included)
    /// scored as `search_across_fields` scores them, query by query in the order they ran, so each gets the best score
    /// and query it would have got; a document below can only rank below every one of those, whatever its text match.
    fn finish_lazy(&mut self) {
        let Some(top) = self.lazy_top else { return };
        let queries = std::mem::take(&mut self.lazy);
        if queries.is_empty() {
            return;
        }
        let mut matched = RoaringBitmap::new();
        for q in &queries {
            matched |= &q.ids;
        }
        let candidates: RoaringBitmap = if matched.len() as usize <= top {
            matched
        } else {
            let mut firsts: Vec<i64> = matched.iter().map(|id| (self.scorer)(id, 0).scores[0]).collect();
            let at = firsts.len() - top;
            let (_, threshold, _) = firsts.select_nth_unstable(at);
            let threshold = *threshold;
            matched.iter().filter(|&id| (self.scorer)(id, 0).scores[0] >= threshold).collect()
        };
        let (ix, fields, o) = (self.ix, self.fields, self.opts);
        let num_search_fields = fields.len().min(100);
        let mut scratch = ScoreScratch::default();
        for q in &queries {
            let its = |tokens: &[QToken], any_field: bool| -> Vec<Vec<(usize, Cursor<'a>)>> {
                tokens
                    .iter()
                    .map(|qt| {
                        fields
                            .iter()
                            .enumerate()
                            .take(if any_field { fields.len() } else { num_search_fields })
                            .filter(|(_, f)| {
                                any_field || !(qt.num_typos > f.num_typos || (qt.is_prefix_searched && !f.prefix))
                            })
                            .filter_map(|(i, f)| {
                                ix.text
                                    .get(&f.str_name)
                                    .and_then(|tf| tf.get(qt.value.as_str()))
                                    .map(|p| (i, p.cursor()))
                            })
                            .collect::<Vec<_>>()
                    })
                    .filter(|v| any_field || !v.is_empty())
                    .collect()
            };
            let (mut token_cursors, mut dropped_cursors) = (its(&q.tokens, false), its(&q.dropped, true));
            for seq_id in &(&q.ids & &candidates) {
                if self.budget.is_some_and(|b| b.tick(65_536)) {
                    break;
                }
                let aggregated = compute_aggregated_score(
                    &mut token_cursors,
                    &mut dropped_cursors,
                    fields,
                    num_search_fields,
                    q.tokens.len(),
                    q.total_cost,
                    seq_id,
                    o,
                    &q.syn,
                    &mut scratch,
                );
                let kv = (self.scorer)(seq_id, aggregated);
                self.offer(seq_id, kv, q.index);
            }
        }
    }
}

/// Cuts `v` to its `k` best (in no order).
fn keep_best(v: &mut Vec<Scored>, k: usize) {
    if v.len() > k {
        if k == 0 {
            v.clear();
            return;
        }
        v.select_nth_unstable_by(k - 1, |a, b| b.cmp(a));
        v.truncate(k);
    }
}

/// A query of `search_across_fields` recorded for `TextSearch::finish_lazy`.
struct LazyQuery {
    tokens: Vec<QToken>,
    dropped: Vec<QToken>,
    total_cost: u32,
    syn: SynCtx,
    ids: RoaringBitmap,
    /// Its index in `searched_query_tokens`.
    index: u32,
}

/// `compute_aggregated_score`'s buffers, kept across the documents of a search.
#[derive(Default)]
pub struct ScoreScratch {
    flat: Vec<u32>,
    spans: Vec<Vec<(usize, usize)>>,
}

/// v31 `Index::compute_aggregated_score` (index.cpp:5302).
#[allow(clippy::too_many_arguments)]
fn compute_aggregated_score<'c>(
    token_its: &mut [Vec<(usize, Cursor<'c>)>],
    dropped_its: &mut [Vec<(usize, Cursor<'c>)>],
    fields: &[SearchField],
    num_search_fields: usize,
    num_query_tokens: usize,
    total_cost: u32,
    seq_id: u32,
    o: &TextOptions,
    syn: &SynCtx,
    scratch: &mut ScoreScratch,
) -> i64 {
    // Each field's offsets of each token held by the document, in token order (buffers kept from document to
    // document: this runs once per candidate).
    let ScoreScratch { flat, spans } = scratch;
    flat.clear();
    spans.resize_with(spans.len().max(num_search_fields), Vec::new);
    for v in spans.iter_mut() {
        v.clear();
    }
    let mut query_len = 0usize;
    for its in token_its.iter_mut().chain(dropped_its.iter_mut()) {
        let mut found = false;
        for (fid, cursor) in its.iter_mut() {
            if *fid < num_search_fields && cursor.seek(seq_id) {
                let start = flat.len();
                cursor.append_offsets(flat);
                spans[*fid].push((start, flat.len()));
                found = true;
            }
        }
        if found {
            query_len += 1;
        }
    }
    score_gathered(scratch, query_len, fields, num_search_fields, num_query_tokens, total_cost, o, syn)
}

/// The second half of `compute_aggregated_score`: the score of the offsets gathered in `scratch` (`query_len`
/// tokens found).
#[allow(clippy::too_many_arguments)]
fn score_gathered(
    scratch: &mut ScoreScratch,
    mut query_len: usize,
    fields: &[SearchField],
    num_search_fields: usize,
    num_query_tokens: usize,
    total_cost: u32,
    o: &TextOptions,
    syn: &SynCtx,
) -> i64 {
    let ScoreScratch { flat, spans } = scratch;
    if syn.syn_orig_num_tokens != -1 {
        query_len = syn.syn_orig_num_tokens as usize;
    }
    let (mut best_field_match_score, mut best_field_weight) = (0i64, 0i64);
    let mut sum_field_weighted_score = 0i64;
    let mut num_matching_fields = 0u64;
    let single_exact_query_token = total_cost == 0 && num_query_tokens == 1;
    let mut on_stack: [&[u32]; 32] = [&[]; 32];
    let mut on_heap: Vec<&[u32]> = Vec::new();
    for (fi, field_spans) in spans.iter().enumerate().take(num_search_fields) {
        if field_spans.is_empty() {
            continue;
        }
        let postings: &[&[u32]] = if field_spans.len() <= on_stack.len() {
            for (slot, &(a, b)) in on_stack.iter_mut().zip(field_spans) {
                *slot = &flat[a..b];
            }
            &on_stack[..field_spans.len()]
        } else {
            on_heap.clear();
            on_heap.extend(field_spans.iter().map(|&(a, b)| &flat[a..b]));
            &on_heap
        };
        let f = &fields[fi];
        let field_match_score =
            score_field(postings, f.is_array, total_cost, single_exact_query_token, num_query_tokens, o, syn);
        match o.match_type {
            TextMatchType::MaxScore if field_match_score > best_field_match_score => {
                best_field_match_score = field_match_score;
                best_field_weight = f.weight;
            }
            TextMatchType::MaxWeight if f.weight > best_field_weight => {
                best_field_weight = f.weight;
                best_field_match_score = field_match_score;
            }
            TextMatchType::SumScore => sum_field_weighted_score += f.weight * field_match_score,
            _ => {}
        }
        num_matching_fields += 1;
    }
    let query_len = if best_field_match_score == 0 { 0 } else { query_len.min(15) as u64 };
    let max_field_weight = best_field_weight.min(FIELD_MAX_WEIGHT) as u64;
    let mut num_matching_fields = num_matching_fields.min(7);
    if !o.prioritize_num_matching_fields {
        num_matching_fields = 0;
    }
    let s = match o.match_type {
        TextMatchType::MaxScore => {
            (query_len << 59) | ((best_field_match_score as u64) << 11) | (max_field_weight << 3) | num_matching_fields
        }
        TextMatchType::MaxWeight => {
            (query_len << 59) | (max_field_weight << 51) | ((best_field_match_score as u64) << 3) | num_matching_fields
        }
        TextMatchType::SumScore => (query_len << 59) | ((sum_field_weighted_score as u64) << 3) | num_matching_fields,
    };
    s as i64
}

/// v31 `compute_aux_scores`' `compute_text_match_aux_score` (index.cpp:9081): the text-match scores of
/// documents found only by the vector search, from the query's own tokens (no typos, cost 0). `seq_ids`
/// ascending: as there, each token's cursors are made once and move forward from document to document.
pub fn aux_text_match_scores(
    ix: &Index,
    fields: &[SearchField],
    query_tokens: &[QToken],
    seq_ids: &[u32],
    o: &TextOptions,
) -> Vec<i64> {
    debug_assert!(seq_ids.is_sorted(), "the cursors only move forward");
    let num_search_fields = fields.len().min(100);
    // One cursor per field and term: a long query repeats its words ("the", names), and each document seeked every
    // repetition's cursor (a 620-token text against its vector matches spent a third of its time there). Each token
    // still contributes its offsets in the same order, so the scores are those of a cursor per token.
    let mut uniq: Vec<Cursor<'_>> = Vec::new();
    let mut uniq_of: HashMap<(usize, &str), usize> = HashMap::new();
    let mut slots: Vec<Vec<(usize, usize)>> = Vec::new();
    for qt in query_tokens {
        let mut its = Vec::new();
        for (i, f) in fields.iter().enumerate().take(num_search_fields) {
            if qt.num_typos > f.num_typos || (qt.is_prefix_searched && !f.prefix) {
                continue;
            }
            // Looked up once per field and term (a term absent from the field is remembered as such).
            let u = *uniq_of.entry((i, qt.value.as_str())).or_insert_with(|| {
                match ix.text.get(&f.str_name).and_then(|tf| tf.get(qt.value.as_str())) {
                    Some(p) => {
                        uniq.push(p.cursor());
                        uniq.len() - 1
                    }
                    None => usize::MAX,
                }
            });
            if u != usize::MAX {
                its.push((i, u));
            }
        }
        if !its.is_empty() {
            slots.push(its);
        }
    }
    let mut scratch = ScoreScratch::default();
    let mut uflat: Vec<u32> = Vec::new();
    // Per unique cursor, for the document it last looked at: its offsets in `uflat`, or `ABSENT`.
    const ABSENT: usize = usize::MAX;
    let mut state: Vec<(u32, usize, usize)> = vec![(u32::MAX, ABSENT, 0); uniq.len()];
    seq_ids
        .iter()
        .map(|&seq_id| {
            uflat.clear();
            let ScoreScratch { flat, spans } = &mut scratch;
            flat.clear();
            spans.resize_with(spans.len().max(num_search_fields), Vec::new);
            for v in spans.iter_mut() {
                v.clear();
            }
            let mut query_len = 0usize;
            for token in &slots {
                let mut found = false;
                for &(fid, u) in token {
                    if state[u].0 != seq_id {
                        state[u] = if uniq[u].seek(seq_id) {
                            let a = uflat.len();
                            uniq[u].append_offsets(&mut uflat);
                            (seq_id, a, uflat.len())
                        } else {
                            (seq_id, ABSENT, 0)
                        };
                    }
                    let (_, a, b) = state[u];
                    if a != ABSENT {
                        let start = flat.len();
                        flat.extend_from_slice(&uflat[a..b]);
                        spans[fid].push((start, flat.len()));
                        found = true;
                    }
                }
                if found {
                    query_len += 1;
                }
            }
            score_gathered(&mut scratch, query_len, fields, num_search_fields, query_tokens.len(), 0, o, &SynCtx::NONE)
        })
        .collect()
}

/// `aux_text_match_scores` for a boolean query's words (`boolean::RankWord`; not in v31): the same score as `q`'s, each
/// word a query token with no typos (cost 0). A word's lists in a field are one token there: of a pattern's matches,
/// the one the document holds most often; an `ingress:` word's positions are those of the first paragraph (a string
/// field's; an array's are all its own). `seq_ids` ascending. Stops when `budget` is spent (v31 `search_cutoff_ms`):
/// the scores cover the documents before that point.
pub fn word_text_match_scores(
    fields: &[SearchField],
    words: &[crate::boolean::RankWord<'_>],
    seq_ids: &[u32],
    o: &TextOptions,
    budget: Option<&crate::budget::Budget>,
) -> Vec<i64> {
    debug_assert!(seq_ids.is_sorted(), "the cursors only move forward");
    let num_search_fields = fields.len().min(100);
    type Slot<'c> = (usize, Vec<Cursor<'c>>, Option<&'c ts_index::columns::SortColumn>);
    let mut slots: Vec<Vec<Slot<'_>>> = words
        .iter()
        .map(|w| {
            w.per_field
                .iter()
                .filter_map(|t| {
                    let fid = fields.iter().position(|f| f.name == t.field).filter(|i| *i < num_search_fields)?;
                    Some((fid, t.lists.iter().map(Postings::cursor).collect(), t.lead))
                })
                .collect()
        })
        .collect();
    let mut scratch = ScoreScratch::default();
    let (mut buf, mut best): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
    seq_ids
        .iter()
        .take_while(|_| !budget.is_some_and(|b| b.tick(1024)))
        .map(|&seq_id| {
            let ScoreScratch { flat, spans } = &mut scratch;
            flat.clear();
            spans.resize_with(spans.len().max(num_search_fields), Vec::new);
            for v in spans.iter_mut() {
                v.clear();
            }
            let mut query_len = 0usize;
            for word in &mut slots {
                let mut found = false;
                for (fid, cursors, lead) in word.iter_mut() {
                    best.clear();
                    let end = lead.and_then(|col| col.get(seq_id)).filter(|_| !fields[*fid].is_array);
                    for c in cursors.iter_mut() {
                        if !c.seek(seq_id) {
                            continue;
                        }
                        buf.clear();
                        c.append_offsets(&mut buf);
                        if let Some(end) = end {
                            buf.retain(|p| *p != 0 && i64::from(*p - 1) < end);
                        }
                        if buf.len() > best.len() {
                            std::mem::swap(&mut best, &mut buf);
                        }
                    }
                    if !best.is_empty() {
                        let start = flat.len();
                        flat.extend_from_slice(&best);
                        spans[*fid].push((start, flat.len()));
                        found = true;
                    }
                }
                if found {
                    query_len += 1;
                }
            }
            score_gathered(&mut scratch, query_len, fields, num_search_fields, words.len(), 0, o, &SynCtx::NONE)
        })
        .collect()
}

/// The query's include tokens as v31 `field_query_tokens[0].q_include_tokens`: the last one prefix-searched.
pub fn query_tokens(include: &[String]) -> Vec<QToken> {
    let n = include.len();
    include
        .iter()
        .enumerate()
        .map(|(i, v)| QToken {
            position: i,
            value: v.clone(),
            is_prefix_searched: i + 1 == n,
            root_len: v.len(),
            num_typos: 0,
        })
        .collect()
}

/// v31 `Index::check_for_curations` match of one window of query tokens (index.cpp:3172): some document whose
/// `field` is exactly `tokens` (no typos, no prefix; for an array field, one of its values).
pub fn any_exact_match(ix: &ts_index::Index, field: &str, is_array: bool, tokens: &[String]) -> bool {
    let Some(tf) = ix.text.get(field) else { return false };
    let lists: Option<Vec<Postings<'_>>> = tokens.iter().map(|t| tf.get(t.as_str())).collect();
    let Some(lists) = lists else { return false };
    ts_index::postings::any_common(&lists, |offsets| crate::positions::exact_match(offsets, is_array))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `title` (weight 15) and `text` (14): two typos, prefixes.
    fn title_text_fields() -> Vec<SearchField> {
        ["title", "text"]
            .iter()
            .enumerate()
            .map(|(i, n)| SearchField {
                name: (*n).into(),
                str_name: (*n).into(),
                weight: 15 - i as i64,
                num_typos: 2,
                prefix: true,
                is_array: false,
                locale: String::new(),
                infix: ts_query::params::Enable::Off,
                infix_index: false,
            })
            .collect()
    }

    /// `typo_matches` of each of `tokens` (with and without prefix, 1 and 2 typos) gives the terms of `tf` a linear
    /// scan with the matcher accepts.
    fn assert_walks_like_a_linear_scan(tf: &TextField, tokens: &[&str]) {
        for &token in tokens {
            for prefix in [false, true] {
                for cost in 1..=2 {
                    let mut m = FuzzyMatcher::new(token, prefix, cost);
                    let linear: Vec<&str> = tf.iter().map(|(t, _)| t).filter(|t| m.accepts(t.as_bytes())).collect();
                    let walked: Vec<&str> =
                        typo_matches(tf, token, prefix, cost, None).into_iter().map(|(t, _)| t).collect();
                    assert_eq!(walked, linear, "{token} prefix={prefix} cost={cost}");
                }
            }
        }
    }

    /// v31's default search options, but for `match_type` and `prioritize_token_position`.
    fn test_options(match_type: TextMatchType, prioritize_token_position: bool) -> TextOptions {
        TextOptions {
            match_type,
            prioritize_exact_match: true,
            prioritize_token_position,
            prioritize_num_matching_fields: true,
            token_order: TokenOrder::Frequency,
            typo_tokens_threshold: 1,
            drop_tokens_threshold: 1,
            drop_tokens_mode: DropTokensParam { mode: DropTokensMode::RightToLeft, token_limit: 1000 },
            max_candidates: 4,
            min_len_1typo: 4,
            min_len_2typo: 7,
            exhaustive_search: false,
            enable_typos_for_numerical_tokens: true,
            enable_typos_for_alpha_numerical_tokens: false,
            split_join_tokens: Enable::Off,
            max_extra_prefix: i16::MAX as usize,
            max_extra_suffix: i16::MAX as usize,
            stopwords: None,
        }
    }

    #[test]
    fn token_intersection_from_any_side() {
        let list = |ids: &[u32]| {
            let mut p = PostingList::default();
            for &id in ids {
                p.upsert(id, &[1]);
            }
            p
        };
        let (a1, a2) = (list(&(0..1000).collect::<Vec<_>>()), list(&[5, 7, 2000]));
        let (b1, b2) = (list(&(0..3000).step_by(2).collect::<Vec<_>>()), list(&[7, 999]));
        let one = Postings::single;
        let its: Vec<Vec<(usize, Postings<'_>)>> =
            vec![vec![(0, one(&a1)), (1, one(&a2))], vec![(0, one(&b1)), (1, one(&b2))]];
        let none = RoaringBitmap::new();
        // Holding token a (0..1000 or 5, 7, 2000) and token b (even or 7, 999).
        let want: RoaringBitmap = (0..1000).filter(|x| x % 2 == 0 || *x == 7 || *x == 999).chain([2000]).collect();
        assert_eq!(intersect_tokens(&its, None, &none), want);
        let small: RoaringBitmap = [3, 7, 8, 999, 2000, 2001].into_iter().collect();
        assert_eq!(intersect_tokens(&its, Some(&small), &none), &want & &small);
        let excluded: RoaringBitmap = std::iter::once(8).collect();
        assert_eq!(intersect_tokens(&its, Some(&small), &excluded), &(&want & &small) - &excluded);
        let big: RoaringBitmap = (0..5000).collect();
        assert_eq!(intersect_tokens(&its, Some(&big), &none), want);
        assert!(has_doc_in(&one(&a2), Some(&small)) && !has_doc_in(&one(&a2), Some(&excluded)));
        assert!(
            has_common_doc(&one(&a1), &one(&b2), Some(&small)) && has_common_doc(&one(&a2), &one(&b1), Some(&small))
        );
        assert!(!has_common_doc(&one(&a2), &one(&b1), Some(&excluded)));
    }

    /// With a sort value first and the text match breaking ties, the lazy search (`lazy_top`) ranks the same top as
    /// scoring every match: the same documents, scores and queries, for a prefix, typos, a dropped token, and dates
    /// that tie a lot or not, at several topster sizes.
    #[test]
    fn lazy_text_scores_rank_the_same_top() {
        use crate::rank::{SortKind, SortSpec, Sorter, top_k};
        use ts_schema::{Field, types};
        let mut title = Field::new("title", types::STRING, false);
        title.index = true;
        let mut text = Field::new("text", types::STRING, false);
        text.index = true;
        let mut date = Field::new("date", types::INT64, false);
        date.sort = true;
        let schema = vec![title, text, date];
        let s = ts_index::IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let words = [
            "rates",
            "rate",
            "rated",
            "bank",
            "banks",
            "court",
            "courts",
            "budget",
            "budgets",
            "election",
            "elections",
            "the",
            "us",
            "use",
            "used",
        ];
        let mut rnd = crate::xorshift(0x1A2Bu64);
        for date_values in [7u64, 100_000] {
            let mut ix = Index::new();
            for id in 0..2500u32 {
                let (nt, nx) = (1 + rnd(4), rnd(12));
                let t = (0..nt).map(|_| words[rnd(words.len() as u64) as usize]).collect::<Vec<_>>().join(" ");
                let x = (0..nx).map(|_| words[rnd(words.len() as u64) as usize]).collect::<Vec<_>>().join(" ");
                let d = rnd(date_values) as i64;
                let doc = serde_json::json!({"title": t, "text": x, "date": d});
                ix.insert(id, doc.as_object().expect("object"), &schema, 0, false, &s);
            }
            let fields = title_text_fields();
            let opts = test_options(ts_query::params::TextMatchType::MaxScore, false);
            let sorts =
                vec![SortSpec::new(SortKind::Numeric("date".into()), false), SortSpec::new(SortKind::TextMatch, false)];
            let sorter = Sorter::new(&sorts, &ix);
            let excluded = RoaringBitmap::new();
            for q in [&["us"][..], &["rate"], &["bank", "court"], &["electoins"], &["budget", "zzz"]] {
                let tokens = query_tokens(&q.iter().map(|t| (*t).to_string()).collect::<Vec<_>>());
                for k in [1usize, 10, 250] {
                    let ranked = |lazy: Option<usize>| {
                        let mut ts = TextSearch::new(&ix, &fields, None, &excluded, &opts, |id, m| sorter.score(id, m));
                        ts.lazy_top = lazy;
                        ts.run(&tokens);
                        let r = ts.results;
                        let top = top_k(r.ids.iter(), k, |id| {
                            r.best.get(&id).copied().unwrap_or_else(|| sorter.score(id, 0))
                        });
                        let queries: Vec<Option<u32>> =
                            top.iter().map(|x| r.query_index.get(&x.seq_id).copied()).collect();
                        (top, queries, r.ids.len(), r.searched_query_tokens)
                    };
                    let (eager, lazy) = (ranked(None), ranked(Some(k)));
                    assert!(!eager.0.is_empty() || q == ["budget", "zzz"] || eager.2 == 0);
                    assert_eq!(eager, lazy, "query {q:?} k {k} dates {date_values}");
                }
            }
            // The text match first: the topster (`top_only`) ranks the same top as every match's best score.
            let sorts =
                vec![SortSpec::new(SortKind::TextMatch, false), SortSpec::new(SortKind::Numeric("date".into()), false)];
            let sorter = Sorter::new(&sorts, &ix);
            for q in [
                &["us"][..],
                &["rate"],
                &["bank", "court"],
                &["electoins"],
                &["budget", "zzz"],
                &["the", "rates", "banks"],
            ] {
                let tokens = query_tokens(&q.iter().map(|t| (*t).to_string()).collect::<Vec<_>>());
                for k in [1usize, 10, 250] {
                    let ranked = |top: Option<usize>| {
                        let mut ts = TextSearch::new(&ix, &fields, None, &excluded, &opts, |id, m| sorter.score(id, m));
                        ts.top_only = top;
                        ts.run(&tokens);
                        let r = ts.results;
                        let ids: Vec<u32> =
                            if r.top_only { r.best.keys().copied().collect() } else { r.ids.iter().collect() };
                        let top = top_k(ids, k, |id| r.best.get(&id).copied().unwrap_or_else(|| sorter.score(id, 0)));
                        let queries: Vec<Option<u32>> =
                            top.iter().map(|x| r.query_index.get(&x.seq_id).copied()).collect();
                        (top, queries, r.ids.len(), r.searched_query_tokens)
                    };
                    let (all, top) = (ranked(None), ranked(Some(k)));
                    assert_eq!(all, top, "text first: query {q:?} k {k} dates {date_values}");
                }
            }
        }
    }

    /// `aux_text_match_scores` with a cursor per field and term gives the scores of a cursor per query token (the
    /// way `compute_aggregated_score` reads them), for a query that repeats its words.
    #[test]
    fn shared_cursors_give_the_aux_scores_of_one_cursor_per_token() {
        use ts_schema::{Field, types};
        let mut title = Field::new("title", types::STRING, false);
        title.index = true;
        let mut text = Field::new("text", types::STRING, false);
        text.index = true;
        let schema = vec![title, text];
        let s = ts_index::IndexSettings { symbols_to_index: &[], token_separators: &[] };
        let words = ["the", "rates", "bank", "court", "budget", "of", "and", "niland", "saint", "peter"];
        let mut rnd = crate::xorshift(0x77AAu64);
        let mut ix = Index::new();
        for id in 0..800u32 {
            let (nt, nx) = (1 + rnd(5), rnd(30));
            let t = (0..nt).map(|_| words[rnd(words.len() as u64) as usize]).collect::<Vec<_>>().join(" ");
            let x = (0..nx).map(|_| words[rnd(words.len() as u64) as usize]).collect::<Vec<_>>().join(" ");
            let doc = serde_json::json!({"title": t, "text": x});
            ix.insert(id, doc.as_object().expect("object"), &schema, 0, false, &s);
        }
        let fields = title_text_fields();
        for match_type in [
            ts_query::params::TextMatchType::MaxScore,
            ts_query::params::TextMatchType::MaxWeight,
            ts_query::params::TextMatchType::SumScore,
        ] {
            let opts = test_options(match_type, true);
            let query: Vec<String> = "the saint peter and the bank of the court the niland and zzz the"
                .split(' ')
                .map(String::from)
                .collect();
            let tokens = query_tokens(&query);
            let seqs: Vec<u32> = (0..800).step_by(3).collect();
            // One cursor per token and field, as `compute_aggregated_score` reads them.
            let mut token_its: Vec<Vec<(usize, Cursor<'_>)>> = Vec::new();
            for qt in &tokens {
                let its: Vec<(usize, Cursor<'_>)> = fields
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| !(qt.num_typos > f.num_typos || (qt.is_prefix_searched && !f.prefix)))
                    .filter_map(|(i, f)| {
                        ix.text.get(&f.str_name).and_then(|tf| tf.get(qt.value.as_str())).map(|p| (i, p.cursor()))
                    })
                    .collect();
                if !its.is_empty() {
                    token_its.push(its);
                }
            }
            let mut scratch = ScoreScratch::default();
            let want: Vec<i64> = seqs
                .iter()
                .map(|&id| {
                    compute_aggregated_score(
                        &mut token_its,
                        &mut [],
                        &fields,
                        2,
                        tokens.len(),
                        0,
                        id,
                        &opts,
                        &SynCtx::NONE,
                        &mut scratch,
                    )
                })
                .collect();
            assert_eq!(aux_text_match_scores(&ix, &fields, &tokens, &seqs, &opts), want, "{match_type:?}");
            assert!(want.iter().any(|&w| w > 0));
        }
    }

    #[test]
    fn typo_walk_skips_without_changing_matches() {
        // Every term the linear walk accepts, and nothing else, for many tokens, costs and modes.
        let words = [
            "election",
            "elections",
            "elect",
            "electric",
            "elector",
            "selection",
            "erection",
            "detection",
            "lection",
            "elecion",
            "alection",
            "eleccion",
            "electiom",
            "rates",
            "rate",
            "rated",
            "crates",
            "grates",
            "ratess",
            "café",
            "cafes",
            "naïve",
            "zebra",
            "a",
            "ab",
            "abc",
            "abd",
            "b",
            "ba",
            "bb",
            "über",
            "ü",
            "élection",
            "strawberry",
            "strawberries",
            "straw",
            "budget",
            "budgets",
            "fudget",
            "budgie",
            "\u{ff}x",
        ];
        // In several segments and the open one, as writes leave them.
        let mut tf = TextField::default();
        for (i, w) in words.iter().enumerate() {
            tf.claim(i as u32);
            tf.upsert((*w).into(), i as u32, &[1]);
            if i % 7 == 6 && i < 35 {
                tf.seal();
            }
        }
        assert_walks_like_a_linear_scan(
            &tf,
            &[
                "election",
                "elect",
                "rates",
                "cafe",
                "budget",
                "ab",
                "strawberries",
                "uber",
                "a",
                "zz",
                "café",
                "über",
                "élection",
                "naïve",
                "ü",
                "zxqvw",
            ],
        );
    }

    /// Random words of a few letters, some of two bytes, and random tokens of them: a walk that jumps to the
    /// token's bytes after a rejected one (`FuzzyMatcher::skip`) gives the terms a linear walk gives.
    #[test]
    fn a_typo_walk_jumping_to_the_tokens_bytes_finds_what_a_linear_one_finds() {
        let letters = ["a", "b", "c", "e", "r", "s", "t", "z", "é", "ü", "ø", "\u{3b1}"];
        let mut next = crate::xorshift(0x7E57_5EED);
        let mut word =
            |max: u64| (0..1 + next(max)).map(|_| letters[next(letters.len() as u64) as usize]).collect::<String>();
        let mut tf = TextField::default();
        for id in 0..3000u32 {
            tf.claim(id);
            tf.upsert(word(7), id, &[1]);
            if id % 700 == 699 {
                tf.seal();
            }
        }
        let tokens: Vec<String> = (0..40).map(|_| word(6)).collect();
        assert_walks_like_a_linear_scan(&tf, &tokens.iter().map(String::as_str).collect::<Vec<_>>());
    }

    /// A dictionary big enough to be walked by ranges of first bytes in parallel gives the terms a linear walk gives.
    #[test]
    fn a_parallel_typo_walk_finds_what_a_linear_one_finds() {
        let bases =
            ["election", "rates", "café", "budget", "strawberry", "über", "zebra", "a", "9lives", "{x", "~y", "élan"];
        let mut tf = TextField::default();
        let mut id = 0u32;
        for i in 0..2400 {
            for b in bases {
                let w = format!("{b}{i}");
                let w = if i % 5 == 0 { format!("{w}x") } else { w };
                tf.claim(id);
                tf.upsert(w, id, &[1]);
                id += 1;
            }
            if i % 600 == 599 {
                tf.seal();
            }
        }
        assert!(tf.term_slots() >= 20_000, "{}", tf.term_slots());
        assert_walks_like_a_linear_scan(
            &tf,
            &["election5", "rates12", "cafe7", "budget", "strawbery", "uber3", "zz", "9live", "a1"],
        );
    }

    #[test]
    fn parse_like_v31() {
        let o = QueryOptions::default();
        let p = parse_search_query("\"budget\" -\"inflation\"", &o);
        assert_eq!(p.include, vec!["*"]);
        assert_eq!(p.phrases, vec![vec!["budget".to_string()]]);
        assert_eq!(p.exclude, vec![vec!["inflation".to_string()]]);
        let p = parse_search_query("Honeywell Forecasts Faster Fleet", &o);
        assert_eq!(p.include, vec!["honeywell", "forecasts", "faster", "fleet"]);
        let p = parse_search_query("S&P/TSX 60", &o);
        assert_eq!(p.include, vec!["sptsx", "60"]);
        // pre_segmented_query: cut at spaces only, the operators still apply.
        let seg = QueryOptions { already_segmented: true, ..o };
        let p = parse_search_query("New  York -Times \"a b\"", &seg);
        assert_eq!(p.include, vec!["New", "York"]);
        assert_eq!(p.exclude, vec![vec!["Times".to_string()]]);
        assert_eq!(p.phrases, vec![vec!["a".to_string(), "b".to_string()]]);
        // Ill-formed bytes of a read's `q` (U+FFFD here) are left out of the tokens, as v31 leaves the bytes out; a
        // query of only them is not the empty query (every document) but one with no token, as `!!` is.
        assert_eq!(parse_search_query("ab\u{FFFD}c caf\u{FFFD}", &o).include, vec!["abc", "caf"]);
        assert_eq!(parse_search_query("\u{FFFD}\u{FFFD}", &o).include, parse_search_query("!!", &o).include);
        assert_ne!(parse_search_query("\u{FFFD}", &o).include, parse_search_query("", &o).include);
    }

    #[test]
    fn four_consecutive_tokens_score_like_v31() {
        // v31 golden admin.support_search.title_words: best_field_score 4419510927361.
        let (a, b, c, d): (&[u32], &[u32], &[u32], &[u32]) = (&[1], &[2], &[3], &[4]);
        let o = TextOptions {
            enable_typos_for_alpha_numerical_tokens: true,
            split_join_tokens: Enable::Fallback,
            ..test_options(TextMatchType::MaxScore, false)
        };
        assert_eq!(score_field(&[a, b, c, d], false, 0, false, 4, &o, &SynCtx::NONE), 4419510927361);
    }

    /// Random bytes over a small alphabet (so matches and transpositions are frequent), seeded.
    fn random_bytes(rng: &mut u64, max_len: usize) -> Vec<u8> {
        let mut next = || {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            *rng
        };
        let len = 1 + (next() % max_len as u64) as usize;
        (0..len).map(|_| b"abcd"[(next() % 4) as usize]).collect()
    }

    /// Every cell of every bit row is the cell `levenshtein_row` computes, transpositions included.
    #[test]
    fn bit_rows_are_the_levenshtein_rows() {
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        for case in 0..20_000 {
            let mut term = random_bytes(&mut rng, 20);
            if case % 2 == 0 {
                term.push(0);
            }
            let key = random_bytes(&mut rng, 24);
            let mut peq = [0u64; 256];
            for (i, &b) in term.iter().enumerate() {
                peq[usize::from(b)] |= 1 << i;
            }
            let mask = (1u64 << term.len()) - 1;
            let mut rows: Vec<Vec<i32>> = vec![(0..=term.len() as i32).collect()];
            let mut bits = vec![BitRow { vp: mask, ..BitRow::default() }];
            for (d, &c) in key.iter().enumerate() {
                let p = if d == 0 { 0 } else { key[d - 1] };
                let mut row = vec![0; term.len() + 1];
                let irow = if d == 0 { &rows[0] } else { &rows[d - 1] };
                levenshtein_row(d, p, c, &term, irow, &rows[d], &mut row);
                let bit = bits[d].next(peq[usize::from(c)], d, mask);
                for (column, &want) in row.iter().enumerate() {
                    assert_eq!(bit.cost(column), want, "term {term:?} key {key:?} depth {d} column {column}");
                }
                rows.push(row);
                bits.push(bit);
            }
        }
    }

    /// A typo walk decides and skips the same on bit rows as on `levenshtein_row`'s.
    #[test]
    fn bit_rows_walk_as_the_levenshtein_rows() {
        let mut rng = 0x2545_f491_4f6c_dd1du64;
        for case in 0..400 {
            let token = String::from_utf8(random_bytes(&mut rng, 10)).expect("ascii");
            let mut keys: Vec<String> =
                (0..300).map(|_| String::from_utf8(random_bytes(&mut rng, 12)).expect("ascii")).collect();
            keys.sort();
            keys.dedup();
            let (prefix, cost) = (case % 3 == 0, 1 + case % 2);
            let mut bit = FuzzyMatcher::new(&token, prefix, cost);
            let mut scalar = FuzzyMatcher::new(&token, prefix, cost);
            scalar.peq = None;
            scalar.rows = vec![(0..=scalar.term.len() as i32).collect()];
            for key in &keys {
                let (a, b) = (bit.accepts(key.as_bytes()), scalar.accepts(key.as_bytes()));
                assert_eq!(a, b, "token {token} key {key} prefix {prefix} cost {cost}");
                if !a {
                    let (sa, sb) = (bit.skip(), scalar.skip());
                    let shape = |s: Option<Skip>| match s {
                        None => None,
                        Some(Skip::Under(n)) => Some((n, None)),
                        Some(Skip::To(n, b)) => Some((n, Some(b))),
                    };
                    assert_eq!(shape(sa), shape(sb), "token {token} key {key}");
                }
            }
        }
    }

    #[test]
    fn fuzzy_matcher_one_typo() {
        let mut m = FuzzyMatcher::new("election", false, 1);
        let terms = ["elction", "electio", "election", "elections", "electron", "erection", "zzz"];
        let got: Vec<&str> = terms.iter().copied().filter(|t| m.accepts(t.as_bytes())).collect();
        assert!(got.contains(&"elction") && got.contains(&"elections") && got.contains(&"electron"));
        assert!(!got.contains(&"zzz"));
    }
}
