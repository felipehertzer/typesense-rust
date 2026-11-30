//! v31's search time budget (`search_cutoff_ms`): the circuit breakers of index.cpp (`RETURN_CIRCUIT_BREAKER`,
//! `BREAK_CIRCUIT_BREAKER`), art.cpp, posting_list.h and the facet loop compare the time since the search began
//! with the budget; past it the search stops where it is, keeps what it found and reports `search_cutoff: true`.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Budget {
    begin: Instant,
    limit: Duration,
    cut: AtomicBool,
    ticks: AtomicUsize,
}

impl Budget {
    pub fn new(begin: Instant, cutoff_ms: usize) -> Self {
        Budget {
            begin,
            limit: Duration::from_millis(cutoff_ms as u64),
            cut: AtomicBool::new(false),
            ticks: AtomicUsize::new(0),
        }
    }

    /// Whether the budget is spent (v31: `now - search_begin_us > search_stop_us`); once spent it stays so.
    pub fn expired(&self) -> bool {
        if self.cut.load(Ordering::Relaxed) {
            return true;
        }
        if self.begin.elapsed() > self.limit {
            self.cut.store(true, Ordering::Relaxed);
            return true;
        }
        false
    }

    /// The check inside a loop: the clock is read every `every` calls (v31 checks every 1024 leaves or
    /// 65536 postings), the spent flag every time.
    pub fn tick(&self, every: usize) -> bool {
        if self.ticks.fetch_add(1, Ordering::Relaxed).is_multiple_of(every) {
            self.expired()
        } else {
            self.cut.load(Ordering::Relaxed)
        }
    }

    /// v31 `search_cutoff`.
    pub fn was_cut(&self) -> bool {
        self.cut.load(Ordering::Relaxed)
    }
}
