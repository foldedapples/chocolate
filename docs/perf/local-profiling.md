# Local profiling on the test PC

`tools\dev\dev.ps1` builds, tests and packages Chocolate, and profiles runs of it (or of
chocolate-next, VODKA or LarpCity) on one PC: cold and warm startup, pipeline counts, frame
times, CPU/GPU use, RAM and VRAM, audio underruns, and crashes. `tools\dev\devreport.py` turns
each run into `session.json`/`session.md` and a set of runs into `compare.json`/`compare.md`.
This page lists the commands; it makes no performance claims. Numbers come only from runs.

Everything stays on the PC. Nothing is downloaded or uploaded, no system setting is changed,
and the reports hold no paths, user or computer names (strings go through
`tools/measure/analyze.py`'s `redact()`, settings through `tools/bench/report.py`'s
`public_env()`).

## Once: what the PC needs

- The Rust toolchain of `rust-toolchain.toml` and the Visual Studio C++ build tools.
- Python 3.10 or newer (`python` or `py -3` on PATH); standard library only.
- Optional: [PresentMon](https://github.com/GameTechDev/PresentMon) 2.x, on PATH or given with
  `-PresentMon <path>`. It needs an administrator prompt (or membership of Performance Log
  Users). Without it, frame figures come from `play.log` alone.
- `nvidia-smi` comes with the NVIDIA driver; `wpr` with Windows. Both are optional.

Run the script from a PowerShell prompt (`& .\tools\dev\dev.ps1 ...`, Windows PowerShell 5.1
or PowerShell 7). `-Env @{...}` and `-ExeEnv` take hashtables, which `powershell -File`
cannot pass. Use an elevated prompt only when PresentMon is used.

```powershell
cd C:\src\chocolate
git fetch origin; git checkout main; git pull --ff-only
.\tools\dev\dev.ps1 status
$Game = 'D:\Games\<title folder>\<title>.exe'
```

`status` shows what was found (PresentMon, nvidia-smi, WPR, PIX, the GPU counters, Python,
the Tracy feature) and changes nothing.

## Build, test, package

```powershell
.\tools\dev\dev.ps1 build             # cargo build --release -p chocolate --locked
.\tools\dev\dev.ps1 build -Diag       # the diag profile with the diagnostics feature (debug log lines)
.\tools\dev\dev.ps1 test              # cargo test --workspace, PR #376 test, Python suites, .ps1 parse check
.\tools\dev\dev.ps1 test -Quick       # without cargo
.\tools\dev\dev.ps1 package -AgilityDir C:\agility\build\native\bin\x64    # or -NoAgility for a test zip
```

`build` refuses a `target-cpu=native` flag (in `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS` or a
cargo config file): the exe has to start on any x86-64 processor. `test` fails when a test
binary did not print its `test result:` line (`docs/agents/testing.md`). Add `-DryRun` to any
command to see what it would run.

## One run

```powershell
$Exe = '.\target\release\chocolate.exe'
# Cold startup: a new, empty cache folder; stops 5 s after the menu takes input.
.\tools\dev\dev.ps1 run -Exe $Exe -GameExe $Game -Console series-x -Cache cold -StartupOnly -NoPrompt
# Warm startup: the label's own cache folder under tools\dev\results\cache (the first run fills it).
.\tools\dev\dev.ps1 run -Exe $Exe -GameExe $Game -Console series-x -Cache warm -StartupOnly -NoPrompt
# Gameplay: press Enter at the start of the route; captures 90 s, then stops the game.
.\tools\dev\dev.ps1 run -Exe $Exe -GameExe $Game -Console series-x -Route city-drive -Seconds 90 -PresentMon C:\Tools\PresentMon-2.3.0-x64.exe
```

- `-Cache cold` sets `LARP_CACHE_DIR` to a new folder under `tools\dev\results\cache` and leaves
  `LARP_PIPELINE_CACHE_DIR` out. `-Cache warm` keeps one folder per label. `-Cache existing` uses
  the runner's own folder; with `-ClearCache` it first runs `<exe> cache clear shaders pipelines`,
  which moves those parts aside and deletes nothing. Neither touches the driver's own shader
  cache (NVIDIA's `DXCache`), and a `pipeline_cache_dir` in the title's `settings.ini` still
  applies. "Cold" here means Chocolate's caches are empty, not the driver's.
- `-NoPrompt` starts the capture `-WarmupSeconds` (20) after the world's render setup line, with
  no key press. Without it, press Enter in the script's window when you are at the route's start.
- `-KeepRunning` leaves the game running after the capture. `-NoSampling` and `-NoPresentMon`
  turn those parts off. `-Env @{ LARP_FRAME_RATE = '1000' }` sets variables for the run.

A run folder (`tools\dev\results\runs\<n>-<label>-<cache>-<time>`) holds `play.log` (the
runner's standard output), `stderr.log`, `samples.csv`, `presentmon.csv` when PresentMon ran,
`meta.json`, `session.json` and `session.md`.

## Comparing builds

`compare` alternates the exes (A B C, C B A, ...), discards `-WarmupRounds` warm-up rounds that
fill each label's cache, and gives medians with min and max, as `AGENTS.md` asks for timing
evidence. Use the same save, route and inputs every run.

```powershell
$Main  = 'C:\src\chocolate\target\release\chocolate.exe'
$Next  = 'C:\src\chocolate-next\target\release\chocolate-next.exe'   # experimental/vodka-next
$Vodka = 'C:\src\vodka-v0.5.5\target\release\vodka.exe'
# Gameplay, warm caches, 3 measured rounds:
.\tools\dev\dev.ps1 compare -Exe $Main, $Next, $Vodka -Label main, next, vodka `
    -ExeEnv @{}, @{}, @{ LARP_DATA_DIR = "$env:LOCALAPPDATA\vodka-055\data" } `
    -GameExe $Game -Console series-x -Route city-drive -Seconds 90 -Rounds 3 -PresentMon C:\Tools\PresentMon-2.3.0-x64.exe
# Cold startup, 3 rounds (each run gets an empty cache; no warm-up):
.\tools\dev\dev.ps1 compare -Exe $Main, $Next -Label main, next -GameExe $Game -Console series-x -Cache cold -StartupOnly -NoPrompt -Rounds 3
# Run folders made earlier:
.\tools\dev\dev.ps1 compare -RunDirs .\tools\dev\results\runs\*-main-*, .\tools\dev\results\runs\*-next-*
```

`compare.md` has one column per label and cache mode; the change is against the first column.
A group with fewer than 3 runs is marked "not comparable". chocolate-next and VODKA print fewer
of the lines below; a figure they do not log shows as `-`.

## Where each figure comes from

| Figure | Source |
|---|---|
| Time to menu input, to world render setup; pipelines queued, loaded with a blob, made without one, manifest skips, shader cache misses | `crates/larp-gpu/src/pipeline/make.rs` (`pipelines: ...` lines; the markers of `apps/chocolate/src/startup_report.rs`), counted from dev.ps1's launch time |
| Native FPS, median of 5 s windows' p50/p95/p99, worst interval | `crates/larp-gpu/src/host.rs` frame line and `times between presents over N frames` line, through `tools/frame-report/frame_report.py` |
| Frame generation on/off and frames generated per title frame | `crates/larp-gpu/src/dlssfg.rs` (`frame generation: on, N generated ...` / `off`) |
| VRAM used and its budget | host.rs `card memory, the system's count:` line |
| Process commit | `crates/larp-gpu/src/sessionwatch.rs` minute line (`the process's commit`) |
| Audio underruns, unfilled blocks, slow decoding passes | `crates/larp-hle/src/modules/audio.rs` `XMA audio: the mixer read blocks not decoded yet` line |
| Crash, device removal, title exit code | `tools/measure/analyze.py` markers; `title exited with` (`apps/chocolate/src/run.rs`) |
| Rendered/presented/displayed FPS, p50-p99.9, 1% and 0.1% lows, stutters | PresentMon CSV, through `tools/bench/report.py` (bench.ps1's definitions) |
| CPU %, working set, private bytes, GPU 3D %, GPU dedicated/shared memory | dev.ps1's samples: the process's CPU time, `GPU Engine` and `GPU Process Memory` counters; `nvidia-smi` for the whole card |

Definitions:

- **Native FPS** counts the title's own frames. **Displayed FPS** includes generated frames.
  When the log says frame generation was on and PresentMon labels every present `Application`,
  PresentMon counted larp's generated presents as the title's; native FPS is then the rendered
  rate divided by (generated + 1), and `session.json` says so in `native_from`.
- **Stutter**: a rendered frame at least twice the median of the 30 frames before it and at
  least 4 ms longer. **1% / 0.1% low**: the average FPS of the slowest 1% / 0.1% of frames.
- The log's 5 s windows give per-window percentiles only; their median is not a whole-run
  percentile. Whole-run p99.9, lows and stutters need PresentMon.
- **CPU %** is of all logical processors together (100% = every core busy).
- **Audio underruns**: Chocolate writes the XMA line only when the counts move, so `-` on a
  Chocolate build means none were counted. Other runners may not have the line. No other
  underrun counter is logged, and no variable adds one.
- `LARP_CARD_TIMES=1` adds GPU timestamps that slow frames; leave it off in FPS runs.

## Crashes

When the runner exits with a non-zero code that the script did not cause, `dev.ps1` runs
`<exe> zip-logs` and copies the zip into the run folder as `zip-logs.zip`. Review it before
sharing (AGENTS.md: diagnostics are the user's to publish). For `0x887A0005` / `0x887A0006`,
run again with `-Env @{ LARP_D3D12_DRED = '1' }`.

## Deeper tools (optional, by hand)

- **Windows Performance Recorder**: `.\tools\dev\dev.ps1 wpr` prints the commands
  (`wpr -start GeneralProfile -start GPU -filemode`, then `wpr -stop <file>.etl`; add
  `-start Audio` for crackle). They need an administrator prompt; the script does not elevate.
  Open the trace in Windows Performance Analyzer, or GPUView from the Windows Performance
  Toolkit. A trace names the user, the computer and every running process: keep it local.
- **Tracy**: `.\tools\dev\dev.ps1 build -Tracy` builds with the `tracy` feature (`larp-tracy`:
  zones, frame marks, plots; nothing gathered until a profiler connects; listens on 127.0.0.1
  only). Connect Tracy 0.14.1 (`tracy-profiler`) to localhost while the game runs.
- **PIX**: install Microsoft PIX, run with `-Env @{ LARP_PIX = '1' }` (loads PIX's capturer before
  the device is made; its pipelines are cached apart from other runs), then attach PIX to the
  running process. `LARP_PIX_MARKERS` controls the title's event markers
  (`docs/environment-variables.md`).
- **Debug layer and DRED**: `LARP_D3D12_DEBUG=1` (needs Windows' Graphics Tools optional
  feature), `LARP_D3D12_DRED=1`, `LARP_NAME_OBJECTS=1` for Nsight or PIX object names. All slow
  the run; never use them in FPS runs.
- **In-game panel**: F9, or `LARP_PERF_OVERLAY=1`.

## Checking the scripts without the game

```powershell
python -m unittest discover -s tools\dev -p "test_*.py" -v
.\tools\dev\dev.ps1 run -Label plain -FixtureLog tools\dev\fixtures\play-warm.txt -FixtureSamples tools\dev\fixtures\samples.csv
.\tools\dev\dev.ps1 run -Label fg -FixtureLog tools\dev\fixtures\play-fg.txt -FixturePresentMon tools\dev\fixtures\presentmon-fg.csv
.\tools\dev\dev.ps1 compare -RunDirs .\tools\dev\results\runs\*-plain-*, .\tools\dev\results\runs\*-fg-*
.\tools\dev\dev.ps1 run -DryRun -Exe $Exe -GameExe $Game -Cache cold -StartupOnly -NoPrompt
```

The fixtures copy the wording of larp's log lines; their numbers are made up.
