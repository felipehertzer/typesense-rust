//! The time a write sees. In a cluster every node applies a replicated write at its own moment, so what the
//! write records (a collection's `created_at`) is taken from when the leader received it: the state machine runs
//! each write inside [`with_time`]. Deviation from v31: v31 reads each node's own clock, so the nodes of
//! a cluster disagree on `created_at`.

use std::cell::Cell;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

thread_local! {
    static AT_US: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Now, or the time of the replicated write this thread applies.
pub fn now() -> SystemTime {
    AT_US.with(std::cell::Cell::get).map_or_else(SystemTime::now, |us| UNIX_EPOCH + Duration::from_micros(us))
}

/// Seconds since the epoch of [`now`].
pub fn now_secs() -> u64 {
    now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Runs `f` with [`now`] at `us` microseconds since the epoch (0: the real clock).
pub fn with_time<T>(us: u64, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<u64>);
    impl Drop for Reset {
        fn drop(&mut self) {
            AT_US.with(|t| t.set(self.0));
        }
    }
    let _reset = Reset(AT_US.with(|t| t.replace((us > 0).then_some(us))));
    f()
}

#[cfg(test)]
mod tests {
    #[test]
    fn writes_see_the_leaders_time() {
        assert_eq!(super::with_time(5_000_000, super::now_secs), 5);
        assert!(super::now_secs() > 1_700_000_000);
        assert!(super::with_time(0, super::now_secs) > 1_700_000_000);
    }
}
