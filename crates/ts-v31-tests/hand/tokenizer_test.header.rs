//! v31 `test/tokenizer_test.cpp`, ported (see `src/lib.rs`): v31's `Tokenizer` is `ts_text::Tokenizer`.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// v31 `Tokenizer(text, normalize, no_op[, locale[, symbols_to_index[, separators]]])`.
struct Tokenizer {
    tokens: Vec<ts_text::Token>,
    next_at: usize,
}

impl Tokenizer {
    fn with(text: impl AsRef<str>, normalize: bool, no_op: bool, locale: &str, symbols: &[char], separators: &[char]) -> Self {
        let symbols: Vec<u8> = symbols.iter().map(|c| *c as u8).collect();
        let separators: Vec<u8> = separators.iter().map(|c| *c as u8).collect();
        let opts = ts_text::TokenizerOptions { normalize, no_op, locale, symbols_to_index: &symbols, separators: &separators, ..Default::default() };
        let tokens = ts_text::Tokenizer::new(text.as_ref(), opts).map(|t| t.collect()).unwrap_or_default();
        Tokenizer { tokens, next_at: 0 }
    }
    fn new(text: impl AsRef<str>, normalize: bool, no_op: bool) -> Self {
        Self::with(text, normalize, no_op, "", &[], &[])
    }
    fn new4(text: impl AsRef<str>, normalize: bool, no_op: bool, locale: &str) -> Self {
        Self::with(text, normalize, no_op, locale, &[], &[])
    }
    fn new5(text: impl AsRef<str>, normalize: bool, no_op: bool, locale: &str, symbols: impl AsRef<[char]>) -> Self {
        Self::with(text, normalize, no_op, locale, symbols.as_ref(), &[])
    }
    fn new6(text: impl AsRef<str>, normalize: bool, no_op: bool, locale: &str, symbols: impl AsRef<[char]>, separators: impl AsRef<[char]>) -> Self {
        Self::with(text, normalize, no_op, locale, symbols.as_ref(), separators.as_ref())
    }
    /// `tokenize(tokens)`: every token appended.
    fn tokenize(&mut self, out: &mut Vec<String>) {
        out.extend(self.tokens.iter().map(|t| t.text.clone()));
    }
    /// `next(token, token_index)`.
    fn next(&mut self, token: &mut String, index: &mut usize) -> bool {
        let Some(t) = self.tokens.get(self.next_at) else { return false };
        *token = t.text.clone();
        *index = t.index;
        self.next_at += 1;
        true
    }
    /// `next(token, token_index, start_index, end_index)`.
    fn next4(&mut self, token: &mut String, index: &mut usize, start: &mut usize, end: &mut usize) -> bool {
        let Some(t) = self.tokens.get(self.next_at) else { return false };
        *token = t.text.clone();
        *index = t.index;
        *start = t.start;
        *end = t.end;
        self.next_at += 1;
        true
    }
}
