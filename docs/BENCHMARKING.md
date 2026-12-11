# Benchmark protocol: Chocolate vs VODKA v0.5.5 and v0.5.4, LarpCity v1.3.1-rc.4, stock CNF, Darner f8a651e

## Acceptance target (same-quality runs only)

For each warm-cache route, every one of at least three runs must meet both:
- average **rendered** FPS ≥ 40 (the first lower-end target, at matched visual settings);
- p99 frame time ≤ 25 ms (a stable 40).

60–100 rendered FPS is a scaling target, for hardware and settings that can sustain it
(RTX 5070 Ti class). Frame-generated display FPS is reported separately, never in place of
rendered FPS. `bench.ps1` defaults to 40 FPS and 25 ms; pass `-TargetFps 60 -TargetP99Ms 16.7`
for the scaling runs.

Test systems:
- **Lower-end:** an older 4–6 core CPU, 16 GB RAM, and a supported 6–8 GB GPU;
- **High-end:** the RTX 5070 Ti PC.

Routes: fast city driving, repeated aiming (aim in and out, 10 times, on a fixed spot), a
GPU-heavy scene, and pause/map transitions. Run each route warm-cache at least 3 times, plus
one first-launch run (`-ColdCache`) reported on its own. Report numbers only from actual runs.

Also report for every run:
- 1% and 0.1% lows;
- the number of frames over 50 ms;
- sustained drops (seconds in a row below 40 FPS);
- CPU preparation time and GPU time per frame (PresentMon 2.x `CPUBusy` and `GPUBusy`, median
  and p99), so each result says whether the CPU or the GPU bounded it.

**VODKA is the main reference.** Measure **v0.5.5** (`8c65543`, the version a Chocolate
candidate would build on) and **v0.5.4** (`901ec6c`, the GTA6Port reference) on every route. Both are
direct-launch baselines on supported NVIDIA hardware only (VODKA's README supports NVIDIA RTX cards
only). Run `vodka.exe run "<game exe>" --execute --console …` directly, not through its own
launcher, so no launcher setting differs. VODKA defaults to `%LOCALAPPDATA%\larp` like stock and
LarpCity, so give each version its own `LARP_CACHE_DIR` and `LARP_DATA_DIR`. It turns some features
on by default that the others lack (thin lists, async compute, its audio and pacing changes);
record its startup lines with every run, and test those features with VODKA's own switches
(`LARP_ASYNC_COMPUTE=0`, `LARP_DEFER_LISTS`) only in separate, labelled runs. VODKA's published
numbers are not used here until reproduced with these settings.

AmericasLauncher has a VODKA runner since v2.7.3 (it builds `skuza-oss/vodka` at the latest release
tag or `main`). Benchmark VODKA by direct launch all the same: the runner follows a moving tag and
sets its own recommended environment.

Results go into the [compatibility matrix](perf/compatibility-matrix.md): hardware, route,
three runs each, and what was seen. There is no single playability score.

`tools\bench\bench.ps1` computes all of these. For startup and cache timing, memory, audio
underruns and crashes on one PC, alongside the frame times, see
[local profiling](perf/local-profiling.md) (`tools\dev\dev.ps1`). Rendered FPS excludes generated frames, using
PresentMon 2.x's `FrameType`.

## Matched settings (identical across all runners)

