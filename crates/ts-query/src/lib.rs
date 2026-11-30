//! Query parsing and execution: `filter_by`, the other search parameters (`sort_by`, `facet_by`, includes,
//! multi_search merging), `q` (port in progress).

pub mod boolean;
pub mod filter;
pub mod params;
