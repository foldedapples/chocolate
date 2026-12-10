# Benchmark protocol: Chocolate vs stock CNF, Darner f8a651e, LarpCity v1.3.0, VODKA v0.5.1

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

**VODKA v0.5.1** (`f57e5a4`) is a direct-launch baseline on supported NVIDIA hardware only
(its README supports NVIDIA RTX cards only). Run `vodka.exe run "<game exe>" --execute --console …`
directly, not through its own launcher, so no launcher setting differs. VODKA defaults to
`%LOCALAPPDATA%\larp` like stock and LarpCity, so give it its own `LARP_CACHE_DIR` and
`LARP_DATA_DIR`. It turns some features on by default that the others lack (thin lists, async
compute, its audio and pacing changes); record its startup lines with every run, and test those
features with VODKA's own switches (`LARP_ASYNC_COMPUTE=0`, `LARP_DEFER_LISTS`) only in separate,
labelled runs. VODKA's published numbers are not used here until reproduced with these settings.
AmericasLauncher has no VODKA entry; the launcher checks stay with Original CNF, Community
CNF-Larp, Darner and Chocolate (MATRICES.md).

`tools\bench\bench.ps1` computes all of these. Rendered FPS excludes generated frames, using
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
& $B -Runner larpcity-v1.3.0 -RunnerExe C:\src\larpcity-v1.3.0\target\release\larp.exe   -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000'; LARP_CACHE_DIR = "$env:LOCALAPPDATA\larpcity-130\cache" }
& $B -Runner darner          -RunnerExe C:\src\darner\target\release\darner.exe          -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q
& $B -Runner chocolate         -RunnerExe C:\src\chocolate\target\release\chocolate.exe        -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000' }
# NVIDIA only:
& $B -Runner vodka-v0.5.1    -RunnerExe C:\src\vodka-v0.5.1\target\release\vodka.exe     -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000'; LARP_CACHE_DIR = "$env:LOCALAPPDATA\vodka-051\cache"; LARP_DATA_DIR = "$env:LOCALAPPDATA\vodka-051\data" }
```

Build VODKA from the pinned tag (`git clone https://github.com/skuza-oss/vodka; git checkout v0.5.1`)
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

## Finding the cause of slow frames

### First: the opt-in timings line (any build, `LARP_TIMINGS=1`)

A plain release build (the FULL zip's `chocolate.exe`) prints one more line every 5 s, next to
the frame line, when `LARP_TIMINGS=1` is set (`crates/larp-gpu/src/timings.rs`). Unset or `0`, the
places it reads cost one load of a flag and a branch each: a pipeline wait, a storage request, a
texture placement and the once-a-second report. None of these runs per draw.

| Asked for | Where in the log | Read it as |
|---|---|---|
| CPU frame prep | `timings ... CPU prep X ms, waiting for the GPU Y ms` | X near the frame time: the CPU side limits |
| GPU idle time | `GPU with nothing queued Z ms (W ms of it behind our CPU)` | W large: the card waits for our submissions |
| Pipeline compile stalls | `pipeline waits N (... ms in all, worst ...)`, `draws dropped without a pipeline` | waits in a warm run: the pipeline list is incomplete |
| Archive queue waits | `archive queue waits: N requests, mean ... ms, worst ...` | high mean with traversal hitches: streaming is behind |
| VRAM eviction | `VRAM: used of budget MB, ... MB of the PC's memory used by the card; kept textures dropped, placed past target` | PC memory growing, or drops: over budget |
| Presentation timing | `times between presents ...` (every run, no switch needed) | p99 and the change from one frame to the next |

Set it for one run from the install folder:

```powershell
$env:LARP_TIMINGS = '1'; .\series-x.cmd; Remove-Item Env:\LARP_TIMINGS
```

Then, for detail, use Chocolate's own diagnostics build, which has frame reports and stall logs:

```powershell
Set-Location C:\src\chocolate
cargo build --profile diag -p chocolate --features diagnostics
```

Or build with Tracy zones:

```powershell
cargo build --profile tracy -p chocolate --features tracy
```

Set `LARP_DATA_DIR` explicitly so `stalls.log` is written. For GPU-side timing, capture the same
route with PIX for Windows or Nsight Systems. Compare per-frame:
- CPU submit time;
- queue wait;
- pipeline/shader compiles;
- residency (MakeResident/Evict);
- upload volume;
- DirectStorage requests.

Spikes that line up with input bursts are tested by repeating **camera-turns** at mouse polling
rates of 1000, 4000 and 8000 Hz, and with a pad being unplugged and plugged back in.

## Per-port verification

### DirectStorage handles (#3951 port)

`LARP_TIMINGS=1` gives the queue wait in any build. The full dstorage report (read, inflate,
unpack, write and store ms per request; Submit-to-status waits; file readers opened) needs a
build with it. In a release build use `--features larp-hle/dstorage-stats`. Before 2026-12-10 that
feature's lines were logged below info and a release build dropped them; they are now at info.
Or build diagnostics builds of both, with stock as the "before":

```powershell
Set-Location C:\src\chocolate;   cargo build --profile diag -p chocolate --features diagnostics
Set-Location C:\src\cnf-stock; cargo build --profile diag -p larp --features diagnostics
```

Run the **city-drive** route with each, cold cache then warm:

```powershell
$env:LARP_LOG = 'info,larp_hle::modules::dstorage=debug'
```

Every 5 s, compare these log lines:
- `dstorage time per request, ms by phase`: read ms;
- `dstorage waits`: Submit to status entry p99, and Chocolate's `file readers opened` (0 means the
  drive guard kept one handle);
