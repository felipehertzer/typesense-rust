//! `GET /metrics.json`: v31 `SystemMetrics::get` (src/system_metrics.cpp), every value a string, printed
//! as v31 prints it (`dump(2)`).
//!
//! Deviations (v31 under-reports or reports nothing there):
//! - `typesense_memory_resident_bytes`: v31 reports jemalloc's `stats.resident`, an upper bound (it counts pages
//!   never touched) that misses what is not allocated through jemalloc (hnswlib's vector graph there; the mapped
//!   index files here). Here it is the process's resident set as the OS counts it, so it can be below `active`.
//!   On Linux the other `typesense_memory_*` keys and the `typesense_jemalloc_*` ones are v31's, from the same
//!   jemalloc statistics (the server runs on jemalloc there). macOS builds keep the system allocator: `allocated`
//!   = bytes in use, `mapped` = bytes the heap holds from the OS, `active` = those of them that can be resident,
//!   `fragmentation_ratio` = 1 − allocated / active; no `metadata`, `retained` or `typesense_jemalloc_*`.
//! - `system_network_*`: v31 reads only an interface named `ens5` or `eth0` and reports 0 on any other
//!   host; here it is the interface of the default route (`ens5`/`eth0` when there is none).
//! - Linux `sysinfo` sizes are multiplied by `mem_unit`, which v31 leaves out.

use std::collections::BTreeMap;
use std::path::Path;

fn fixed2(v: f32) -> String {
    format!("{v:.2}")
}

/// The metrics for a server whose data lives in `data_dir`. The CPU's share is measured over 100 ms as v31 does;
/// the other metrics are read meanwhile (v31 reads them before it starts the 100 ms).
pub fn collect(data_dir: &Path) -> BTreeMap<String, String> {
    let cpu = CpuWindow::open();
    let mut m = BTreeMap::new();
    let mut put = |k: &str, v: String| {
        m.insert(k.to_string(), v);
    };
    if let Some((total, used)) = disk(data_dir) {
        put("system_disk_total_bytes", total.to_string());
        put("system_disk_used_bytes", used.to_string());
    }
    memory_metrics(&mut put);
    put("system_memory_total_bytes", memory_total_bytes().to_string());
    put("system_memory_used_bytes", memory_used_bytes().to_string());
    linux_only(&mut put, cpu);
    m
}

/// v31 `cached_resource_stat_t` (src/cached_resource_stat.cpp): whether the disk or memory is past the
/// configured limits, measured at most every 5 seconds. Both limits at 100 means never. Finding too little
/// memory also asks the housekeeping thread for a purge of the allocator's unused memory (v31
/// `HouseKeeper::request_memory_purge`).
pub struct ResourceCheck {
    last: std::sync::Mutex<Option<(std::time::Instant, Option<&'static str>)>>,
    purge_requested: std::sync::Mutex<bool>,
    purge_wake: std::sync::Condvar,
}

impl Default for ResourceCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceCheck {
    pub fn new() -> Self {
        Self {
            last: std::sync::Mutex::new(None),
            purge_requested: std::sync::Mutex::new(false),
            purge_wake: std::sync::Condvar::new(),
        }
    }

    /// None when there is room, else `OUT_OF_DISK` / `OUT_OF_MEMORY`.
    pub fn status(&self, data_dir: &Path, disk_max_pct: i64, memory_max_pct: i64) -> Option<&'static str> {
        if disk_max_pct == 100 && memory_max_pct == 100 {
            return None;
        }
        let Ok(mut last) = self.last.lock() else { return None };
        if let Some((at, status)) = *last
            && at.elapsed() < std::time::Duration::from_secs(5)
        {
            return status;
        }
        let status = resource_status(data_dir, disk_max_pct, memory_max_pct);
        *last = Some((std::time::Instant::now(), status));
        if status == Some("OUT_OF_MEMORY") {
            self.request_purge();
        }
        status
    }

    /// The next `status` measures again (v31 `invalidate_cache`, after a purge).
    pub fn invalidate(&self) {
        if let Ok(mut last) = self.last.lock() {
            *last = None;
        }
    }

    fn request_purge(&self) {
        if let Ok(mut requested) = self.purge_requested.lock()
            && !*requested
        {
            *requested = true;
            self.purge_wake.notify_one();
        }
    }

