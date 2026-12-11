# Rendered FPS and frame pacing: baseline, plan and tests

Branch `perf/fps-pacing`, started from `main` at `760fbe27bb17d7322d460ccb6d577e99edb37cc6`
(v0.1.0-alpha.6 notes). The protocol, routes and pass targets are [BENCHMARKING.md](../BENCHMARKING.md)'s;
this file records what is already in Chocolate, what this branch adds, what is left for the
traces to decide, and the commands to measure it.

**Nothing here has been measured on a PC yet.** The work so far was done in a Linux container:
Windows type-checks, unit tests that run there, and GitHub CI (Windows build and tests). No
game run, no PresentMon capture, no FPS number. The first test system is the RTX 5070 Ti PC
below.

## 1. What Chocolate already has

| Area | In Chocolate | Source |
|---|---|---|
| Build | Fat LTO, one codegen unit; no global `target-cpu` (runs without AVX2) | VODKA `scripts/build-release.ps1` |
| CPU placement | Title threads and frame threads on the host's better cores (larger cache or faster class: the V-Cache CCD on a 9950X3D), detected at run time; `LARP_CORES=fast` (default), `title` or `free` | LarpCity |
| Power | Power-throttling opt-outs (EcoQoS off), on Windows 10 too | VODKA `runtime.rs` |
| Ray tracing | Top-level structures built for fast trace (`LARP_RT_FAST_TRACE=0` off); replacement shaders skip procedural candidates and keep counters to diagnostics builds | VODKA `rt.rs`, `d582f18`, `c446437` |
| Memory | Series S by default on cards of 8.5 GB or less; pipeline compiles beyond two wait while free RAM or commit is under 2 GiB | Chocolate |
| Streaming | LarpCity's streaming-cache fixes, including the free-space stop (#5065, #5356), and LarpCity `main` up to `c3a4c820` | LarpCity |
| Settings | First start on a card applies the recommended settings once; 60 fps cap on 12 GB+ cards unless the cap was set | Chocolate |
| SIMD | AVX2 paths chosen at run time (`is_x86_feature_detected!`): the reverb convolution, the changed-bytes compare of shadow copies (`shadow.rs`) | LarpCity |
| Frame cap | `LARP_FRAME_RATE` and `settings.ini` take 1–1000; the F10 menu cycles 30/40/60. The clock waits by absolute ticks, so lateness does not add up; a frame that missed its tick starts at once | LarpCity |

## 2. VODKA v0.5.4 (`901ec6c`) features Chocolate does not have

VODKA turns these on by default. Its gains were measured on its own setups and are not
reproduced here. Each is ported only after a trace shows the limit it addresses, one at a time,
and kept only if the A/B runs pass.

| VODKA feature | Size | VODKA's own claim | Port when the trace shows |
|---|---|---|---|
| Deferred command lists (`LARP_DEFER_LISTS`, `list/thin.rs` + `thin/adapt.rs`) | ~1,900 lines | +6.8% city FPS | CPU-bound city: CPUBusy > GPUBusy, title submission thread saturated |
| True compute queue (`LARP_ASYNC_COMPUTE`, `queues.rs`) | barrier sanitizing on compute lists | +14.2% city 1% lows | GPU-bound: GPUBusy ≈ frame time, idle gaps on the graphics queue while compute runs. Chocolate runs the title's compute on a second direct queue |
| Coalesced helper sends (`LARP_COALESCE_SENDS`, `host.rs`) | small | fewer `ExecuteCommandLists` calls | many submits per frame in the trace |
| Send as prepared (`LARP_SEND_AS_PREPARED`, `host/sendprep.rs`) | ~750 lines | earlier GPU start | GPU idle at the start of each frame |
| Card-wait watchdog (`LARP_CARD_WAIT`, `host/cardwait.rs`) | ~90 lines | stability, not FPS | device-removed hangs |
| MMCSS on the relay, priority boost kept (`LARP_MMCSS_RELAY`, `LARP_PRIORITY_BOOST`) | small | pacing | frame-time spikes under background load |
| Async audio, audio buffer and priority (`LARP_AUDIO_ASYNC`, `LARP_AUDIO_BUFFER_MS`) | medium | crackle | audio underruns at higher FPS |
| Denormal flush on title threads (`LARP_DENORMALS`) | small | CPU time in mixer and decoders | ported on this branch, opt-in (below) |

Darner (`f8a651e`) memory headroom has not been compared yet. Do it when a low-VRAM card shows
residency stalls (card memory at budget in the F9 panel while frame time spikes).

## 3. Changes on this branch

1. **`LARP_DENORMALS=flush`** (off by default). Threads that run title code set MXCSR FTZ and DAZ:
   the title's main thread, task-queue workers, and each thread a title image creates (it
   starts in a small trampoline that sets the mode, then calls the title's routine). With the
   variable unset, thread creation is exactly as before. Ported from VODKA `43d60e8`
   (`placement.rs`). Kept opt-in because it changes float results in title code and VODKA's
   "as on the console" is not confirmed. Promote to default only if the A/B shows lower
   CPUBusy and no difference in physics, animation, audio or the picture; otherwise remove.
   Test: `ftz_daz_flushes_denormals_on_its_own_thread_only`.
