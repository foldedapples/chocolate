//! Fills of table constant views done at the list's close, on the thread
//! that records it, instead of by the submitting thread at submission.
//! A fill the close does not take stays a step of the submission.
//!
//! A table's constant view reads its bytes from the list's scratch memory,
//! filled from title memory (`draw.rs` `table_constants`). A fill whose
//! source lies in the transient pool, the one reservation labelled GPU
//! execute-read (`crate::regions::in_execute_read`), is done when the
//! title closes the list (`HostList::close`, at the title's Close or at a
//! cut): the GPU never writes that memory, so no title copy, shader or
//! flight changes it and no step of a submission orders against it; its
//! pages are reused only once the GPU passed the submission that released
//! them; the title's upload functions write a range before they bind it;
//! and what the title hands its callers to write is written by the
//! recording context before it closes the list (the premise; the check
//! below counts it).

#[cfg(feature = "diagnostics")]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Since the last report: fills done at a close and their bytes, their
/// microseconds summed over threads, the closes that did any; fills left
/// to the submission with the source outside the transient pool, and the
/// bytes of those left; fills held for a
/// close that the submission did (no close came); the check's fills
/// compared, different and their bytes that differ.
#[cfg(feature = "diagnostics")]
static COUNTS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

#[cfg(feature = "diagnostics")]
mod at {
    pub(super) const DONE: usize = 0;
    pub(super) const DONE_BYTES: usize = 1;
    pub(super) const DONE_US: usize = 2;
    pub(super) const CLOSES: usize = 3;
    pub(super) const LEFT_ELSEWHERE: usize = 4;
    pub(super) const LEFT: usize = 5;
    pub(super) const LEFT_BYTES: usize = 6;
    pub(super) const UNCLOSED: usize = 7;
    pub(super) const COMPARED: usize = 8;
    pub(super) const DIFFERENT: usize = 9;
    pub(super) const DIFFERENT_BYTES: usize = 10;
}

#[cfg(feature = "diagnostics")]
fn add(i: usize, n: u64) {
    COUNTS[i].fetch_add(n, Relaxed);
}

/// A list's fills held for its close: (destination in its scratch memory,
/// source in title memory, bytes); with the check, the bytes each copied
/// and where they are kept.
#[derive(Default)]
pub(crate) struct AtClose {
    fills: Vec<(usize, usize, usize)>,
    #[cfg(feature = "diagnostics")]
    kept: Vec<u8>,
    /// (source, bytes, offset in `kept`).
    #[cfg(feature = "diagnostics")]
    copied: Vec<(usize, usize, usize)>,
}

impl AtClose {
    /// Whether a fill of `len` bytes from `src` (made by `from`) is held for
    /// the close, then held; else it stays a step of the submission.
    pub(crate) fn hold(&mut self, dst: usize, src: usize, len: usize, from: crate::host::StepFrom) -> bool {
        if from != crate::host::StepFrom::FillTable {
            return false;
        }
        if !crate::regions::in_execute_read(src, len) {
            #[cfg(feature = "diagnostics")]
            {
                add(at::LEFT_ELSEWHERE, 1);
                add(at::LEFT, 1);
                add(at::LEFT_BYTES, len as u64);
            }
            return false;
        }
        self.fills.push((dst, src, len));
        true
    }

