//! v31 `test/match_score_test.cpp`, ported (see `src/lib.rs`): v31's `Match` is `ts_search::text::match_window`
//! and `posting_list_t::has_phrase_match` is `ts_search::positions::has_phrase`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_search::text::{MAX_DISPLACEMENT, MatchInfo, TokenPositions, WINDOW_SIZE, match_window};

fn tp(last_token: bool, positions: &[u16]) -> TokenPositions {
    TokenPositions { last_token, positions: positions.to_vec() }
}

/// `Match(100, token_offsets, populate_window, check_exact_match)`.
fn m(token_offsets: &[TokenPositions], populate_window: bool, check_exact_match: bool) -> MatchInfo {
    match_window(token_offsets, populate_window, check_exact_match)
}

/// `posting_list_t::has_phrase_match(token_offsets)`.
fn has_phrase_match(token_offsets: &[TokenPositions]) -> bool {
    let tp: Vec<(bool, Vec<u16>)> = token_offsets.iter().map(|t| (t.last_token, t.positions.clone())).collect();
    ts_search::positions::has_phrase(&tp)
}
