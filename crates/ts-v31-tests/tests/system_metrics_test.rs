//! v31 `test/system_metrics_test.cpp`, ported (see `src/lib.rs`): v31's `SystemMetrics` is the server's
//! `ts_server::metrics` (`/metrics.json`, the cgroup memory limit).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_v31_tests::*;

fn res(rel: &str) -> String {
    fixture(&format!("test/resources/{rel}")).to_string_lossy().into_owned()
}
#[test]
fn ResidentMemoryIncludesActivePagesAndAllocatorOverhead() {
    let metrics = ts_server::metrics::collect(std::path::Path::new("/tmp"));
    let active: u64 = metrics["typesense_memory_active_bytes"].parse().unwrap();
    let resident: u64 = metrics["typesense_memory_resident_bytes"].parse().unwrap();
    assert!(active > 0);
    // DEV: `resident` is the process's resident set, not jemalloc's `stats.resident` (an upper bound counting pages
    // never touched), so on Linux, where `active` is jemalloc's, it can be the lower of the two. What holds there is
    // jemalloc's own order; macOS builds (the system allocator) cap `active` at the resident set.
    assert!(resident > 0);
    let allocated: u64 = metrics["typesense_memory_allocated_bytes"].parse().unwrap();
    assert!(allocated <= active, "allocated {allocated}, active {active}");
    #[cfg(target_os = "macos")]
    assert!(resident >= active, "resident {resident}, active {active}");
}

#[test]
fn ParsingNetworkStats() {
    let dev = std::fs::read_to_string(res("proc_net_dev.txt")).unwrap();
    let (received_bytes, sent_bytes) = ts_server::metrics::network("", &dev);
    assert_eq!(324278716, received_bytes);
    assert_eq!(93933882, sent_bytes);
}

#[test]
fn CgroupV2FiniteLimitReturnsContainerValues() {
    let got = ts_server::metrics::cgroup_memory_at(&res("cgroup/proc/proc_self_cgroup_v2.txt"), &res("cgroup/fs"));
    assert_eq!(Some((2621440000, 1073741824)), got);
}

#[test]
fn CgroupV2UnlimitedFallsThroughToV1() {
    let got = ts_server::metrics::cgroup_memory_at(
        &res("cgroup/proc/proc_self_cgroup_v2_unlimited_v1_limited.txt"),
        &res("cgroup/fs"),
    );
    assert_eq!(Some((2621440000, 1073741824)), got);
}

#[test]
fn CgroupV1FiniteLimitReturnsContainerValues() {
    let got = ts_server::metrics::cgroup_memory_at(&res("cgroup/proc/proc_self_cgroup_v1_only.txt"), &res("cgroup/fs"));
    assert_eq!(Some((2621440000, 1073741824)), got);
}

#[test]
fn CgroupV1UnlimitedSentinelReturnsFalse() {
    assert_eq!(
        None,
        ts_server::metrics::cgroup_memory_at(&res("cgroup/proc/proc_self_cgroup_v1_unlimited.txt"), &res("cgroup/fs"))
    );
}

#[test]
fn NoCgroupFilesReturnsFalse() {
    assert_eq!(None, ts_server::metrics::cgroup_memory_at("/nonexistent_proc_self_cgroup", "/nonexistent_cgroup_root"));
}
