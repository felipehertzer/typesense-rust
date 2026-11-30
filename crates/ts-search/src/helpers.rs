//! Threads kept to help a long dictionary walk over the cores (`text::walk_dictionary`). Each waits on a condition
//! variable until there is work: the rayon pool spun its threads for a while after every job (a 2-typo search spent
//! several times its own CPU waking and winding down every core), and starting threads per walk cost more than the
//! walk on a machine with many cores.
//!
//! One run at a time takes the helpers; a run that finds them taken does its work alone. A run wakes only the helpers
//! its work pays for, and there is one per physical core but the caller's: two threads on one core (SMT) each run
//! slower and are each charged in full, and every helper woken costs its wake-up (a 2-typo search with every
//! logical core woken spent 1.1 to 1.8 times v31's CPU, for half its time).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// How long a helper takes to start on a run after it opens (an average of the runs so far, ns): a run is worth
/// it for work several times this (`wake_cost`). Tens of microseconds on a machine of its own, some tenths of a
/// millisecond on a virtual one (WSL2).
static WAKE_NS: AtomicU64 = AtomicU64::new(100_000);

/// What waking the helpers costs on this machine (`WAKE_NS`).
pub fn wake_cost() -> Duration {
    Duration::from_nanos(WAKE_NS.load(Ordering::Relaxed))
}

/// The work of the open run, borrowed from its caller: a helper calls it only between entering the run while it
/// is open and leaving it, and the caller closes the run and waits for every helper inside to leave before its
/// work goes out of scope (`run`).
#[derive(Clone, Copy)]
struct Work(*const (dyn Fn() + Sync));

// SAFETY: the work is `Sync`, and it is only called while its caller keeps it alive (see `Work`).
unsafe impl Send for Work {}

#[derive(Default)]
struct State {
    open: Option<Work>,
    /// Counts the runs opened, so a helper takes each at most once.
    run: u64,
    /// Helpers calling the open run's work.
    inside: usize,
    /// Helpers the open run still takes.
    slots: usize,
    /// A helper's call of the work panicked.
    panicked: bool,
    /// When the open run opened, until its first helper starts (`WAKE_NS`).
    opened_at: Option<Instant>,
}

struct Helpers {
    state: Mutex<State>,
    wake: Condvar,
    left: Condvar,
    threads: usize,
}

/// The cores this process may run on, a physical core's threads counted once (Linux: the threads of a core, from
/// cpu0's siblings; elsewhere every logical CPU).
fn cores() -> usize {
    let logical = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let per_core = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/topology/thread_siblings_list")
        .map_or(1, |s| siblings(&s));
    (logical / per_core.max(1)).max(1)
}

/// The CPUs a sysfs CPU list names ("0,8", "0-1", "0"), counted.
fn siblings(list: &str) -> usize {
    list.trim()
        .split(',')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('-') {
            Some((a, b)) => {
                b.trim().parse::<usize>().unwrap_or(0).saturating_sub(a.trim().parse::<usize>().unwrap_or(0)) + 1
            }
            None => 1,
        })
        .sum()
}

fn helpers() -> &'static Helpers {
    static HELPERS: OnceLock<&'static Helpers> = OnceLock::new();
    HELPERS.get_or_init(|| {
        let threads = cores().saturating_sub(1);
        let h: &'static Helpers = Box::leak(Box::new(Helpers {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
            left: Condvar::new(),
            threads,
        }));
        let mut started = 0;
        for i in 0..threads {
            if std::thread::Builder::new().name(format!("walk-helper-{i}")).spawn(move || h.serve()).is_ok() {
                started += 1;
            }
        }
        if started < threads {
            // Fewer helpers than asked for: runs still work (the caller does what they leave).
            eprintln!("walk helpers: {started} of {threads} threads started");
        }
        h
    })
}

impl Helpers {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn serve(&self) {
        let mut seen = 0;
        let mut st = self.lock();
        loop {
            let work = loop {
                if st.run != seen {
                    seen = st.run;
                    if let Some(w) = st.open
                        && st.slots > 0
                    {
                        st.slots -= 1;
                        break w;
                    }
                }
                st = self.wake.wait(st).unwrap_or_else(std::sync::PoisonError::into_inner);
            };
            st.inside += 1;
            if let Some(at) = st.opened_at.take() {
                let ns = at.elapsed().as_nanos().min(u128::from(u32::MAX)) as u64;
                let avg = WAKE_NS.load(Ordering::Relaxed);
                WAKE_NS.store(avg - avg / 8 + ns / 8, Ordering::Relaxed);
            }
            drop(st);
            // SAFETY: entered while the run was open; its caller waits for `inside` to fall to 0 before the work goes.
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { (*work.0)() })).is_ok();
            st = self.lock();
            st.inside -= 1;
            st.panicked |= !ok;
            if st.inside == 0 {
                self.left.notify_all();
            }
        }
    }
}

/// The helpers a run can have (`run`'s `helpers` is capped at this).
pub fn available() -> usize {
    helpers().threads
}

/// Calls `work` on this thread and on up to `helpers` helpers at once (each call takes what is left of the shared
/// work until none is: `work` hands out its parts itself), and returns when every call that started has ended. With
/// the helpers taken by another run, or none on this machine, `work` runs here alone.
pub fn run(work: &(dyn Fn() + Sync), helpers_wanted: usize) {
    let h = helpers();
    let opened = {
        let mut st = h.lock();
        if st.open.is_some() || h.threads == 0 || helpers_wanted == 0 {
            false
        } else {
            // SAFETY: only the lifetime is erased; the run is closed and every helper inside has left before this
            // function returns, while `work` is still borrowed (see `Work`).
            let erased: *const (dyn Fn() + Sync + 'static) =
                unsafe { std::mem::transmute(std::ptr::from_ref::<dyn Fn() + Sync + '_>(work)) };
            st.open = Some(Work(erased));
            st.slots = helpers_wanted.min(h.threads);
            st.run += 1;
            st.opened_at = Some(Instant::now());
            true
        }
    };
    if opened {
        for _ in 0..helpers_wanted.min(h.threads) {
            h.wake.notify_one();
        }
    }
    let mine = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
    if opened {
        let mut st = h.lock();
        st.open = None;
        st.slots = 0;
        st.opened_at = None;
        while st.inside > 0 {
            st = h.left.wait(st).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        if std::mem::take(&mut st.panicked) {
            drop(st);
            panic!("a walk helper panicked");
        }
    }
    if let Err(p) = mine {
        std::panic::resume_unwind(p);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Every part of a run is done once, by the caller or a helper, whatever runs go on at the same time.
    #[test]
    fn every_part_is_done_once() {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(|| {
                    for i in 0..200 {
                        let next = AtomicUsize::new(0);
                        let done: Vec<AtomicUsize> = (0..64).map(|_| AtomicUsize::new(0)).collect();
                        super::run(
                            &|| loop {
                                let i = next.fetch_add(1, Ordering::Relaxed);
                                let Some(d) = done.get(i) else { break };
                                d.fetch_add(1, Ordering::Relaxed);
                            },
                            1 + i % 4,
                        );
                        assert!(done.iter().all(|d| d.load(Ordering::Relaxed) == 1));
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().expect("runs");
        }
    }

    #[test]
    fn a_core_list_counts_its_threads() {
        assert_eq!(
            [super::siblings("0,8\n"), super::siblings("0-1"), super::siblings("0"), super::siblings("0-3,8-11")],
            [2, 2, 1, 8]
        );
    }
}
