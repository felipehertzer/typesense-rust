//! The search limits of v31's `Config` (`--max-per-page` …). The collection manager holds the current ones
//! (`CollectionManager::set_limits`), so a server and each test have their own.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// `--max-per-page` (250).
    pub max_per_page: usize,
    /// `--max-group-limit` (99).
    pub max_group_limit: usize,
    /// `--filter-by-max-ops` (100): operands plus operators in a `filter_by`.
    pub filter_by_max_ops: usize,
    /// `--max-query-len` (0 = none): a longer `q` is cut to this many code points.
    pub max_query_len: usize,
    /// `--enable-search-analytics`: searches feed the analytics rules and `first_q` names the words matched.
    pub search_analytics: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_per_page: 250,
            max_group_limit: 99,
            filter_by_max_ops: ts_query::filter::DEFAULT_FILTER_BY_MAX_OPS,
            max_query_len: 0,
            search_analytics: false,
        }
    }
}

/// v31 `StringUtils::truncate_utf8`: `text` cut to `max_chars` code points (0 = no limit).
pub fn truncate_chars(text: &str, max_chars: usize) -> &str {
    if max_chars == 0 || text.len() <= max_chars {
        return text;
    }
    match text.char_indices().nth(max_chars) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_by_code_points() {
        assert_eq!(truncate_chars("crème brûlée", 5), "crème");
        assert_eq!(truncate_chars("crème", 5), "crème");
        assert_eq!(truncate_chars("crème", 0), "crème");
        assert_eq!(truncate_chars("ab", 1), "a");
    }
}