    /// Waits up to `timeout`; true (and the request taken) as soon as a purge is asked for and `not_before` has
    /// passed. A request inside the cooldown stays for a later wait (v31 `HouseKeeper::run`).
    pub fn wait_for_purge(&self, timeout: std::time::Duration, not_before: std::time::Instant) -> bool {
        let Ok(requested) = self.purge_requested.lock() else {
            std::thread::sleep(timeout);
            return false;
        };
        let due = |r: &mut bool| *r && std::time::Instant::now() >= not_before;
        let Ok((mut requested, _)) = self.purge_wake.wait_timeout_while(requested, timeout, |r| !due(r)) else {
            return false;
        };
        if due(&mut requested) {
            *requested = false;
            return true;
        }
        false
    }
}

/// v31 `get_resource_status`.
fn resource_status(data_dir: &Path, disk_max_pct: i64, memory_max_pct: i64) -> Option<&'static str> {
    if let Some((total, used)) = disk(data_dir)
        && total > 0
        && used as f64 / total as f64 * 100.0 > disk_max_pct as f64
    {
        eprintln!("disk_total_bytes: {total}, disk_used_bytes: {used}");
        return Some("OUT_OF_DISK");
    }
    let (total, used) = (memory_total_bytes(), memory_used_bytes());
    if used == 0 {
        return None;
    }
    if used >= total {
        return Some("OUT_OF_MEMORY");
    }
    // Free memory must stay above 500 MB or `100 - max` % of the total, whichever is lower.
    let free_min = (500u64 << 20).min((100 - memory_max_pct.clamp(0, 100)) as u64 * total / 100);
    if total - used < free_min {
        eprintln!(
            "memory_total: {total}, all_memory_used: {used}, free_mem: {}, memory_free_min: {free_min}",
            total - used
        );
        return Some("OUT_OF_MEMORY");
    }
    None
}

/// `dump(2)` of a flat object of strings: sorted keys, two-space indent.
pub fn to_pretty_json(m: &BTreeMap<String, String>) -> String {
    if m.is_empty() {
        return "{}".into();
    }
    let mut out = String::from("{\n");
    for (i, (k, v)) in m.iter().enumerate() {
        out.push_str("  ");
        ts_json::write_str(&mut out, k);
        out.push_str(": ");
        ts_json::write_str(&mut out, v);
        if i + 1 < m.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push('}');
    out
}

fn disk(path: &Path) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: statvfs is a plain C struct; all zero bytes is a value of it.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a valid C string and `st` a writable statvfs.
    if unsafe { libc::statvfs(c.as_ptr(), &raw mut st) } != 0 {
        return None;
    }
    let frsize = st.f_frsize as u64;
    let blocks = st.f_blocks as u64;
    Some((blocks * frsize, (blocks - st.f_bavail as u64) * frsize))
}

/// Linux: v31's figures from jemalloc's statistics (`typesense_memory_*` bar `resident`, then
/// `get_jemalloc_diagnostics`' `typesense_jemalloc_*`), read after a fresh epoch. `resident` is the process's
/// resident set: jemalloc's `stats.resident` is an upper bound (it counts pages never touched; 575 MiB against a
/// 374 MiB resident set after a 40k-document import on arm64, where its pages are 64 KiB) and misses the mapped
/// index files.
#[cfg(target_os = "linux")]
fn memory_metrics(put: &mut impl FnMut(&str, String)) {
    put("typesense_memory_resident_bytes", resident_bytes().to_string());
    let epoch_ok = jemalloc::refresh();
    // v31 starts both at 1 and leaves them there when a read fails.
    let allocated: usize = jemalloc::read("stats.allocated").unwrap_or(1);
    let active: usize = jemalloc::read("stats.active").unwrap_or(1);
    put("typesense_memory_allocated_bytes", allocated.to_string());
    put("typesense_memory_active_bytes", active.to_string());
    for key in ["metadata", "mapped", "retained"] {
        put(
            &format!("typesense_memory_{key}_bytes"),
            jemalloc::read::<usize>(&format!("stats.{key}")).unwrap_or(0).to_string(),
        );
    }
    put("typesense_memory_fragmentation_ratio", fixed2(1.0 - allocated as f32 / active as f32));
    jemalloc::diagnostics(put, epoch_ok);
}

