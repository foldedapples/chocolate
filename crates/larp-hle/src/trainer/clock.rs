//! Game speed: the title's clocks run at a rate the menu sets.
//!
//! The title reads time through the host's clock functions, which it
//! imports (`QueryPerformanceCounter`, `GetTickCount64`, the interrupt-time
//! queries, `timeGetTime`); [`module`] answers those imports. Until the
//! speed is first changed each one is the host's function behind one load
//! of a flag. After, each clock is a line through the point where the last
//! change was made: the time it gave then, plus the host time since times
//! the rate. A change of the rate starts a new line at the time each clock
//! gives at that moment, so no clock ever goes back.
//!
//! What it cannot reach: time the title reads without calling (the
//! processor's time-stamp counter, `rdtsc`, or the shared user page), and
//! waits, which stay in real time (a `Sleep(10)` sleeps 10 ms). Which of
//! these the game uses is not known without it; the menu says what it did.
//! Our own code never calls these functions through the title's imports,
//! so the layer's pacing, its panels and its logs keep real time.

#![allow(non_snake_case)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering, fence};

use windows_sys::core::BOOL;

use crate::{HleModule, hle_export};

/// The slowest and the fastest the menu offers.
pub const SLOWEST: f64 = 0.1;
pub const FASTEST: f64 = 4.0;

/// The clocks, each a base of its own.
#[derive(Debug, Clone, Copy)]
enum Clock {
    /// `QueryPerformanceCounter`'s ticks.
    Counter = 0,
    /// `GetTickCount64`'s milliseconds (and `GetTickCount`'s, its low half).
    Ticks = 1,
    /// `QueryInterruptTime(Precise)`'s 100 ns units.
    Interrupt = 2,
    /// `QueryUnbiasedInterruptTime(Precise)`'s.
    Unbiased = 3,
    /// `timeGetTime`'s milliseconds.
    Media = 4,
}

const CLOCKS: usize = 5;

/// Where a clock's line goes through: the host's time and ours at the last
/// change.
struct Anchor {
    real: AtomicU64,
    scaled: AtomicU64,
}

/// Changed since the start: the clocks are lines (else the host's).
static SCALED: AtomicBool = AtomicBool::new(false);
/// Odd while a change is being written.
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
/// The rate, as f64 bits.
static RATE: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000);
static ANCHORS: [Anchor; CLOCKS] = [const { Anchor { real: AtomicU64::new(0), scaled: AtomicU64::new(0) } }; CLOCKS];
/// One change at a time.
static CHANGING: Mutex<()> = Mutex::new(());

/// Our time on a line through (`real_at`, `scaled_at`) at `rate`, for the
/// host's `real`. A `real` before the line's start (read by a thread just
/// before a change) is the start: never before a time already given.
pub(crate) fn on_line(real: u64, real_at: u64, scaled_at: u64, rate: f64) -> u64 {
    let since = real.saturating_sub(real_at);
    scaled_at.saturating_add((since as f64 * rate) as u64)
}

/// The host's time of `clock`.
fn host(clock: Clock) -> u64 {
    // SAFETY (each): writes the time to a local.
    unsafe {
        match clock {
            Clock::Counter => {
                let mut v = 0i64;
                windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut v);
                v as u64
            }
            Clock::Ticks => windows_sys::Win32::System::SystemInformation::GetTickCount64(),
            Clock::Interrupt => {
                let mut v = 0;
                windows_sys::Win32::System::WindowsProgramming::QueryInterruptTimePrecise(&mut v);
                v
            }
            Clock::Unbiased => {
                let mut v = 0;
                windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTimePrecise(&mut v);
                v
            }
            Clock::Media => u64::from(windows_sys::Win32::Media::timeGetTime()),
        }
    }
}

/// Our time for the host's `real` of `clock`.
fn ours(clock: Clock, real: u64) -> u64 {
    if !SCALED.load(Ordering::Acquire) {
        return real;
    }
    let anchor = &ANCHORS[clock as usize];
    loop {
        let before = SEQUENCE.load(Ordering::Acquire);
        if before & 1 != 0 {
            std::hint::spin_loop();
            continue;
        }
        let (real_at, scaled_at) = (anchor.real.load(Ordering::Relaxed), anchor.scaled.load(Ordering::Relaxed));
        let rate = f64::from_bits(RATE.load(Ordering::Relaxed));
        fence(Ordering::Acquire);
        if SEQUENCE.load(Ordering::Relaxed) == before {
            return on_line(real, real_at, scaled_at, rate);
        }
    }
}

/// The rate the clocks run at.
pub fn speed() -> f64 {
    f64::from_bits(RATE.load(Ordering::Acquire))
}

/// Sets the rate (clamped to [`SLOWEST`]..=[`FASTEST`]) from now on.
pub fn set_speed(rate: f64) {
    let rate = if rate.is_finite() { rate.clamp(SLOWEST, FASTEST) } else { 1.0 };
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    if rate == speed() && SCALED.load(Ordering::Acquire) {
        return;
    }
    // Each clock's time now, on the line before the change.
    let clocks = [Clock::Counter, Clock::Ticks, Clock::Interrupt, Clock::Unbiased, Clock::Media];
    let now: Vec<(u64, u64)> = clocks
        .iter()
        .map(|&c| {
            let real = host(c);
            (real, ours(c, real))
        })
        .collect();
    SEQUENCE.fetch_add(1, Ordering::Relaxed);
    fence(Ordering::Release);
    for (anchor, (real, scaled)) in ANCHORS.iter().zip(now) {
        anchor.real.store(real, Ordering::Relaxed);
        anchor.scaled.store(scaled, Ordering::Relaxed);
    }
    RATE.store(rate.to_bits(), Ordering::Relaxed);
    SEQUENCE.fetch_add(1, Ordering::Release);
    SCALED.store(true, Ordering::Release);
    println!("menu           game speed {rate:.2}x (the title's clocks; its waits stay in real time)");
}

