# Benchmark protocol: Kestrel vs stock CNF, Darner f8a651e, LarpCity v1.3.0

## Acceptance target (same-quality runs only)

For each warm-cache route, every one of at least three runs must meet both:
- average **rendered** FPS ≥ 35;
- p99 frame time ≤ 28.6 ms.

Also report for every run:
- 1% and 0.1% lows;
- the number of frames over 50 ms;
- sustained drops (seconds in a row below 35 FPS).

`tools\bench\bench.ps1` computes all of these. Rendered FPS excludes generated frames, using
PresentMon 2.x's `FrameType`.

## Matched settings (identical across all four runners)

Use the same `settings.ini` values for every runner and record them as `-Preset`:
- output resolution;
- upscaler and its mode/scale (or the title's TAA);
- texture detail;
- the title's quality options (shadows, lighting, reflections, LOD).

Keep these fixed:
- **frame_generation = Off**;
- frame cap high enough not to bind (`LARP_FRAME_RATE=1000`, or the highest the runner accepts);
- dynamic resolution off;
- no `--stream-budget` / `--card-budget` (they lower mip residency, which is a quality change);
- the same Series S/X console option.

Lower-quality presets are reported in a separate table and never count toward the target.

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
$B    = 'C:\src\kestrel\tools\bench\bench.ps1'
$Q    = 'matched: 1920x1080, DLSS Quality, textures High, FG off'
```

Run each warm-cache route on each runner:

```powershell
& $B -Runner cnf-stock       -RunnerExe C:\src\cnf-stock\target\release\larp.exe         -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000' }
& $B -Runner larpcity-v1.3.0 -RunnerExe C:\src\larpcity-v1.3.0\target\release\larp.exe   -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000'; LARP_CACHE_DIR = "$env:LOCALAPPDATA\larpcity-130\cache" }
& $B -Runner darner          -RunnerExe C:\src\darner\target\release\darner.exe          -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q
& $B -Runner kestrel         -RunnerExe C:\src\kestrel\target\release\kestrel.exe        -GameExe $Game -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q -Env @{ LARP_FRAME_RATE = '1000' }
```

Repeat with `-Route camera-turns|aim|pause-map|gpu-heavy`.

Cold-cache startup:

```powershell
& $B -Runner kestrel -RunnerExe C:\src\kestrel\target\release\kestrel.exe -GameExe $Game -Route startup -ColdCache -Seconds 120 -PresentMon $PM -Preset $Q
```

Launcher vs direct: start the same runner from AmericasLauncher, then attach.

```powershell
& $B -Runner kestrel -Attach kestrel.exe -Route city-drive -Runs 3 -Seconds 90 -PresentMon $PM -Preset $Q
```

Compare `run*-attached-cmdline.txt` and Kestrel's startup `environment` lines with the direct run.
Any difference is a launcher override; resolve it before you compare FPS.

## Finding the cause of slow frames

Use Kestrel's own diagnostics build, which has frame reports and stall logs:

```powershell
Set-Location C:\src\kestrel
cargo build --profile diag -p kestrel --features diagnostics
```

Or build with Tracy zones:

```powershell
cargo build --profile tracy -p kestrel --features tracy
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

## Results tables to fill in

| Runner | Commit | Route | Run | Avg FPS | p99 ms | 1% low | >50 ms | Drops | Pass |
|---|---|---|---|---|---|---|---|---|---|

Record the CPU, RAM, GPU/VRAM, driver, resolution and preset for each machine; `bench.ps1`
writes these to `meta.json` automatically.