/// macOS (the system allocator, every zone): `resident` = the process's resident set, `allocated` = bytes in use,
/// `mapped` = bytes held from the OS, `active` = those of them that can be resident.
#[cfg(target_os = "macos")]
fn memory_metrics(put: &mut impl FnMut(&str, String)) {
    let resident = resident_bytes();
    put("typesense_memory_resident_bytes", resident.to_string());
    let h = heap();
    put("typesense_memory_allocated_bytes", h.in_use.to_string());
    // Pages the heap holds that are resident: an allocator's reservation (macOS zones reserve address space
    // ahead) is not active memory.
    let active = h.held.min(resident);
    put("typesense_memory_active_bytes", active.to_string());
    put("typesense_memory_mapped_bytes", h.held.to_string());
    let ratio = if active == 0 { 0.0 } else { (1.0 - (h.in_use as f32 / active as f32)).max(0.0) };
    put("typesense_memory_fragmentation_ratio", fixed2(ratio));
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn memory_metrics(put: &mut impl FnMut(&str, String)) {
    put("typesense_memory_resident_bytes", resident_bytes().to_string());
}

/// v31 `purge_jemalloc_unused_memory`: every arena's unused dirty pages back to the OS now. Linux only, as v31.
#[cfg(target_os = "linux")]
pub fn purge_unused_memory() -> bool {
    jemalloc::command("arena.4096.purge")
}

#[cfg(not(target_os = "linux"))]
pub fn purge_unused_memory() -> bool {
    false
}

/// jemalloc's `mallctl` interface (http://jemalloc.net/jemalloc.3.html#mallctl_namespace).
#[cfg(target_os = "linux")]
mod jemalloc {
    use std::ffi::CString;
    use std::ptr::null_mut;
    use tikv_jemalloc_sys::mallctl;

    /// `MALLCTL_ARENAS_ALL`: the index naming every arena at once.
    const ARENAS_ALL: u32 = 4096;

    /// The value of `name`, which jemalloc stores as a `T` (an exact-size read: a wrong size is refused).
    pub fn read<T: Copy + Default>(name: &str) -> Option<T> {
        let name = CString::new(name).ok()?;
        let mut value = T::default();
        let mut len = std::mem::size_of::<T>();
        // SAFETY: `value` is a writable T of `len` bytes and jemalloc writes at most `len` bytes there.
        let rc = unsafe { mallctl(name.as_ptr(), (&raw mut value).cast(), &mut len, null_mut(), 0) };
        (rc == 0 && len == std::mem::size_of::<T>()).then_some(value)
    }

    /// Runs a mallctl that takes and returns nothing (`arena.<i>.purge`, `thread.tcache.flush`).
    pub fn command(name: &str) -> bool {
        let Ok(name) = CString::new(name) else { return false };
        // SAFETY: no value is read or written.
        unsafe { mallctl(name.as_ptr(), null_mut(), null_mut(), null_mut(), 0) == 0 }
    }

    /// v31: this thread's cache flushed, then a new epoch, so the statistics read next are current.
    pub fn refresh() -> bool {
        command("thread.tcache.flush");
        let Ok(name) = CString::new("epoch") else { return false };
        let mut epoch: u64 = 1;
        let mut len = std::mem::size_of::<u64>();
        // SAFETY: `epoch` is a readable and writable u64 of `len` bytes.
        unsafe { mallctl(name.as_ptr(), (&raw mut epoch).cast(), &mut len, (&raw mut epoch).cast(), len) == 0 }
    }

    /// v31 `get_jemalloc_diagnostics`: failed reads are left out and counted in `stats_read_errors`.
    pub fn diagnostics(put: &mut impl FnMut(&str, String), epoch_ok: bool) {
        const P: &str = "typesense_jemalloc_";
        if !epoch_ok {
            put(&format!("{P}stats_read_errors"), "1".into());
            return;
        }
        // Puts `value` under `key`; 1 (an error) when the read failed.
        let mut emit = |key: &str, value: Option<String>| -> u32 {
            match value {
                Some(v) => {
                    put(&format!("{P}{key}"), v);
                    0
                }
                None => 1,
            }
        };
        fn text<T: ToString>(v: Option<T>) -> Option<String> {
            v.map(|v| v.to_string())
        }
        let mut errors = 0u32;
        // C++'s `std::to_string(bool)` prints the integer.
        errors += emit("background_thread_enabled", text(read::<u8>("background_thread")));
        errors += emit("background_thread_num_threads", text(read::<usize>("stats.background_thread.num_threads")));
        errors += emit("background_thread_num_runs", text(read::<u64>("stats.background_thread.num_runs")));
        errors += emit("page_size", text(read::<usize>("arenas.page")));
        let merged = format!("stats.arenas.{ARENAS_ALL}.");
        errors += emit("dirty_pages", text(read::<usize>(&format!("{merged}pdirty"))));
        errors += emit("muzzy_pages", text(read::<usize>(&format!("{merged}pmuzzy"))));
        errors += emit("dirty_purged_pages", text(read::<u64>(&format!("{merged}dirty_purged"))));
        errors += emit("muzzy_purged_pages", text(read::<u64>(&format!("{merged}muzzy_purged"))));
        let narenas = read::<u32>("arenas.narenas");
        if narenas.is_none() {
            errors += 1;
        }
        for i in 0..narenas.unwrap_or(0) {
            let arena = format!("arena.{i}.");
            match read::<u8>(&format!("{arena}initialized")) {
                Some(0) => continue,
                None => {
                    errors += 1;
                    continue;
                }
                Some(_) => {}
            }
            let key = format!("arena_{i}_");
            let stats = format!("stats.arenas.{i}.");
            errors += emit(&format!("{key}dirty_decay_ms"), text(read::<isize>(&format!("{arena}dirty_decay_ms"))));
            errors += emit(&format!("{key}muzzy_decay_ms"), text(read::<isize>(&format!("{arena}muzzy_decay_ms"))));
            errors += emit(&format!("{key}dirty_pages"), text(read::<usize>(&format!("{stats}pdirty"))));
            errors += emit(&format!("{key}muzzy_pages"), text(read::<usize>(&format!("{stats}pmuzzy"))));
        }
        put(&format!("{P}stats_read_errors"), errors.to_string());
    }
}

#[cfg(target_os = "macos")]
struct Heap {
    in_use: u64,
    held: u64,
}

#[cfg(target_os = "macos")]
fn heap() -> Heap {
    // SAFETY: malloc_statistics_t is a plain C struct; all zero bytes is a value of it.
    let mut s: libc::malloc_statistics_t = unsafe { std::mem::zeroed() };
    // SAFETY: a null zone asks for the statistics of every zone.
    unsafe { libc::malloc_zone_statistics(std::ptr::null_mut(), &raw mut s) };
    Heap { in_use: s.size_in_use as u64, held: s.size_allocated as u64 }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn malloc_zone_pressure_relief(zone: *mut libc::malloc_zone_t, goal: libc::size_t) -> libc::size_t;
}

/// macOS: hands the heap's free pages back to the OS when it holds at least `min_free` bytes it does not use
/// (Linux's jemalloc, like v31's, decays dirty pages on its own after ~10 s; macOS's malloc keeps them, so the
/// process grew with every burst of searches although the bytes in use stayed the same). Returns the bytes the
/// heap held before and after, when it trimmed.
#[cfg(target_os = "macos")]
pub fn release_free_memory(min_free: u64) -> Option<(u64, u64)> {
    let before = heap();
    if before.held.saturating_sub(before.in_use) < min_free {
        return None;
    }
    // SAFETY: a null zone and goal 0 ask every zone to return all the free memory it can.
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
    Some((before.held, heap().held))
}

#[cfg(target_os = "linux")]
pub fn resident_bytes() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok()))
        .unwrap_or(0);
    // SAFETY: sysconf has no preconditions.
    pages * unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64
}