2. **The zip's `options.ini` takes any `frame_rate` from 1 to 1000**, as `chocolate.exe` does.
   `launch.ps1` used to refuse anything other than 30, 40 or 60 and leave the cap to the title,
   so a zip install could not cap at 90 or 120, nor uncap for a benchmark.
3. **`bench.ps1` records peak RAM and VRAM** per run: the process's peak working set, and the
   largest per-second sum of the "GPU Process Memory" Dedicated Usage counter while capturing
   (English Windows counter names; empty elsewhere).
4. **`ab.ps1`**: alternating A/B runs (A B, B A, A B …, with discarded warm-ups and a cache per
   side), and the medians of each side with the change in percent.

## 4. Portability

- **CPU.** No global `target-cpu` or `target-feature`; the release build starts on any x86-64
  CPU Windows 10/11 supports. AVX2 code is behind run-time checks. `cmpxchg16b` is checked
  where 16-byte atomics are emulated.
- **Threads.** Worker counts come from `available_parallelism()`; placement from the host's
  cache and core classes at run time. Nothing names a core, a CCD or a count of this PC.
- **Memory.** Budgets come from the card's memory as the host reports it and the tiers in `recommend.rs`
  (Series S at 8.5 GB or less, frame cap 60 at 12 GB or more); explicit settings win.
- **Vendors.** AMD and Wine/Proton paths are untouched by this branch.
- **Launch paths.** Direct launch and AmericasLauncher both run `chocolate.exe run … --execute`.
  - AmericasLauncher always passes `--console`, so the 8.5 GB Series S default applies to
    direct launches only. The zip's `series-s.cmd` and `series-x.cmd` pass it too.
  - Both paths apply auto-optimize and the same `settings.ini` from `%LOCALAPPDATA%\chocolate`.
  - The startup `launch` and `environment` lines print the arguments and every `LARP_*`
    variable. `bench.ps1 -Attach` saves the launcher's command line, so the two can be
    compared line for line.

## 5. Commands for the RTX 5070 Ti PC

Run in PowerShell **as administrator** (PresentMon needs ETW). Use short paths (MAX_PATH).

```powershell
# Tools and paths
$PM   = 'C:\Tools\PresentMon-2.3.0-x64.exe'     # github.com/GameTechDev/PresentMon releases, 2.x
$Game = 'E:\Games\Grand Theft Auto VI\game_scarlett_master.exe'

# Two builds: the starting point and this branch
git clone https://github.com/foldedapples/chocolate C:\src\choc-base
git -C C:\src\choc-base checkout 760fbe27bb17d7322d460ccb6d577e99edb37cc6
git clone -b perf/fps-pacing https://github.com/foldedapples/chocolate C:\src\choc-perf
cargo build --release -p chocolate --manifest-path C:\src\choc-base\Cargo.toml
cargo build --release -p chocolate --manifest-path C:\src\choc-perf\Cargo.toml
$A  = 'C:\src\choc-base\target\release\chocolate.exe'
$B  = 'C:\src\choc-perf\target\release\chocolate.exe'
$AB = 'C:\src\choc-perf\tools\bench\ab.ps1'
$BE = 'C:\src\choc-perf\tools\bench\bench.ps1'
```

**Matched settings** for every comparison: frame generation off, uncapped, the same console.

```powershell
$Uncapped = @{ LARP_FRAME_RATE = '1000'; LARP_FRAME_GENERATION = 'off' }
```

**Step 1: is it CPU or GPU?** One setup that exposes the CPU limit (small render size), one at
your own resolution and settings. Compare `cpu_busy_p50_ms` with `gpu_busy_p50_ms` in the output.

```powershell
$CpuLimit = $Uncapped + @{ LARP_RESOLUTION = '1080p'; LARP_UPSCALER = 'dlss'; LARP_UPSCALER_SCALE = 'ultra performance' }
& $BE -Runner chocolate -RunnerExe $B -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -ExtraArgs '--console','series-x' -Preset 'cpu-limit: 1080p DLSS ultra perf, FG off' -Env $CpuLimit
& $BE -Runner chocolate -RunnerExe $B -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -ExtraArgs '--console','series-x' -Preset 'own: <your resolution, upscaler, RT>, FG off' -Env $Uncapped
```

