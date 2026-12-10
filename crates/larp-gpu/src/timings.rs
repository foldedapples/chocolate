//! Opt-in timings for diagnosing gameplay (`LARP_TIMINGS=1`): one `timings`
//! line with the frame line (every five seconds, at info, so a release
//! build prints it) that puts in one place what limits a frame:
//!
//! - CPU frame prep: our time preparing submissions per frame, and the
//!   submitting thread's wait for the card;
//! - GPU idle: how long per frame the card had nothing of ours queued, and
//!   how much of that while our submitting thread was still working (the
//!   card idle behind us) (`crate::host`'s card clock);
//! - pipeline compile stalls: title threads held at a draw or dispatch
//!   whose pipeline was not made yet (`crate::pipeline::make` `ready`),
//!   and draws dropped without a pipeline;
//! - archive queue waits: how long a DirectStorage request waited for a
//!   worker (`larp-hle` `dstorage`);
//! - VRAM: the card's memory in use against the budget, the PC's memory
//!   the card uses (what Windows moved off the card), and the textures the
//!   layer gave up or placed past its target (`crate::cardmem`);
//! - presentation: every run already logs the times between presents
//!   (`crate::host` `Meter::intervals_line`, next to the frame line), so
//!   this line leaves them to it.
//!
//! Off, each place costs a load of a flag set once ([`on`]) and a branch:
//! nothing is timed, nothing is stored, no lock is taken. Most places are
//! off the per-draw path anyway (a pipeline wait, a request, a present).

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

/// 0: not read yet, 1: off, 2: on.
static ON: AtomicU8 = AtomicU8::new(0);

/// Whether `LARP_TIMINGS` asks for the timings (set and not `0`, `off`
/// or empty). Read once.
#[inline]
pub fn on() -> bool {
    match ON.load(Relaxed) {
        0 => read_on(),
        state => state == 2,
    }
}

#[cold]
fn read_on() -> bool {
    let on = std::env::var("LARP_TIMINGS").is_ok_and(|v| asks(&v));
    ON.store(if on { 2 } else { 1 }, Relaxed);
    on
}

/// Whether a value of `LARP_TIMINGS` turns the timings on.
fn asks(value: &str) -> bool {
    let v = value.trim();
    !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false"))
}

/// Waits of one kind: how many, their sum and the longest, in microseconds.
pub struct Waits {
    n: AtomicU64,
    sum_us: AtomicU64,
    max_us: AtomicU64,
}

impl Waits {
    const fn new() -> Waits {
        Waits { n: AtomicU64::new(0), sum_us: AtomicU64::new(0), max_us: AtomicU64::new(0) }
    }

    /// One wait of `us` microseconds.
    pub fn add(&self, us: u64) {
        self.n.fetch_add(1, Relaxed);
        self.sum_us.fetch_add(us, Relaxed);
        self.max_us.fetch_max(us, Relaxed);
    }

    /// One wait from `since` until now.
    pub fn since(&self, since: Instant) {
        self.add(u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX));
    }

    /// (count, sum in ms, longest in ms), and starts again.
    fn take(&self) -> (u64, f64, f64) {
        let n = self.n.swap(0, Relaxed);
        let sum = self.sum_us.swap(0, Relaxed) as f64 / 1e3;
        let max = self.max_us.swap(0, Relaxed) as f64 / 1e3;
        (n, sum, max)
    }
}

/// DirectStorage requests' waits in the queue before a worker takes them.
pub static ARCHIVE_QUEUE: Waits = Waits::new();

/// Title threads' waits at a draw or dispatch for a pipeline being made.
pub(crate) static PIPELINE_WAIT: Waits = Waits::new();

/// Kept textures the layer dropped for its budget (count, bytes) and
/// textures placed past its target.
static VRAM_GIVEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// `crate::cardmem` gave up or went past its target (`what` is one of its
/// counts; others are not kept here).
pub(crate) fn cardmem(what: usize, n: u64) {
    let at = match what {
        crate::cardmem::KEPT_DROPPED => 0,
        crate::cardmem::KEPT_DROPPED_BYTES => 1,
        crate::cardmem::PAST_TARGET => 2,
        _ => return,
    };
    VRAM_GIVEN[at].fetch_add(n, Relaxed);
}

/// Per-second figures summed until the line: seconds, frames, and per
/// frame in ms: preparing, waiting for the card, the card with nothing of
/// ours queued, of that behind our submitting thread; draws dropped.
static SECONDS: Mutex<[f64; 7]> = Mutex::new([0.0; 7]);

/// The frame line's second (only called when [`on`]): `frames` in it, and
/// per frame `prep_ms` preparing, `wait_ms` waiting for the card,
/// `idle_ms` with nothing of ours queued, `behind_ms` of that while our
/// submitting thread worked, `dropped` draws without a pipeline.
pub(crate) fn second(frames: f64, prep_ms: f64, wait_ms: f64, idle_ms: f64, behind_ms: f64, dropped: f64) {
    let mut s = SECONDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    s[0] += 1.0;
    s[1] += frames;
    for (i, v) in [prep_ms, wait_ms, idle_ms, behind_ms, dropped].into_iter().enumerate() {
        s[2 + i] += v * frames;
    }
}

/// The `timings` line (only called when [`on`]), with the frame line.
pub(crate) fn report() {
    let s = std::mem::take(&mut *SECONDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    let frames = s[1].max(1.0);
    let [prep, wait, idle, behind, dropped] = [2, 3, 4, 5, 6].map(|i| s[i] / frames);
    let (pn, psum, pmax) = PIPELINE_WAIT.take();
    let (an, asum, amax) = ARCHIVE_QUEUE.take();
    let archive = if an == 0 {
        "none".to_owned()
    } else {
        format!("{an} requests, mean {:.2} ms, worst {amax:.1}", asum / an as f64)
    };
    let given = VRAM_GIVEN.each_ref().map(|c| c.swap(0, Relaxed));
    let vram = match crate::cardmem::figures() {
        Some(f) => format!(
            "{} of {} MB budget in use, {} MB of the PC's memory used by the card",
            f.used >> 20,
            f.budget >> 20,
            f.shared >> 20
        ),
        None => "no figures from the system".to_owned(),
    };
    tracing::info!(
        "timings over {:.0} s, per frame: CPU prep {prep:.2} ms, waiting for the GPU {wait:.2} ms; GPU with nothing \
         queued {idle:.2} ms ({behind:.2} ms of it behind our CPU)\n  pipeline waits {pn} ({psum:.1} ms in all, worst \
         {pmax:.1}), draws dropped without a pipeline {dropped:.1}/frame; archive queue waits: {archive}\n  VRAM: \
         {vram}; kept textures dropped {} ({} MB), placed past target {}",
        s[0],
        given[0],
        given[1] >> 20,
        given[2],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_reads_values() {
        for on in ["1", "yes", "on", " 2 "] {
            assert!(asks(on), "{on}");
        }
        for off in ["", " ", "0", "off", "OFF", "false"] {
            assert!(!asks(off), "{off:?}");
        }
    }

    #[test]
    fn waits_take_and_reset() {
        let w = Waits::new();
        w.add(1_000);
        w.add(3_000);
        assert_eq!(w.take(), (2, 4.0, 3.0));
        assert_eq!(w.take(), (0, 0.0, 0.0));
    }
}