Use the same save, route, and `settings.ini` values for every runner, and record them as
`-Preset`:
- output resolution;
- upscaler and its mode/scale (or the title's TAA);
- ray-tracing mode;
- crowd and traffic density, draw distance;
- texture detail;
- the title's other quality options (shadows, lighting, reflections, LOD);
- a warm cache (one discarded run first).

Keep these fixed:
- **frame_generation = Off**;
- frame cap high enough not to bind (`LARP_FRAME_RATE=1000`, or the highest the runner accepts);
- dynamic resolution off;
- no `--stream-budget` / `--card-budget` (they lower mip residency, which is a quality change);
- the same Series S/X console option.

Lower-quality presets are reported in a separate table and never count toward the target. So
are runs with frame generation on (report generated FPS beside rendered FPS) and runs with any
runner option that changes the image (VODKA's visual tweaks, budgets, upscaler overrides).

## Routes

Play every route from the same save, start point and time of day, with the same inputs.
- **city-drive**: busy downtown driving, 90 s.
- **camera-turns**: stand still, then do 10 rapid 360° turns with the mouse, then with a pad, 60 s.
- **aim**: aim in and out with a weapon while strafing, 60 s.
- **pause-map**: pause → map → zoom → resume, five times, 60 s.
- **gpu-heavy**: the heaviest scene you have found (night rain with traffic, or a dense interior with
  effects), 60 s.
- **startup** (cold cache): from launch to first controllable frame, with `-ColdCache`. Record
  the time to first frame and the spikes during the first 120 s.

## Commands

Install PresentMon 2.x (github.com/GameTechDev/PresentMon releases) and note its path.
Run PowerShell as administrator, because PresentMon needs ETW access.

```powershell
$PM   = 'C:\Tools\PresentMon-2.3.0-x64.exe'
$Game = 'D:\My Games\Title\title.exe'
$B    = 'C:\src\chocolate\tools\bench\bench.ps1'
$Q    = 'matched: 1920x1080, DLSS Quality, textures High, FG off'
```

Run each warm-cache route on each runner:

```powershell
& $B -Runner cnf-stock       -RunnerExe C:\src\cnf-stock\target\release\larp.exe         -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000' }
& $B -Runner larpcity-v1.3.1-rc.4 -RunnerExe C:\src\larpcity-v1.3.1-rc.4\target\release\larp.exe   -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000'; LARP_CACHE_DIR = "$env:LOCALAPPDATA\larpcity-131rc4\cache" }
& $B -Runner darner          -RunnerExe C:\src\darner\target\release\darner.exe          -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q
& $B -Runner chocolate         -RunnerExe C:\src\chocolate\target\release\chocolate.exe        -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000' }
# NVIDIA only:
& $B -Runner vodka-v0.5.5    -RunnerExe C:\src\vodka-v0.5.5\target\release\vodka.exe     -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000'; LARP_CACHE_DIR = "$env:LOCALAPPDATA\vodka-055\cache"; LARP_DATA_DIR = "$env:LOCALAPPDATA\vodka-055\data" }
& $B -Runner vodka-v0.5.4    -RunnerExe C:\src\vodka-v0.5.4\target\release\vodka.exe     -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000'; LARP_CACHE_DIR = "$env:LOCALAPPDATA\vodka-054\cache"; LARP_DATA_DIR = "$env:LOCALAPPDATA\vodka-054\data" }
```

Build VODKA from the pinned tag (`git clone https://github.com/skuza-oss/vodka; git checkout v0.5.5`, then again for `v0.5.4`)
with its own `cargo build --release -p larp --bin vodka`, or use its release zip after checking the
SHA-256 VODKA publishes. Record which one in the notes: a source build logs `VODKA-BUILD-ID:dev`,
a release build its own id.

Repeat with `-Route camera-turns|aim|pause-map|gpu-heavy`.

Cold-cache startup:

```powershell
& $B -Runner chocolate -RunnerExe C:\src\chocolate\target\release\chocolate.exe -GameExe $Game -Route startup -ColdCache -Seconds 120 -PresentMon $PM -Preset $Q
```

Launcher vs direct: start the same runner from AmericasLauncher, then attach.

```powershell
& $B -Runner chocolate -Attach chocolate.exe -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q
```

Compare `run*-attached-cmdline.txt` and Chocolate's startup `environment` lines with the direct run.
Any difference is a launcher override; resolve it before you compare FPS.

## Sharing a result (community reports, opt-in)

`bench.ps1` keeps everything on your PC. To share a run, make a community report from its results
folder:

```
python tools\bench\report.py make tools\bench\results\chocolate\city-drive\<stamp>
```

It writes `community-report.json` (schema `chocolate-bench/1`) and `community-report.md` into that
folder. It recomputes every number from the run's PresentMon CSVs and records each CSV's SHA-256.
It copies only the CPU, GPU and driver names, RAM and VRAM sizes, OS build, display mode, the
runner's exe hash, route, preset and `LARP_*` settings. It leaves out the computer and user name,
every path (the exe, the game, a cache folder), the command line, the power plan and the page
file. Read both files before you share them; nothing is uploaded for you.

To share, attach both files, and the `runN.csv` files if you are willing, to a GitHub issue or
discussion. Anyone can check a report:

```
python tools/bench/report.py check community-report.json [--csv <folder with runN.csv>]
```

- **verified**: the CSVs match their hashes and give the report's numbers.
- **self-reported**: the report is consistent with itself, but no CSVs were given.
- **rejected**: a number, hash or field fails a check; the reasons are printed.

"Verified" means the numbers follow from those captures. It does not prove the captures are genuine.
Tables in this repo mark which kind each row is. A result needs at least 3 runs to be compared
(`summary.comparable`).

## Finding the cause of slow frames

F9 cycles the performance panel (small, medium, off); `LARP_PERF_OVERLAY=1` shows it from the
start. Medium shows the frame rate and time, the 1 % and 0.1 % lows, how busy the card is, the
process's and the card's memory, and the pipelines made and being made. A card at its memory
budget with pipelines still being made is the usual cause of single-digit frame rates on an
8 GB card: run Series S (below) and let the pipeline count finish before measuring.

## Per-change verification

Each change Chocolate adds on top of LarpCity v1.3.1-rc.4 is checked against the same build with
it turned off, on the same route, three warm runs each.

### Series S by default on 8 GB cards

With no `--console` option and no saved choice, a card with 8.5 GB or less runs as Series S
(the startup line says so). Compare with `--console series-x` on the same card: Series S should
raise the average and the 1 % low, and remove the card-memory stalls. A card above 8.5 GB still
runs Series X.

### Ray-traced passes: top-level fast trace and no procedural candidates (VODKA ports)

`LARP_RT_FAST_TRACE=0` turns the fast-trace build flag off for the top-level structures. The
skipped procedural candidates are in the replacement shaders and have no switch: compare against
LarpCity v1.3.1-rc.4 itself. Pass: same picture (reflections, shadows, ambient occlusion on a
fixed spot, screenshots), card time lower or equal.

### Fat LTO and EcoQoS off (VODKA ports)

No switch: compare against LarpCity v1.3.1-rc.4 built the same way. CPU busy (PresentMon
`CPUBusy`) should be lower or equal; on a laptop, check the clock does not drop while the game
is in the background.

### Frame cap (30, 40, 45, 60, 90, 120 FPS, unlimited)

What sets the cap, the Unlimited choice and the commands to compare capped and uncapped builds
are in [FRAME-CAP.md](FRAME-CAP.md).

In game, cap with `LARP_FRAME_RATE=30|40|60` and capture city-drive with
PresentMon. Repeat with background CPU load (for example a `cargo build`) and while streaming
(fast driving into a new district). Report p99 frame time, the share of frames more than 1 ms
over the target interval, CPU use, and any audio crackle or underruns heard or logged. Change
one thing at a time (timer method, then thread priorities) and repeat the runs after each.

## Results tables to fill in

| Runner | Commit | Route | Run | Avg FPS | p99 ms | 1% low | >50 ms | Drops | CPU busy p50/p99 ms | GPU busy p50/p99 ms | Pass |
|---|---|---|---|---|---|---|---|---|---|---|---|

Record the CPU, RAM, GPU/VRAM, driver, resolution and preset for each machine; `bench.ps1`
writes these to `meta.json` automatically.
