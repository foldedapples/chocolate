//! How late does a frame cap wake? `crates/larp-gpu/src/frame.rs` `wait`
//! sleeps to an absolute tick with `std::thread::sleep`; VODKA v0.5.1
//! (skuza-oss/vodka@f57e5a4, its `sleep_then_spin` from MiniXS #482) sleeps
//! to 1.5 ms before the tick and spins the rest. This runs both against the
//! same absolute ticks, with `timeBeginPeriod(1)` as the runner sets it, and
//! reports lateness percentiles and the waiting thread's CPU time per frame.
//!
//! `pacing-bench [frames-per-run]`; load threads spin at NORMAL priority.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Media::timeBeginPeriod;
use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

const SPIN_MARGIN: Duration = Duration::from_micros(1500);
/// Work the "title" does each frame before it waits.
const WORK: Duration = Duration::from_millis(6);

#[derive(Clone, Copy)]
enum Mode {
    Sleep,
    SleepSpin,
}

fn thread_cpu() -> Duration {
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut a, mut b, mut k, mut u) = (z, z, z, z);
    // SAFETY: the current thread's pseudo-handle and four out-params.
    unsafe { GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u) };
    let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    Duration::from_nanos((t(k) + t(u)) * 100)
}

fn busy(d: Duration) {
    let end = Instant::now() + d;
    while Instant::now() < end {
        std::hint::spin_loop();
    }
}

fn wait_until(deadline: Instant, mode: Mode) {
    let now = Instant::now();
    if deadline <= now {
        return;
    }
    let wait = deadline - now;
    match mode {
        Mode::Sleep => std::thread::sleep(wait),
        Mode::SleepSpin => {
            if wait > SPIN_MARGIN {
                std::thread::sleep(wait - SPIN_MARGIN);
            }
            while Instant::now() < deadline {
                std::hint::spin_loop();
            }
        }
    }
}

struct Run {
    late_us: Vec<f64>,
    frame_ms: Vec<f64>,
    cpu_per_frame_ms: f64,
}

fn run(fps: u32, mode: Mode, frames: usize) -> Run {
    let interval = Duration::from_secs_f64(1.0 / f64::from(fps));
    let start = Instant::now();
    let (mut late_us, mut frame_ms) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let cpu0 = thread_cpu();
    let mut last = start;
    for k in 1..=frames as u32 {
        busy(WORK);
        let deadline = start + interval * k;
        wait_until(deadline, mode);
        let now = Instant::now();
        late_us.push(now.saturating_duration_since(deadline).as_secs_f64() * 1e6);
        frame_ms.push((now - last).as_secs_f64() * 1e3);
        last = now;
    }
    let cpu = thread_cpu() - cpu0;
    Run { late_us, frame_ms, cpu_per_frame_ms: (cpu.saturating_sub(WORK * frames as u32)).as_secs_f64() * 1e3 / frames as f64 }
}

fn pct(v: &[f64], p: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * p).round() as usize]
}

fn main() {
    let frames: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(240);
    // SAFETY: plain call; the runner sets the same (larp-hle runtime.rs).
    unsafe { timeBeginPeriod(1) };
    let cpus = std::thread::available_parallelism().map_or(4, |n| n.get());
    println!("{cpus} logical CPUs, {frames} frames per run, {} ms of work per frame, timeBeginPeriod(1)", WORK.as_millis());
    println!("load   fps  wait        late p50 / p99 / max (us)   frame p99 (ms)  target  wait CPU/frame (ms)");
    for (label, threads) in [("none", 0), ("half", cpus / 2), ("full", cpus)] {
        let stop = Arc::new(AtomicBool::new(false));
        let load: Vec<_> = (0..threads)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        busy(Duration::from_millis(1));
                    }
                })
            })
            .collect();
        for fps in [30, 40, 60] {
            for (name, mode) in [("sleep", Mode::Sleep), ("sleep+spin", Mode::SleepSpin)] {
                let r = run(fps, mode, frames);
                println!(
                    "{label:<6} {fps:>3}  {name:<10}  {:>7.0} / {:>6.0} / {:>6.0}         {:>6.2}        {:>6.2}  {:>6.2}",
                    pct(&r.late_us, 0.5),
                    pct(&r.late_us, 0.99),
                    pct(&r.late_us, 1.0),
                    pct(&r.frame_ms, 0.99),
                    1000.0 / f64::from(fps),
                    r.cpu_per_frame_ms,
                );
            }
        }
        stop.store(true, Ordering::Relaxed);
        for t in load {
            let _ = t.join();
        }
    }
}