/// Whether the title has called one of our clocks since the start: the
/// menu tells a speed the title ignores from one it reads.
static CALLED: AtomicBool = AtomicBool::new(false);

pub fn called() -> bool {
    CALLED.load(Ordering::Relaxed)
}

fn note_call() {
    if !CALLED.load(Ordering::Relaxed) {
        CALLED.store(true, Ordering::Relaxed);
    }
}

extern "system" fn QueryPerformanceCounter(out: *mut i64) -> BOOL {
    note_call();
    if out.is_null() {
        return 0;
    }
    let v = ours(Clock::Counter, host(Clock::Counter));
    // SAFETY: the title's out pointer, as the host's function takes it.
    unsafe { out.write_unaligned(v as i64) };
    1
}

extern "system" fn GetTickCount64() -> u64 {
    note_call();
    ours(Clock::Ticks, host(Clock::Ticks))
}

extern "system" fn GetTickCount() -> u32 {
    GetTickCount64() as u32
}

extern "system" fn QueryInterruptTime(out: *mut u64) {
    note_call();
    if !out.is_null() {
        // SAFETY: as above.
        unsafe { out.write_unaligned(ours(Clock::Interrupt, host(Clock::Interrupt))) };
    }
}

extern "system" fn QueryInterruptTimePrecise(out: *mut u64) {
    QueryInterruptTime(out);
}

extern "system" fn QueryUnbiasedInterruptTime(out: *mut u64) -> BOOL {
    note_call();
    if out.is_null() {
        return 0;
    }
    // SAFETY: as above.
    unsafe { out.write_unaligned(ours(Clock::Unbiased, host(Clock::Unbiased))) };
    1
}

extern "system" fn QueryUnbiasedInterruptTimePrecise(out: *mut u64) {
    QueryUnbiasedInterruptTime(out);
}

extern "system" fn timeGetTime() -> u32 {
    note_call();
    ours(Clock::Media, host(Clock::Media)) as u32
}

/// The clock imports.
pub(crate) fn module() -> HleModule {
    HleModule {
        name: "clock",
        dlls: &[
            "kernel32.dll",
            "kernelbase.dll",
            "api-ms-win-core-profile-*",
            "api-ms-win-core-sysinfo-*",
            "api-ms-win-core-realtime-*",
            "winmm.dll",
        ],
        exports: vec![
            hle_export!(QueryPerformanceCounter),
            hle_export!(GetTickCount64),
            hle_export!(GetTickCount),
            hle_export!(QueryInterruptTime),
            hle_export!(QueryInterruptTimePrecise),
            hle_export!(QueryUnbiasedInterruptTime),
            hle_export!(QueryUnbiasedInterruptTimePrecise),
            hle_export!(timeGetTime),
        ],
    }
}

/// Held by the tests that change the rate, one at a time.
#[cfg(test)]
pub(crate) static TEST_RATE: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(on_line(100, 100, 5000, 2.0), 5000);
        assert_eq!(on_line(110, 100, 5000, 2.0), 5020);
        assert_eq!(on_line(110, 100, 5000, 0.5), 5005);
        // Read before the change: the line's start, never earlier.
        assert_eq!(on_line(90, 100, 5000, 2.0), 5000);
        assert_eq!(on_line(u64::MAX, 0, u64::MAX - 1, 4.0), u64::MAX);
    }

    /// The one test that changes the process's rate: the clocks go forward
    /// through changes, at about the rate set.
    #[test]
    fn speed_changes_keep_clocks_going_forward() {
        let _one = TEST_RATE.lock().unwrap_or_else(|e| e.into_inner());
        let mut last = [0u64; CLOCKS];
        let mut check = |label: &str| {
            let mut v = 0i64;
            QueryPerformanceCounter(&mut v);
            let mut i = 0u64;
            QueryInterruptTime(&mut i);
            let mut u = 0u64;
            QueryUnbiasedInterruptTime(&mut u);
            let now = [v as u64, GetTickCount64(), i, u, u64::from(timeGetTime())];
            for (n, (&a, b)) in now.iter().zip(last.iter_mut()).enumerate() {
                assert!(a >= *b, "{label}: clock {n} went back: {a} < {b}");
                *b = a;
            }
        };
        check("start");
        set_speed(2.0);
        check("2x");
        let (mut a, mut b) = (0i64, 0i64);
        let mut f = 0i64;
        // SAFETY: writes to a local.
        unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut f) };
        let real0 = host(Clock::Counter);
        QueryPerformanceCounter(&mut a);
        std::thread::sleep(std::time::Duration::from_millis(60));
        QueryPerformanceCounter(&mut b);
        let real = (host(Clock::Counter) - real0) as f64;
        let ratio = (b - a) as f64 / real;
        assert!((1.7..=2.1).contains(&ratio), "2x ran at {ratio} (frequency {f})");
        set_speed(0.25);
        check("0.25x");
        set_speed(100.0);
        assert_eq!(speed(), FASTEST);
        check("clamped");
        set_speed(f64::NAN);
        assert_eq!(speed(), 1.0);
        check("back to 1x");
    }
}
