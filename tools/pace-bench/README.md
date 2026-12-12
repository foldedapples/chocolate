# pace-bench: frame-limiter lateness under load

A standalone benchmark of the frame limiter's waits
(`crates/larp-gpu/src/frame.rs`, `wait`). It does not change the limiter;
it measures how late a frame is released after its tick while chosen
background loads run, for several wait strategies.

## What it reproduces

`src/schedule.rs` is `frame.rs`'s tick arithmetic as pure functions:
absolute ticks (`start + n * interval`), the next tick after now and after
the last one a wait ended on, and the catch-up rule (a blocking wait for a
tick that has already passed ends at once, on that tick). The real
`frame::wait` cannot be called from here: it takes the device's state and
calls into `host`, which brings up D3D12. A change to `next_tick` or `wait`
there needs the same change here; the unit tests are the cases frame.rs
relies on.

One thread at normal priority runs the waits back to back (no frame work
between them), with a fresh clock per segment, as frame.rs restarts its
clock on a change of cap. Per frame it records lateness = release time
minus the tick's due time.

## Strategies

| name | wait |
|---|---|
| `sleep` | `std::thread::sleep(wait)`, as frame.rs (also for a wait of zero) |
| `sleep+spin 1ms` | sleep until 1 ms before the tick, then spin on `Instant::now()` |
| `sleep+spin 2ms` | the same with 2 ms |
| `hr-timer` | one reused `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` timer |

Rust's `std::thread::sleep` on Windows 10 1803+ already waits on a
high-resolution waitable timer (made per call), so `hr-timer` differs from
`sleep` only in reusing the handle. No `timeBeginPeriod` call is made.

## Measurements (per scenario x strategy x FPS)

- lateness p50 / p95 / p99 / p99.9 / max (nearest-rank percentiles)
- missed: frames released after the next tick (lateness > interval)
- frames later than 1 ms and 2 ms
- limiter-thread CPU per frame, from `GetThreadTimes` (kernel + user; coarse,
  it is charged in clock ticks) and from `QueryThreadCycleTime` / TSC rate
- CPU %: the limiter thread's cycles over wall time

Strategies alternate in rounds (`--rounds`, order rotated each round) so a
change in the machine's load during a run falls on all of them.

## Scenarios (combinable flags)

| flag | load |
|---|---|
| (none) | idle baseline |
| `--cpu logical` / `--cpu 2x` / `--cpu N` | N busy threads (integer work) |
| `--cpu-priority above` | the busy threads at ABOVE_NORMAL (worst case) |
| `--shader [N]` | pipeline-compile stand-ins: N = larp's `default_workers_for(logical, RAM GiB)` (`crates/larp-gpu/src/pipeline/make.rs`), BELOW_NORMAL as larp's workers run outside a raise; each allocates 4 buffers of 256 KiB to 8 MiB, fills, partly sorts and hashes them, frees them, over and over |
| `--audio` | one thread decoding 20 ms stereo Opus packets flat out with `opus-pure` 0.2.4 (larp-hle's decoder and version), at normal priority (larp decodes Opus on the title's calling thread). Flat out is more than a game's real-time decode |
| `--stream [N]` | N = larp's `dstorage_workers_for` threads at BELOW_NORMAL inflating an 8 MiB synthetic zlib stream with `zlib-rs` 0.6.8 (the workspace's) flat out, plus one thread reading a 256 MiB temp file in 1 MiB chunks over and over (the file is deleted at exit; after the first pass it is served from the OS cache) |
| `--mem [MiB]` | allocate and touch (default 50% of free RAM, at most 16 GiB), then keep writing one byte per page |
| `--cores N --smt on\|off` | restrict this process's affinity (`SetProcessAffinityMask`) to the first N physical cores, with or without their SMT siblings. Worker counts for `--shader` / `--stream` then use the restricted logical count, as on a PC with that many |
| `--minutes M` | share M minutes evenly among the (FPS x strategy) cells instead of `--frames` |