#[cfg(target_os = "macos")]
pub fn resident_bytes() -> u64 {
    // SAFETY: proc_taskinfo is a plain C struct; all zero bytes is a value of it.
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
    // SAFETY: `info` is a writable proc_taskinfo of `size` bytes.
    let n = unsafe { libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, (&raw mut info).cast(), size) };
    if n == size { info.pti_resident_size } else { 0 }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn resident_bytes() -> u64 {
    0
}

/// v31 `get_cgroup_memory`: the container's memory limit and usage (cgroup v2, then v1).
#[cfg(target_os = "linux")]
fn cgroup_memory() -> Option<(u64, u64)> {
    cgroup_memory_at("/proc/self/cgroup", "/sys/fs/cgroup")
}

/// `get_cgroup_memory(limit, usage, proc_self_cgroup, root)`: the files read (parsing only; the paths are
/// Linux's in `cgroup_memory`).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn cgroup_memory_at(proc_self_cgroup: &str, root: &str) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(proc_self_cgroup).ok()?;
    let (mut v2, mut v1) = (None, None);
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("0::") {
            v2 = Some(p.to_string());
        } else {
            let mut parts = line.splitn(3, ':');
            let (_, controllers, path) = (parts.next(), parts.next(), parts.next());
            if let (Some(c), Some(p)) = (controllers, path)
                && c.contains("memory")
            {
                v1 = Some(p.to_string());
            }
        }
    }
    let read = |p: String| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    if let Some(p) = v2
        && let Some(max) = read(format!("{root}{p}/memory.max"))
        && max != "max"
        && let (Ok(limit), Some(Ok(cur))) =
            (max.parse::<u64>(), read(format!("{root}{p}/memory.current")).map(|s| s.parse::<u64>()))
    {
        return Some((limit, cur));
    }
    if let Some(p) = v1
        && let Some(Ok(limit)) = read(format!("{root}/memory{p}/memory.limit_in_bytes")).map(|s| s.parse::<u64>())
        && limit < (1u64 << 60)
        && let Some(Ok(usage)) = read(format!("{root}/memory{p}/memory.usage_in_bytes")).map(|s| s.parse::<u64>())
    {
        return Some((limit, usage));
    }
    None
}

