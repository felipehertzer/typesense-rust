//! v31 `test/system_metrics_test.cpp`, ported (see `src/lib.rs`): v31's `SystemMetrics` is the server's
//! `ts_server::metrics` (`/metrics.json`, the cgroup memory limit).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_v31_tests::*;

fn res(rel: &str) -> String {
    fixture(&format!("test/resources/{rel}")).to_string_lossy().into_owned()
}