Everything is process-local; no system setting is changed and nothing needs
admin.

## Running

```sh
cargo build --release --locked --manifest-path tools/pace-bench/Cargo.toml
B=tools/pace-bench/target/release/pace-bench.exe
$B                                            # idle, 30/60/90/120 FPS
$B --cpu logical --fps 60,120 --json out.jsonl
$B --cores 4 --smt off --shader --audio --stream --fps 60,120
$B --cpu logical --shader --audio --stream --mem --fps 60,120 --minutes 30   # a 30-minute run
```

The markdown table goes to stdout, JSON lines (one per row) to `--json FILE`
(appended) or after the table. Close builds and other heavy programs first:
the loads are the point, and anything else running is an unmeasured one.

Tests (schedule arithmetic, percentiles and miss counts, affinity masks,
worker-count formulas):

```sh
cargo test --locked --manifest-path tools/pace-bench/Cargo.toml
```

## Results

Measured 2026-12-11 on a Ryzen 5 5600X (6 cores / 12 threads, 32 GB RAM,
31 GiB reported), Windows 11 Pro build 10.0.26300, at commit `6b6072cb`
(main), release build. 60 and 120 FPS, 3000 frames per cell, 3 rounds with
the strategy order rotated. Before each scenario the runner waited until no
`cargo`/`rustc`/`link` process ran, and polled for them every 3 s during the
run (the poll itself is a small extra load); a scenario during which one
appeared is marked contaminated. Browsers and other desktop programs were
open as usual.

### Idle baseline (clean)

| scenario | strategy | fps | frames | p50 ms | p95 ms | p99 ms | p99.9 ms | max ms | missed | >1 ms | >2 ms | CPU ms/frame (thread times) | CPU ms/frame (cycles) | CPU % |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| idle | sleep | 60 | 3000 | 0.183 | 0.502 | 0.540 | 0.716 | 1.764 | 0 | 2 | 0 | 0.010 | 0.012 | 0.1 |
| idle | sleep+spin 1ms | 60 | 3000 | 0.000 | 0.000 | 0.036 | 0.173 | 3.448 | 0 | 1 | 1 | 0.240 | 0.791 | 4.7 |
| idle | sleep+spin 2ms | 60 | 3000 | 0.000 | 0.000 | 0.000 | 0.013 | 0.014 | 0 | 0 | 0 | 1.661 | 1.815 | 10.9 |
| idle | hr-timer | 60 | 3000 | 0.147 | 0.496 | 0.541 | 0.713 | 0.985 | 0 | 0 | 0 | 0.083 | 0.007 | 0.0 |
| idle | sleep | 120 | 3000 | 0.165 | 0.501 | 0.574 | 0.722 | 0.757 | 0 | 0 | 0 | 0.005 | 0.011 | 0.1 |
| idle | sleep+spin 1ms | 120 | 3000 | 0.000 | 0.000 | 0.000 | 0.004 | 0.157 | 0 | 0 | 0 | 1.026 | 0.798 | 9.6 |
| idle | sleep+spin 2ms | 120 | 3000 | 0.000 | 0.000 | 0.000 | 0.010 | 0.017 | 0 | 0 | 0 | 2.057 | 1.783 | 21.4 |
| idle | hr-timer | 120 | 3000 | 0.136 | 0.479 | 0.511 | 0.529 | 0.740 | 0 | 0 | 0 | 0.005 | 0.007 | 0.1 |

### CPU contention, 12 busy threads at normal priority (contaminated)

A build from another program started at an unknown point during this run, so
the load was 12 busy threads plus that build for part of it. Kept as
indicative only; it needs a clean rerun.