    /// The held fills, done now on this thread: at the list's close, or
    /// (`closed` false) by the submission for a list that came to it
    /// without one.
    pub(crate) fn run(&mut self, closed: bool) {
        if self.fills.is_empty() {
            return;
        }
        let _zone = larp_tracy::zone!("list: fills of table constant views at the close");
        #[cfg(feature = "diagnostics")]
        {
            let started = std::time::Instant::now();
            for &(dst, src, len) in &self.fills {
                // Its source in place where views the runtime mapped show it
                // (`crate::safecopy::read`), as the step at submission reads it.
                let read = crate::safecopy::step();
                // With the check, the bytes are kept for [`Self::check`].
                let offset = self.kept.len();
                self.kept.resize(offset + len, 0);
                crate::host::copy_mapped(
                    self.kept[offset..].as_mut_ptr(),
                    src as *const u8,
                    len,
                    false,
                );
                // SAFETY: `dst` is `len` bytes of the list's scratch memory,
                // which it holds until its reset; `kept` is ours.
                unsafe {
                    std::ptr::copy_nonoverlapping(self.kept[offset..].as_ptr(), dst as *mut u8, len)
                };
                self.copied.push((src, len, offset));
                crate::safecopy::count_step(crate::host::StepFrom::FillTable, read.how(), len);
                drop(read);
                add(
                    if closed {
                        at::DONE_BYTES
                    } else {
                        at::LEFT_BYTES
                    },
                    len as u64,
                );
            }
            let n = self.fills.len() as u64;
            if closed {
                add(at::DONE, n);
                add(at::CLOSES, 1);
                add(at::DONE_US, started.elapsed().as_micros() as u64);
            } else {
                add(at::UNCLOSED, n);
                add(at::LEFT, n);
            }
        }
        #[cfg(not(feature = "diagnostics"))]
        {
            let _ = closed;
            // The region checks (taken buffers, committed heaps, the runtime's
            // remaps, its views) asked once of the span of all the sources,
            // instead of once per 256 B–4 KB fill: up to three global locks
            // per fill (COMMITTED, SPANS, VIEWS; OWNED only while a buffer is
            // taken). Unmeasured in game so far. A span they refuse pays them
            // once more per close, then every fill goes the per-fill way.
            let mut failed: Vec<usize> = Vec::new();
            let batched = if let Some((min_src, span)) = source_bounds(&self.fills) {
                if !crate::regions::touches_taken(min_src, span) {
                    if crate::regions::in_committed_heap(min_src, span) {
                        copy_in_place(&self.fills, &mut failed);
                        true
                    } else if let Some(_held) =
                        crate::watch::title_memory_reading_now(min_src, span)
                    {
                        if crate::titleviews::shown(min_src, span) {
                            copy_in_place(&self.fills, &mut failed);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                true
            };
            // `_held` (title_memory_reading_now) is dropped above before any
            // `copy_mapped` fallback, preserving watch.rs's non-reentrant rule.
            if !batched {
                for &(dst, src, len) in &self.fills {
                    crate::host::copy_mapped(dst as *mut u8, src as *const u8, len, false);
                }
            } else if !failed.is_empty() {
                for i in failed {
                    let (dst, src, len) = self.fills[i];
                    crate::host::copy_mapped(dst as *mut u8, src as *const u8, len, false);
                }
            }
        }
        self.fills.clear();
    }

    /// Diagnostics builds, at the list's submission: each fill's bytes, kept
    /// at the close, against its source now, which the fill at submission
    /// would copy.
    #[cfg(feature = "diagnostics")]
    pub(crate) fn check(&mut self) {
        if self.copied.is_empty() {
            return;
        }
        static SAID: AtomicU64 = AtomicU64::new(0);
        let mut now: Vec<u8> = Vec::new();
        for &(src, len, offset) in &self.copied {
            now.clear();
            now.resize(len, 0);
            // Read as the fill at submission reads it.
            let read = crate::safecopy::step();
            crate::host::copy_mapped(now.as_mut_ptr(), src as *const u8, len, false);
            drop(read);
            add(at::COMPARED, 1);
            let then = &self.kept[offset..offset + len];
            if then != now.as_slice() {
                let differ = then.iter().zip(&now).filter(|(a, b)| a != b).count();
                let first = then.iter().zip(&now).position(|(a, b)| a != b).unwrap_or(0);
                add(at::DIFFERENT, 1);
                add(at::DIFFERENT_BYTES, differ as u64);
                if SAID.fetch_add(1, Relaxed) < 16 {
                    tracing::warn!(
                        "fills of table constant views: one filled at its list's close differs from its source at \
                         submission: {src:#x}+{len:#x}, {differ} bytes, the first at +{first:#x} ({}) (the first 16)",
                        crate::regions::describe(crate::regions::base_of(src))
                    );
                }
            }
        }
        self.kept.clear();
        self.copied.clear();
    }

    /// Whether no fill is held.
    pub(crate) fn is_empty(&self) -> bool {
        self.fills.is_empty()
    }

    /// At the list's reset.
    pub(crate) fn reuse(&mut self) {
        use crate::host::Reuse;
        self.fills.reuse();
        #[cfg(feature = "diagnostics")]
        {
            self.kept.reuse();
            self.copied.reuse();
        }
    }
}

/// Diagnostics: the report's line, per frame.
#[cfg(feature = "diagnostics")]
pub(crate) fn line(frames: f64) {
    let c: Vec<f64> = COUNTS.iter().map(|c| c.swap(0, Relaxed) as f64).collect();
    let f = |i: usize| c[i] / frames;
    if f(at::DONE) + f(at::LEFT) == 0.0 {
        return;
    }
    let check = format!(
        "; check: {:.0} compared with their source at submission, {:.1} different ({:.0} bytes)",
        f(at::COMPARED),
        f(at::DIFFERENT),
        f(at::DIFFERENT_BYTES)
    );
    tracing::debug!(
        "  fills of table constant views per frame: {:.0} done at their list's close ({:.2} MB, {:.2} ms summed over the \
         recording threads, at {:.0} closes); {:.0} left to the submission ({:.2} MB): {:.0} with the source \
         outside the transient pool, {:.0} held for a close that did not come{check}",
        f(at::DONE),
        f(at::DONE_BYTES) / 1e6,
        f(at::DONE_US) / 1e3,
        f(at::CLOSES),
        f(at::LEFT),
        f(at::LEFT_BYTES) / 1e6,
        f(at::LEFT_ELSEWHERE),
        f(at::UNCLOSED),
    );
}

/// The fills `(dst, src, len)` copied in place
/// (`crate::safecopy::copy_known`), empty ones left out, once the batched
/// checks passed for the span of their sources; the indices of those whose
/// read faulted go to `failed`, for the per-fill way.
#[cfg_attr(feature = "diagnostics", allow(dead_code))]
fn copy_in_place(fills: &[(usize, usize, usize)], failed: &mut Vec<usize>) {
    for (i, &(dst, src, len)) in fills.iter().enumerate() {
        if len > 0 && !crate::safecopy::copy_known(src as *const u8, dst as *mut u8, len) {
            failed.push(i);
        }
    }
}

/// The span of title memory the sources of `fills` (`(dst, src, len)`)
/// lie in: its start and length, from the first byte of the lowest to the
/// end of the highest, empty fills left out. None when every fill is
/// empty. The batched checks at the close look at it once for all the
/// fills: a span that touches what they refuse (gaps included) sends every
/// fill the per-fill way, as before.
#[cfg_attr(feature = "diagnostics", allow(dead_code))]
fn source_bounds(fills: &[(usize, usize, usize)]) -> Option<(usize, usize)> {
    let mut min_src = usize::MAX;
    let mut max_end = 0usize;
    for &(_, src, len) in fills {
        if len > 0 {
            min_src = min_src.min(src);
            max_end = max_end.max(src.saturating_add(len));
        }
    }
    (max_end > min_src).then(|| (min_src, max_end - min_src))
}

#[cfg(test)]
mod source_bounds_tests {
    use super::source_bounds;

    #[test]
    fn the_span_runs_from_the_lowest_source_to_the_highest_end() {
        assert_eq!(source_bounds(&[]), None);
        assert_eq!(source_bounds(&[(1, 0x5000, 0), (2, 0x9000, 0)]), None);
        assert_eq!(source_bounds(&[(1, 0x5000, 0x100)]), Some((0x5000, 0x100)));
        // Out of order, with a gap and an empty fill outside the others.
        assert_eq!(
            source_bounds(&[
                (1, 0x8000, 0x40),
                (2, 0x5000, 0x100),
                (3, 0x1000, 0),
                (4, 0x6000, 0x1000)
            ]),
            Some((0x5000, 0x3040))
        );
        // A source at the top of memory does not wrap.
        assert_eq!(
            source_bounds(&[(1, usize::MAX - 4, 16)]),
            Some((usize::MAX - 4, 4))
        );
    }
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod copy_tests {
    use super::{AtClose, copy_in_place};

    /// A fill whose read in place faults is left for the per-fill way by
    /// its index; the others are copied, empty ones untouched.
    #[test]
    fn a_faulting_fill_is_left_for_the_per_fill_way() {
        use windows_sys::Win32::System::Memory::{
            MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        };
        // SAFETY: a fresh reservation of one page, never committed, so a
        // read of it faults; released below.
        let reserved =
            unsafe { VirtualAlloc(std::ptr::null(), 0x1000, MEM_RESERVE, PAGE_READWRITE) };
        assert!(!reserved.is_null());
        let a: Vec<u8> = (0..64u8).collect();
        let b: Vec<u8> = (100..132u8).collect();
        let mut da = vec![0u8; 64];
        let mut dfault = vec![0u8; 16];
        let mut dempty = vec![7u8; 4];
        let mut db = vec![0u8; 32];
        let fills = [
            (da.as_mut_ptr() as usize, a.as_ptr() as usize, 64),
            (dfault.as_mut_ptr() as usize, reserved as usize, 16),
            (dempty.as_mut_ptr() as usize, reserved as usize, 0),
            (db.as_mut_ptr() as usize, b.as_ptr() as usize, 32),
        ];
        let mut failed = Vec::new();
        copy_in_place(&fills, &mut failed);
        // SAFETY: the reservation above, no longer read.
        unsafe { VirtualFree(reserved, 0, MEM_RELEASE) };
        assert_eq!(failed, [1]);
        assert_eq!(da, a);
        assert_eq!(db, b);
        assert_eq!(dempty, [7u8; 4]);
    }

    /// Sources the batched checks refuse (ours, in no committed heap and
    /// no view of the runtime's): every fill is copied the per-fill way.
    #[test]
    fn a_span_the_checks_refuse_copies_each_fill_the_per_fill_way() {
        let a: Vec<u8> = (0..48u8).collect();
        let b: Vec<u8> = (200..=255u8).collect();
        let mut da = vec![0u8; a.len()];
        let mut db = vec![0u8; b.len()];
        let mut dempty = vec![9u8; 4];
        let mut at_close = AtClose {
            fills: vec![
                (da.as_mut_ptr() as usize, a.as_ptr() as usize, a.len()),
                (dempty.as_mut_ptr() as usize, a.as_ptr() as usize, 0),
                (db.as_mut_ptr() as usize, b.as_ptr() as usize, b.len()),
            ],
            ..Default::default()
        };
        at_close.run(true);
        assert!(at_close.is_empty());
        assert_eq!(da, a);
        assert_eq!(db, b);
        assert_eq!(dempty, [9u8; 4]);
    }
}
