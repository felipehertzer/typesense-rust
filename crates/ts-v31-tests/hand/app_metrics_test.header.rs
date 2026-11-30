//! v31 `test/app_metrics_test.cpp`, ported (see `src/lib.rs`): v31's `AppMetrics` is the server's
//! `ts_server::stats` (`/stats.json` and the access log).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_server::stats::{SEARCH, Stats, format_access_log};
use ts_v31_tests::*;