#[cfg(target_os = "linux")]
fn sysinfo() -> Option<libc::sysinfo> {
    let mut si: libc::sysinfo = unsafe { std::mem::zeroed() };
    // SAFETY: `si` is a writable sysinfo.
    (unsafe { libc::sysinfo(&mut si) } == 0).then_some(si)
}

/// v31 `get_memory_total_bytes`.
#[cfg(target_os = "linux")]
fn memory_total_bytes() -> u64 {
    if let Some((limit, _)) = cgroup_memory() {
        return limit;
    }
    sysinfo().map_or(0, |si| si.totalram as u64 * u64::from(si.mem_unit))
}

/// v31 `get_memory_used_bytes`: the container's usage, else memory not available plus swap in use.
#[cfg(target_os = "linux")]
fn memory_used_bytes() -> u64 {
    if let Some((_, usage)) = cgroup_memory() {
        return usage;
    }
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb = |key: &str| -> u64 {
        text.lines()
            .find_map(|l| l.strip_prefix(key))
            .and_then(|r| r.split_whitespace().next())
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };
    (kb("MemTotal:") - kb("MemAvailable:")) + (kb("SwapTotal:") - kb("SwapFree:"))
}

#[cfg(target_os = "macos")]
fn memory_total_bytes() -> u64 {
    // SAFETY: sysconf has no preconditions.
    unsafe { libc::sysconf(libc::_SC_PHYS_PAGES) as u64 * libc::sysconf(libc::_SC_PAGESIZE) as u64 }
}