- frames over 50 ms in `bench.ps1` on the same route.

The synthetic check that runs without the game (any drive):

```powershell
Set-Location C:\src\chocolate\tools\dstorage-readbench; cargo build --release
.\target\release\dstorage-readbench.exe D:\readbench.bin --size-mb 4096 --threads 12 --reads 400 --uncached
```

### Small-card headroom (Darner smallcard port)

On a card with 8 GB or less, run the same route twice with `LARP_TIMINGS=1`: once as shipped,
once with `LARP_SMALL_CARD_HEADROOM_MB=0`. Compare:
- frame times;
- the timings line's VRAM part (the PC's memory used by the card, kept textures dropped, placed
  past target), or in a diagnostics build the memory line;
- screenshots and motion, looking for pop-in.

Keep the console option and every quality setting identical.

### Descriptor sweep (#3986, not ported yet)

Measure the sweep's cost under the submit lock first. Build with Tracy:

```powershell
cargo build --profile tracy -p chocolate --features tracy
```

Then look at the `submit: sweep` zone's share of frame time on the city-drive and camera-turns
routes. Port #3986 only if that zone shows up in slow frames.

### Root constants sent by changed span (VODKA `9ac7af7` port)

Without the game, `tools/rootconst-bench` times both on a real D3D12 list (MATRICES.md):

```powershell
Set-Location C:\src\chocolate\tools\rootconst-bench; cargo build --release
.\target\release\rootconst-bench.exe 20000
```

In game:

The diagnostics build's table-fill line now reports "blocks of constants N (M of them sent in
part)". On city-drive and camera-turns, compare `CPUBusy` and the Tracy submit zones with and
without `LARP_ROOT_CONSTANTS_WHOLE=1` (whole sends, the old behaviour), same build, same route.
Check screenshots and motion for any difference; there should be none, because the list ends
up holding the same words either way.

### Frame cap (30, 40, 60 FPS)

`tools/pacing-bench` measures wake-up lateness without the game (VODKA.md, "Pacing
measurements"). In game, cap with `LARP_FRAME_RATE=30|40|60` and capture city-drive with
PresentMon. Repeat with background CPU load (for example a `cargo build`) and while streaming
(fast driving into a new district). Report p99 frame time, the share of frames more than 1 ms
over the target interval, CPU use, and any audio crackle or underruns heard or logged. Change
one thing at a time (timer method, then thread priorities) and repeat the runs after each.

### RTX 50 white cutscenes (VODKA PR #142)

On the RTX 5070 Ti with a 610.x or newer driver, play the first 21:9 letterboxed cutscene and
one cutscene at night with every runner. A pass is no solid-white or runaway-bright frames
(auto-exposure). VODKA PR #142 fixed this in VODKA's own `narrow_raw_loads` shader optimizer,
which Chocolate does not have, so a failure in Chocolate means a different cause. Record the
driver version and screenshots. Any later shader optimization that narrows raw buffer loads
must pass this case on RTX 50 and on an AMD card before it is kept.

## Results tables to fill in

| Runner | Commit | Route | Run | Avg FPS | p99 ms | 1% low | >50 ms | Drops | CPU busy p50/p99 ms | GPU busy p50/p99 ms | Pass |
|---|---|---|---|---|---|---|---|---|---|---|---|

Record the CPU, RAM, GPU/VRAM, driver, resolution and preset for each machine; `bench.ps1`
writes these to `meta.json` automatically.