Repeat with `-Route aim` and `-Route gpu-heavy`. Each run's folder holds the runner's log
(effective settings, `LARP_*` variables) and `summary.csv` (FPS, p99, 1% low, >50 ms, CPU and
GPU busy, peak RAM and VRAM). Read the limit as:
- CPUBusy ≈ frame time, GPUBusy well below: **CPU** (title workers or submission);
- GPUBusy ≈ frame time: **GPU**;
- both well below the frame time: **synchronization or a cap** (check the `frame rate` line and
  the F9 panel's frame waits);
- spikes with VRAM at the budget, or pipelines still being made in F9: **VRAM or compiles**;
- spikes only when entering new areas: **streaming**.

**Step 2: before and after**, three alternating rounds per route:

```powershell
foreach ($r in 'city-drive', 'aim', 'gpu-heavy') {
  & $AB -AExe $A -ALabel base -BExe $B -BLabel perf -GameExe $Game -Route $r -Seconds 90 -Rounds 3 `
     -PresentMon $PM -ExtraArgs '--console','series-x' -Preset 'own, FG off' -Env $Uncapped -TargetFps 60 -TargetP99Ms 16.7
}
```

**Step 3: each switch on its own**, same build, off (A) against on (B):

```powershell
# Denormal flush (this branch)
& $AB -AExe $B -ALabel keep -BExe $B -BLabel flush -BEnv @{ LARP_DENORMALS = 'flush' } -GameExe $Game -Route city-drive -Rounds 3 -PresentMon $PM -ExtraArgs '--console','series-x' -Env $Uncapped
# Thread placement across the 9950X3D's two CCDs: fast (V-Cache CCD) against free (all cores)
& $AB -AExe $B -ALabel fast -BExe $B -BLabel free -BEnv @{ LARP_CORES = 'free' } -GameExe $Game -Route city-drive -Rounds 3 -PresentMon $PM -ExtraArgs '--console','series-x' -Env $Uncapped
# Ray tracing: fast trace on against off (check the picture too)
& $AB -AExe $B -ALabel fasttrace -BExe $B -BLabel notrace -BEnv @{ LARP_RT_FAST_TRACE = '0' } -GameExe $Game -Route gpu-heavy -Rounds 3 -PresentMon $PM -ExtraArgs '--console','series-x' -Env $Uncapped
```

**Separate runs, reported on their own** (never in the main comparison):

```powershell
# Frame generation: rendered and generated FPS are reported apart
& $BE -Runner chocolate -RunnerExe $B -GameExe $Game -Route city-drive -Runs 3 -PresentMon $PM -ExtraArgs '--console','series-x' -Preset 'FG 2x' -Env @{ LARP_FRAME_RATE = '1000'; LARP_FRAME_GENERATION = '2x' }
# Caps for pacing: 60 and 90, p99 and spikes
foreach ($cap in '60', '90') { & $BE -Runner chocolate -RunnerExe $B -GameExe $Game -Route city-drive -Runs 3 -PresentMon $PM -ExtraArgs '--console','series-x' -Preset "cap $cap" -Env @{ LARP_FRAME_RATE = $cap } -TargetFps ([int]$cap - 2) -TargetP99Ms (1000 / [int]$cap * 1.5) }
```

**AmericasLauncher against direct:** start the game from the launcher, then

```powershell
& $BE -Runner chocolate -Attach chocolate.exe -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset 'launcher'
```

and compare that run's `run1-attached-cmdline.txt` and the log's `launch`/`environment`
lines with a direct run.

**Zip:** on the same PC, from `C:\src\choc-perf`:

```powershell
powershell -ExecutionPolicy Bypass -File tools\package\package.ps1
```

then follow `docs/RELEASING.md` step 2 (clean extraction to a path with spaces, `configure.cmd`,
`series-x.cmd`, `series-s.cmd`; set `frame_rate=90` in `options.ini` and check the `frame rate`
line says `90 (options.ini frame_rate)`).

## 6. Compatibility matrix

| Hardware / platform | Build | Launch | FPS measured | Notes |
|---|---|---|---|---|
| GitHub CI, Windows Server (x64) | yes (release) | — | — | workspace tests |
| GitHub CI, Linux + Wine | yes | tests only | — | |
| Linux container, Windows target | type-check only | — | — | standalone tests of the float mode, scripts parsed and dry-run |
| Ryzen 9 9950X3D, RTX 5070 Ti 16 GB, 32 GB, Windows 11 | **not yet** | **not yet** | **not yet** | first test system: commands above |
| RTX 3060 8 GB PC | not yet on this branch | — | — | earlier commit: 16–19 fps, GPU-bound |
| Intel CPU (hybrid P/E cores) | not tested | — | — | placement picks P cores by class at run time |
| AMD Radeon | not tested | — | — | AMD paths unchanged |
| Hybrid laptop (iGPU + dGPU) | not tested | — | — | LarpCity's adapter selection unchanged |
| Wine / Proton | CI tests only | — | — | unchanged |

## 7. Results

Fill in from `ab-medians.csv` and `summary.csv`. Report only numbers from runs.

| PC | Route | Setup | Build / switch | Avg FPS | 1% low | p99 ms | >50 ms | CPU busy p50 | GPU busy p50 | Peak RAM | Peak VRAM | Pass |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