/// v31 on macOS: active plus wired pages.
#[cfg(target_os = "macos")]
fn memory_used_bytes() -> u64 {
    // SAFETY: vm_statistics64 is a plain C struct; all zero bytes is a value of it.
    let mut vm: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: `vm` is a writable vm_statistics64 of `count` natural_t words.
    let ok = unsafe {
        #[allow(deprecated)]
        libc::host_statistics64(libc::mach_host_self(), libc::HOST_VM_INFO64, (&raw mut vm).cast(), &raw mut count)
    };
    if ok != libc::KERN_SUCCESS {
        return 0;
    }
    // SAFETY: sysconf has no preconditions.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    (u64::from(vm.active_count) + u64::from(vm.wire_count)) * page
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn memory_total_bytes() -> u64 {
    0
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn memory_used_bytes() -> u64 {
    0
}

/// The CPU counters at the start of v31's 100 ms measure (`get_cpu_stats`), on Linux.
struct CpuWindow {
    #[cfg(target_os = "linux")]
    opened: std::time::Instant,
    #[cfg(target_os = "linux")]
    before: String,
}

impl CpuWindow {
    fn open() -> Self {
        CpuWindow {
            #[cfg(target_os = "linux")]
            opened: std::time::Instant::now(),
            #[cfg(target_os = "linux")]
            before: std::fs::read_to_string("/proc/stat").unwrap_or_default(),
        }
    }

    /// Each CPU's busy share over the 100 ms since `open` (all of them first), waiting for what is left of them.
    #[cfg(target_os = "linux")]
    fn close(self) -> Vec<f32> {
        std::thread::sleep(std::time::Duration::from_millis(100).saturating_sub(self.opened.elapsed()));
        let after = std::fs::read_to_string("/proc/stat").unwrap_or_default();
        cpu_active(&self.before, &after)
    }
}

/// Swap, CPU and network: v31 reports them on Linux only.
#[cfg(target_os = "linux")]
fn linux_only(put: &mut impl FnMut(&str, String), cpu: CpuWindow) {
    if let Some(si) = sysinfo() {
        let unit = u64::from(si.mem_unit);
        put("system_memory_total_swap_bytes", (si.totalswap as u64 * unit).to_string());
        put("system_memory_used_swap_bytes", ((si.totalswap as u64 - si.freeswap as u64) * unit).to_string());
    }
    let route = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
    let dev = std::fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let (rx, tx) = network(&route, &dev);
    put("system_network_received_bytes", rx.to_string());
    put("system_network_sent_bytes", tx.to_string());
    for (i, pct) in cpu.close().into_iter().enumerate() {
        let id = if i == 0 { String::new() } else { i.to_string() };
        put(&format!("system_cpu{id}_active_percentage"), fixed2(pct));
    }
}

#[cfg(not(target_os = "linux"))]
fn linux_only(_put: &mut impl FnMut(&str, String), _cpu: CpuWindow) {}

/// The machine's CPU busy share now (v31 `get_cpu_stats()[0].active`), over 100 ms; Linux only, as v31.
#[cfg(target_os = "linux")]
pub fn cpu_active_now() -> Option<f32> {
    let before = std::fs::read_to_string("/proc/stat").ok()?;
    std::thread::sleep(std::time::Duration::from_millis(100));
    let after = std::fs::read_to_string("/proc/stat").ok()?;
    cpu_active(&before, &after).first().copied()
}

#[cfg(not(target_os = "linux"))]
pub fn cpu_active_now() -> Option<f32> {
    None
}

/// v31 `compute_cpu_stats` over two `/proc/stat` snapshots: per `cpu*` line, the share of time not idle
/// (iowait counts as idle; guest time is left out of the total, as there).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn cpu_active(before: &str, after: &str) -> Vec<f32> {
    let parse = |s: &str| -> Vec<[u64; 10]> {
        s.lines()
            .filter(|l| l.starts_with("cpu"))
            .map(|l| {
                let mut t = [0u64; 10];
                for (slot, v) in t.iter_mut().zip(l.split_whitespace().skip(1)) {
                    *slot = v.parse().unwrap_or(0);
                }
                t
            })
            .collect()
    };
    let total = |t: &[u64; 10]| t[..8].iter().sum::<u64>();
    let active = |t: &[u64; 10]| total(t) - (t[3] + t[4]);
    parse(before)
        .iter()
        .zip(parse(after).iter())
        .map(|(p, n)| {
            if total(n) == total(p) {
                0.0
            } else {
                (active(n).wrapping_sub(active(p))) as f32 / (total(n) - total(p)) as f32 * 100.0
            }
        })
        .collect()
}

/// `linux_get_network_data` over `/proc/net/route` and `/proc/net/dev` as text: the received and sent bytes of
/// the default route's interface (`ens5`/`eth0` without one).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn network(route: &str, dev: &str) -> (u64, u64) {
    let default_iface = route.lines().skip(1).find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() > 1 && f[1] == "00000000").then(|| f[0].to_string())
    });
    for line in dev.lines().map(str::trim) {
        let Some((name, rest)) = line.split_once(':') else { continue };
        let wanted = match &default_iface {
            Some(d) => name == d,
            None => name.starts_with("ens5") || name.starts_with("eth0"),
        };
        if wanted {
            let v: Vec<u64> = rest.split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
            return (v.first().copied().unwrap_or(0), v.get(8).copied().unwrap_or(0));
        }
    }
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_like_v31() {
        let a = "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 50 0 50 400 0 0 0 0 0 0\nintr 1\n";
        let b = "cpu  150 0 150 900 0 0 0 0 0 0\ncpu0 50 0 50 500 0 0 0 0 0 0\nintr 2\n";
        let v = cpu_active(a, b);
        assert_eq!(v.iter().map(|x| fixed2(*x)).collect::<Vec<_>>(), vec!["50.00", "0.00"]);
    }

    #[test]
    fn network_follows_the_default_route() {
        let route = "Iface\tDestination\tGateway\nenp5s0\t00000000\t0101A8C0\ndocker0\t000011AC\t00000000\n";
        let dev = "Inter-|   Receive\n face |bytes\n    lo: 9 1 0 0 0 0 0 0 9 1 0 0 0 0 0 0\nenp5s0: 1000 10 0 0 0 0 0 0 2000 20 0 0 0 0 0 0\n";
        assert_eq!(network(route, dev), (1000, 2000));
        let dev = "eth0: 7 1 0 0 0 0 0 0 8 1 0 0 0 0 0 0\n";
        assert_eq!(network("Iface\tDestination\n", dev), (7, 8));
    }

    #[test]
    fn pretty_like_nlohmann_dump_2() {
        let mut m = BTreeMap::new();
        m.insert("b".to_string(), "2".to_string());
        m.insert("a".to_string(), "1".to_string());
        assert_eq!(to_pretty_json(&m), "{\n  \"a\": \"1\",\n  \"b\": \"2\"\n}");
    }

    #[test]
    fn collects_memory_on_this_host() {
        let m = collect(Path::new("."));
        assert!(m["system_memory_total_bytes"].parse::<u64>().unwrap_or(0) > 0);
        assert!(m["typesense_memory_resident_bytes"].parse::<u64>().unwrap_or(0) > 0);
        assert!(m["system_disk_total_bytes"].parse::<u64>().unwrap_or(0) > 0);
        // On Linux the allocator is jemalloc: v31's keys, every one of its statistics read.
        #[cfg(target_os = "linux")]
        {
            for key in ["allocated", "active", "metadata", "mapped", "retained"] {
                assert!(m[&format!("typesense_memory_{key}_bytes")].parse::<u64>().unwrap_or(0) > 0, "{key}");
            }
            let n = |k: &str| m[k].parse::<u64>().unwrap_or(0);
            assert!(n("typesense_memory_allocated_bytes") <= n("typesense_memory_active_bytes"));
            assert_eq!(m["typesense_jemalloc_stats_read_errors"], "0");
            assert_eq!(m["typesense_jemalloc_background_thread_enabled"], "1");
            assert!(purge_unused_memory());
        }
    }

    #[test]
    fn a_purge_waits_for_its_request_and_its_cooldown() {
        use std::time::{Duration, Instant};
        let check = std::sync::Arc::new(ResourceCheck::new());
        assert!(!check.wait_for_purge(Duration::from_millis(20), Instant::now()));
        // A request wakes the wait at once.
        let asker = check.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            asker.request_purge();
        });
        let started = Instant::now();
        assert!(check.wait_for_purge(Duration::from_secs(10), Instant::now()));
        assert!(started.elapsed() < Duration::from_secs(5));
        t.join().unwrap();
        // Taken: the next wait times out.
        assert!(!check.wait_for_purge(Duration::from_millis(20), Instant::now()));
        // Inside the cooldown a request is kept, not taken; once the cooldown is over it is.
        check.request_purge();
        assert!(!check.wait_for_purge(Duration::from_millis(20), Instant::now() + Duration::from_secs(60)));
        assert!(check.wait_for_purge(Duration::from_millis(20), Instant::now()));
    }
}
