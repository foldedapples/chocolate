//! pace-bench: how late the frame limiter's waits end under load.
//!
//! Reproduces `crates/larp-gpu/src/frame.rs`'s schedule (absolute ticks,
//! the catch-up rule; [`schedule`]) on one thread at normal priority, the
//! way the title's frame wait runs, and measures per wait strategy how late
//! each frame is released after its tick, while chosen background loads run
//! ([`load`]). See README.md.

#[cfg(not(windows))]
compile_error!("pace-bench measures Windows scheduling; build it on Windows.");

mod load;
mod schedule;
mod stats;
mod win;

use std::io::Write;
use std::time::{Duration, Instant};

use load::Loads;
use stats::Summary;
use win::Priority;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strategy {
    /// `std::thread::sleep`, as frame.rs waits.
    Sleep,
    /// Sleep to `margin` before the tick, then spin.
    Spin(u32),
    /// One reused high-resolution waitable timer.
    HiRes,
}

impl Strategy {
    fn name(self) -> String {
        match self {
            Strategy::Sleep => "sleep".into(),
            Strategy::Spin(ms) => format!("sleep+spin {ms}ms"),
            Strategy::HiRes => "hr-timer".into(),
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "sleep" => Some(Strategy::Sleep),
            "spin1" => Some(Strategy::Spin(1)),
            "spin2" => Some(Strategy::Spin(2)),
            "hrtimer" => Some(Strategy::HiRes),
            _ => None,
        }
    }
}

/// The mask of the first `n` physical cores, with their SMT siblings or
/// only the first logical processor of each.
fn restrict(cores: &[usize], n: usize, smt: bool) -> usize {
    cores
        .iter()
        .take(n)
        .map(|&m| if smt { m } else { m.isolate_lowest_one() })
        .fold(0, |a, b| a | b)
}

/// Frames for each (fps, strategy) cell: `--frames`, or an even share of
/// `--minutes` among the cells.
fn frames_per_cell(fps: u32, frames: usize, minutes: Option<f64>, cells: usize) -> usize {
    match minutes {
        Some(m) => ((m * 60.0 / cells.max(1) as f64) * f64::from(fps)).round() as usize,
        None => frames,
    }
}

struct Cell {
    lateness: Vec<i64>,
    cpu: Duration,
    cycles: u64,
    wall: Duration,
}

/// Runs `frames` frame waits at `fps` with `strategy` from a fresh clock
/// (as frame.rs restarts it on a change of cap), adding to `cell`.
fn run_segment(fps: u32, strategy: Strategy, frames: usize, timer: &win::HighResTimer, cell: &mut Cell) {
    let interval = schedule::interval_ns(fps);
    let first = 0u64;
    let mut last = 0u64;
    let (cpu0, cyc0) = win::thread_cpu();
    let start = Instant::now();
    for _ in 0..frames {
        let elapsed = start.elapsed().as_nanos();
        let (tick, wait) = schedule::blocking_wait(first, interval, elapsed, last);
        let due = start + Duration::from_nanos(schedule::due_ns(first, interval, tick) as u64);
        let wait = Duration::from_nanos(wait as u64);
        match strategy {
            // frame.rs sleeps even for a wait of zero (a yield).
            Strategy::Sleep => std::thread::sleep(wait),
            Strategy::HiRes => timer.sleep(wait),
            Strategy::Spin(ms) => {
                let margin = Duration::from_millis(u64::from(ms));
                if wait > margin {
                    std::thread::sleep(wait - margin);
                }
                while Instant::now() < due {
                    std::hint::spin_loop();
                }
            }
        }
        let now = Instant::now();
        last = last.max(tick);
        cell.lateness.push(if now >= due {
            (now - due).as_nanos() as i64
        } else {
            -((due - now).as_nanos() as i64)
        });
    }
    let wall = start.elapsed();
    let (cpu1, cyc1) = win::thread_cpu();
    cell.cpu += cpu1 - cpu0;
    cell.cycles += cyc1 - cyc0;
    cell.wall += wall;
}