| scenario | strategy | fps | frames | p50 ms | p95 ms | p99 ms | p99.9 ms | max ms | missed | >1 ms | >2 ms | CPU ms/frame (thread times) | CPU ms/frame (cycles) | CPU % |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| cpu 12@normal (contaminated) | sleep | 60 | 3000 | 1.938 | 20.791 | 35.867 | 65.392 | 96.988 | 228 | 2255 | 1463 | 0.016 | 0.013 | 0.1 |
| cpu 12@normal (contaminated) | sleep+spin 1ms | 60 | 3000 | 3.540 | 22.021 | 29.777 | 41.672 | 82.557 | 363 | 2080 | 1793 | 0.089 | 0.064 | 0.4 |
| cpu 12@normal (contaminated) | sleep+spin 2ms | 60 | 3000 | 0.790 | 19.096 | 26.931 | 41.507 | 52.089 | 214 | 1438 | 1231 | 0.401 | 0.429 | 2.6 |
| cpu 12@normal (contaminated) | hr-timer | 60 | 3000 | 2.753 | 20.011 | 34.870 | 59.225 | 67.347 | 210 | 2310 | 1756 | 0.016 | 0.008 | 0.0 |
| cpu 12@normal (contaminated) | sleep | 120 | 3000 | 1.972 | 25.780 | 36.627 | 53.727 | 110.416 | 721 | 2191 | 1487 | 0.005 | 0.010 | 0.1 |
| cpu 12@normal (contaminated) | sleep+spin 1ms | 120 | 3000 | 0.842 | 18.159 | 28.223 | 48.781 | 80.932 | 351 | 1430 | 1090 | 0.146 | 0.130 | 1.4 |
| cpu 12@normal (contaminated) | sleep+spin 2ms | 120 | 3000 | 1.464 | 19.472 | 27.518 | 37.902 | 49.756 | 564 | 1630 | 1351 | 0.443 | 0.336 | 3.7 |
| cpu 12@normal (contaminated) | hr-timer | 120 | 3000 | 1.606 | 17.258 | 26.702 | 32.245 | 40.469 | 391 | 2011 | 1258 | 0.010 | 0.007 | 0.1 |

### Not run

Planned and not run (no numbers exist for them; none are estimated):
CPU contention clean rerun (`--cpu logical`), `--cpu 2x`, `--cpu logical
--cpu-priority above`, `--shader`, `--audio --stream`, `--cores 4 --smt on`
and `--cores 4 --smt off` with shader+audio+stream, `--cores 6 --smt off` with
shader+audio+stream, `--mem`, the "everything" mix (`--cpu logical --shader
--audio --stream --mem`), 30 and 90 FPS under load, and a 30-minute run.

### Conclusion (from these numbers only)

- Idle: `sleep` (frame.rs's wait) released frames at p99 0.540 ms (60 FPS) and
  0.574 ms (120 FPS), with 0 missed deadlines in 6000 frames; 2 frames were
  over 1 ms at 60 FPS (max 1.764 ms), none at 120 FPS. `hr-timer` matched
  `sleep` (p99 0.541 / 0.511 ms), as expected since std's sleep is a
  high-resolution timer already.
- Idle, spin: 1 ms spin brought p99 to 0.036 / 0.000 ms and 2 ms spin to
  0.000 ms, at a cost of 0.79-0.80 ms (1 ms margin) and 1.78-1.82 ms (2 ms
  margin) of limiter-thread CPU per frame by cycle count: 4.7-21.4 % of a
  core, against 0.1 % for `sleep`. The 1 ms spin still had one frame 3.4 ms
  late at 60 FPS.
- Under load there is no clean result yet. In the one contaminated
  CPU-contention run every strategy missed deadlines (210-721 of 3000 frames,
  p99 26.7-36.6 ms, max 40-110 ms): spinning did not remove the misses there,
  which fits the thread not getting a CPU in time rather than timer
  resolution (spin only helps once the thread runs). Whether any strategy materially improves missed deadlines
  under load is not established by this run; the scenarios above need clean
  runs.