struct Args {
    name: Option<String>,
    loads: Loads,
    cpu_arg: Option<String>,
    shader: Option<Option<usize>>,
    stream: Option<Option<usize>>,
    mem_mb: Option<Option<u64>>,
    cores: Option<usize>,
    smt: bool,
    fps: Vec<u32>,
    strategies: Vec<Strategy>,
    frames: usize,
    rounds: usize,
    minutes: Option<f64>,
    json: Option<String>,
    warmup: f64,
}

fn usage() -> ! {
    eprintln!(
        "usage: pace-bench [--name S] [--cpu N|logical|2x] [--cpu-priority normal|above]
                  [--shader [N]] [--audio] [--stream [N]] [--mem [MiB]]
                  [--cores N --smt on|off] [--fps 30,60,90,120]
                  [--strategies sleep,spin1,spin2,hrtimer] [--frames 3000]
                  [--rounds 3] [--minutes M] [--warmup S] [--json FILE]"
    );
    std::process::exit(2)
}

fn parse_args() -> Args {
    let mut a = Args {
        name: None,
        loads: Loads::default(),
        cpu_arg: None,
        shader: None,
        stream: None,
        mem_mb: None,
        cores: None,
        smt: false,
        fps: vec![30, 60, 90, 120],
        strategies: vec![Strategy::Sleep, Strategy::Spin(1), Strategy::Spin(2), Strategy::HiRes],
        frames: 3000,
        rounds: 3,
        minutes: None,
        json: None,
        warmup: 2.0,
    };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let value = |i: &mut usize| -> String {
        *i += 1;
        argv.get(*i).cloned().unwrap_or_else(|| usage())
    };
    // An optional number after a flag.
    let optional = |i: &mut usize, argv: &[String]| -> Option<String> {
        match argv.get(*i + 1) {
            Some(v) if !v.starts_with("--") => {
                *i += 1;
                Some(v.clone())
            }
            _ => None,
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--name" => a.name = Some(value(&mut i)),
            "--cpu" => a.cpu_arg = Some(value(&mut i)),
            "--cpu-priority" => {
                a.loads.cpu_priority = Some(match value(&mut i).as_str() {
                    "normal" => Priority::Normal,
                    "above" => Priority::AboveNormal,
                    _ => usage(),
                })
            }
            "--shader" => a.shader = Some(optional(&mut i, &argv).map(|v| v.parse().unwrap_or_else(|_| usage()))),
            "--audio" => a.loads.audio = true,
            "--stream" => a.stream = Some(optional(&mut i, &argv).map(|v| v.parse().unwrap_or_else(|_| usage()))),
            "--mem" => a.mem_mb = Some(optional(&mut i, &argv).map(|v| v.parse().unwrap_or_else(|_| usage()))),
            "--cores" => a.cores = Some(value(&mut i).parse().unwrap_or_else(|_| usage())),
            "--smt" => {
                a.smt = match value(&mut i).as_str() {
                    "on" => true,
                    "off" => false,
                    _ => usage(),
                }
            }
            "--fps" => a.fps = value(&mut i).split(',').map(|s| s.trim().parse().unwrap_or_else(|_| usage())).collect(),
            "--strategies" => {
                a.strategies = value(&mut i).split(',').map(|s| Strategy::parse(s).unwrap_or_else(|| usage())).collect()
            }
            "--frames" => a.frames = value(&mut i).parse().unwrap_or_else(|_| usage()),
            "--rounds" => a.rounds = value(&mut i).parse::<usize>().unwrap_or_else(|_| usage()).max(1),
            "--minutes" => a.minutes = Some(value(&mut i).parse().unwrap_or_else(|_| usage())),
            "--warmup" => a.warmup = value(&mut i).parse().unwrap_or_else(|_| usage()),
            "--json" => a.json = Some(value(&mut i)),
            _ => usage(),
        }
        i += 1;
    }
    a
}

fn ms(ns: i64) -> f64 {
    ns as f64 / 1e6
}

fn main() {
    let mut a = parse_args();
    let system_logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    let cores = win::core_masks();
    let (total, avail) = win::memory();
    let ram_gib = (total > 0).then_some(total >> 30);

    // Affinity (this process only).
    let mut affinity = win::process_affinity();
    if let Some(n) = a.cores {
        let mask = restrict(&cores, n, a.smt);
        if mask == 0 || !win::set_process_affinity(mask) {
            eprintln!("could not restrict to {n} cores");
            std::process::exit(1);
        }
        affinity = win::process_affinity();
    }
    let logical = affinity.count_ones() as usize;

    a.loads.cpu = match a.cpu_arg.as_deref() {
        None => 0,
        Some("logical") => system_logical,
        Some("2x") => 2 * system_logical,
        Some(n) => n.parse().unwrap_or_else(|_| usage()),
    };
    a.loads.shader = a.shader.map_or(0, |n| n.unwrap_or_else(|| load::pipeline_workers_for(logical, ram_gib)));
    a.loads.stream = a.stream.map_or(0, |n| n.unwrap_or_else(|| load::dstorage_workers_for(ram_gib, logical)));
    a.loads.mem_bytes = a.mem_mb.map_or(0, |mb| match mb {
        Some(mb) => mb << 20,
        None => (avail / 2).min(16 << 30),
    });

    let mut desc = Vec::new();
    if a.loads.cpu > 0 {
        let p = match a.loads.cpu_priority.unwrap_or(Priority::Normal) {
            Priority::AboveNormal => "above",
            _ => "normal",
        };
        desc.push(format!("cpu {}@{p}", a.loads.cpu));
    }
    if a.loads.shader > 0 {
        desc.push(format!("shader {}", a.loads.shader));
    }
    if a.loads.audio {
        desc.push("opus".into());
    }
    if a.loads.stream > 0 {
        desc.push(format!("inflate {}+read", a.loads.stream));
    }
    if a.loads.mem_bytes > 0 {
        desc.push(format!("mem {} MiB", a.loads.mem_bytes >> 20));
    }
    if let Some(n) = a.cores {
        desc.push(format!("{n}c/{}t", logical));
    }
    let loads_desc = if desc.is_empty() { "idle".to_string() } else { desc.join(", ") };
    let scenario = a.name.clone().unwrap_or_else(|| loads_desc.clone());

    let tsc = win::tsc_hz(Duration::from_millis(200));
    eprintln!(
        "pace-bench: {} | {} cores / {} logical, {} GiB RAM ({} GiB free) | affinity {:#x} ({} logical) | TSC {:.0} MHz",
        std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default(),
        cores.len(),
        system_logical,
        total >> 30,
        avail >> 30,
        affinity,
        logical,
        tsc / 1e6
    );
    eprintln!("scenario: {scenario} [{loads_desc}]");

    let running = load::start(&a.loads);
    std::thread::sleep(Duration::from_secs_f64(a.warmup));

    let timer = win::HighResTimer::new().expect("high-resolution waitable timer (Windows 10 1803+)");
    let cells_n = a.fps.len() * a.strategies.len();
    let mut rows = Vec::new();
    for &fps in &a.fps {
        let frames = frames_per_cell(fps, a.frames, a.minutes, cells_n);
        let per_round = frames.div_ceil(a.rounds);
        let mut cells: Vec<Cell> = a
            .strategies
            .iter()
            .map(|_| Cell { lateness: Vec::with_capacity(frames), cpu: Duration::ZERO, cycles: 0, wall: Duration::ZERO })
            .collect();
        // Strategies alternate in rounds (order rotated), to cancel drift.
        for round in 0..a.rounds {
            for k in 0..a.strategies.len() {
                let s = (k + round) % a.strategies.len();
                let left = frames - cells[s].lateness.len().min(frames);
                run_segment(fps, a.strategies[s], per_round.min(left), &timer, &mut cells[s]);
            }
        }
        for (s, cell) in a.strategies.iter().zip(&cells) {
            let sum = stats::summarize(&cell.lateness, schedule::interval_ns(fps) as i64);
            let n = sum.frames.max(1) as f64;
            let cpu_ms = cell.cpu.as_secs_f64() * 1e3 / n;
            let cyc_ms = cell.cycles as f64 / tsc * 1e3 / n;
            let pct = cell.cycles as f64 / tsc / cell.wall.as_secs_f64().max(1e-9) * 100.0;
            eprintln!("  {fps} fps {:<16} p99 {:.3} ms, max {:.3} ms, missed {}", s.name(), ms(sum.p99), ms(sum.max), sum.missed);
            rows.push((*s, fps, sum, cpu_ms, cyc_ms, pct));
        }
    }
    drop(running);

    println!(
        "| scenario | strategy | fps | frames | p50 ms | p95 ms | p99 ms | p99.9 ms | max ms | missed | >1 ms | >2 ms | CPU ms/frame (thread times) | CPU ms/frame (cycles) | CPU % |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (s, fps, m, cpu_ms, cyc_ms, pct) in &rows {
        let Summary { frames, p50, p95, p99, p999, max, missed, over_1ms, over_2ms } = *m;
        println!(
            "| {scenario} | {} | {fps} | {frames} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {missed} | {over_1ms} | {over_2ms} | {cpu_ms:.3} | {cyc_ms:.3} | {pct:.1} |",
            s.name(),
            ms(p50),
            ms(p95),
            ms(p99),
            ms(p999),
            ms(max)
        );
    }
    let mut json = String::new();
    for (s, fps, m, cpu_ms, cyc_ms, pct) in &rows {
        json += &format!(
            "{{\"scenario\":{:?},\"loads\":{:?},\"affinity\":\"{:#x}\",\"strategy\":{:?},\"fps\":{fps},\"frames\":{},\"p50_ms\":{:.4},\"p95_ms\":{:.4},\"p99_ms\":{:.4},\"p999_ms\":{:.4},\"max_ms\":{:.4},\"missed\":{},\"over_1ms\":{},\"over_2ms\":{},\"cpu_ms_per_frame\":{cpu_ms:.4},\"cycle_ms_per_frame\":{cyc_ms:.4},\"cpu_pct\":{pct:.2}}}\n",
            scenario,
            loads_desc,
            affinity,
            s.name(),
            m.frames,
            ms(m.p50),
            ms(m.p95),
            ms(m.p99),
            ms(m.p999),
            ms(m.max),
            m.missed,
            m.over_1ms,
            m.over_2ms
        );
    }
    match &a.json {
        Some(path) => {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("json file");
            f.write_all(json.as_bytes()).expect("json write");
        }
        None => print!("{json}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affinity_takes_the_first_cores_with_or_without_siblings() {
        // Six cores, two logical processors each (0+1, 2+3, ...).
        let cores: Vec<usize> = (0..6).map(|c| 0b11 << (2 * c)).collect();
        assert_eq!(restrict(&cores, 4, true), 0xff);
        assert_eq!(restrict(&cores, 4, false), 0b0101_0101);
        assert_eq!(restrict(&cores, 6, true), 0xfff);
        assert_eq!(restrict(&cores, 6, false).count_ones(), 6);
        // More than there are: all of them.
        assert_eq!(restrict(&cores, 8, true), 0xfff);
    }

    #[test]
    fn minutes_share_out_evenly() {
        assert_eq!(frames_per_cell(60, 3000, None, 8), 3000);
        // 30 minutes over 2 fps x 4 strategies: 225 s a cell.
        assert_eq!(frames_per_cell(60, 3000, Some(30.0), 8), 13_500);
        assert_eq!(frames_per_cell(120, 3000, Some(30.0), 8), 27_000);
    }

    #[test]
    fn strategy_names_parse() {
        assert_eq!(Strategy::parse("spin2"), Some(Strategy::Spin(2)));
        assert_eq!(Strategy::parse("hrtimer"), Some(Strategy::HiRes));
        assert_eq!(Strategy::parse("busy"), None);
    }
}
