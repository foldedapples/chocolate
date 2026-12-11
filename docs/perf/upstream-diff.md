# Speed: what the neighbours have that Chocolate does not

Pinned 2026-12-11. **Nothing here was measured and nothing was ported.** This is a reading of
three source trees, made to decide what to measure first. AGENTS.md declines speed changes
without before/after numbers, and the machine this was written on has no game and no GPU.

## Pins

| Tree | Commit | Note |
|---|---|---|
| Chocolate `main` | `0806d25c4b8d632902e69001b8b307e63529a9df` | v0.1.0-alpha.6's code |
| VODKA `v0.5.5` | `8c65543e1b02bdb7c3c84e28a6f285f5685c7121` | one squashed commit over v0.5.4 (`901ec6ca`): 39 files, +3995 −220 |
| LarpCity `main` | `2447376c3800e553599b5b6ec4f2ad8c5fa2e3d9` | 2026-12-11 17:21 UTC; 110 commits past the last one in Chocolate (`c3a4c820`) |

VODKA v0.5.4 to v0.5.5 changed none of deferred lists, descriptor reuse or residency. Its speed
items in that step are the warm pipeline manifest, which Chocolate already has through
LarpCity, and a fix to an optimizer pass only VODKA has.

## Candidates, in the order to measure

| # | Change | From | In Chocolate | Size and risk | Helps |
|---|---|---|---|---|---|
| 1 | BCPack decoder with AVX2 paths (#4764) | LarpCity `79781057` | no | clean cherry-pick; chosen at run time by CPU (AVX2 + POPCNT; BC7 fast path needs BMI2), scalar path kept; no switch | texture streaming hitches, load time |
| 2 | Pipeline-wait fix (#1642) | LarpCity `ebd92b72` | no | conflicts in `draw.rs`; matters mostly with `LARP_PIPELINE_WAIT_MS` set | hitches while pipelines compile |
| 3 | Residency: compact 32 MiB texture-heap block, trim of idle spares | VODKA | mostly (Chocolate's `residency.rs` is the broader one) | about 60 lines | low-VRAM soak |
| 4 | Descriptor reuse caches in `draw.rs` (`byte_views`, `own_table_cache`, `last_list_view`) | VODKA | partly | medium; a stale view is a wrong picture, so it needs a switch and screenshots | CPU-bound frame rate |
| 5 | Deferred command lists (`list/thin.rs`, about 2,200 lines) | VODKA | no | large; two new switches (`LARP_DEFER_LISTS`, `LARP_THIN_THREADS`) | CPU-bound frame rate |

Only 4 and 5 aim at rendered frame rate when the CPU is the limit, which it is on an
RTX 5070 Ti at the console presets. Merging all of LarpCity `main` conflicts in four files and
brings 11 commits that touch shaders, so it probably empties the shader cache (not checked);
it is a release of its own, not one of these steps.

`perf/fps-pacing` (PR #1) holds four commits not on `main`: opt-in `LARP_DENORMALS` flush,
the launcher's 1 to 1000 frame-rate range, and bench notes. Unmeasured as well.

## How to measure (on the RTX 5070 Ti / Ryzen 9 9950X3D)

Same title build, save, route, resolution, preset and cache state (second run after a warm-up)
for both sides; frame generation off; Chocolate Menu closed and no pack played.

```powershell
& tools\bench\ab.ps1 -AExe <base>\chocolate.exe -ALabel base -BExe <new>\chocolate.exe -BLabel new `
  -GameExe <game exe> -Route city-drive -Seconds 90 -Rounds 3 `
  -PresentMon C:\Tools\PresentMon-2.3.0-x64.exe -ExtraArgs '--console','series-x' `
  -Preset 'own, FG off' -Env @{ LARP_FRAME_RATE='1000'; LARP_FRAME_GENERATION='off' }
```

Routes: `city-drive` (busy city driving), `aim` (repeated aiming), `gpu-heavy`, and a
30-minute soak with the card's memory held low (`-Seconds 1800 -Rounds 1`). Then, separately:
start-up time, frame generation on, and Nova Flare played with flight on.

The scripts report average rendered FPS, 1% and 0.1% lows, p50/p95/p99 frame time, frames over
50 ms, CPU-busy and GPU-busy p50/p99, generated-frame count, and peak RAM and VRAM. They do
not yet: time start-up, tell generated frames apart per frame (PresentMon
`--track_frame_type`), report CPU/GPU wait, or sample memory over time; routes are driven by
hand. `ab-medians.csv` leaves out the 0.1% low and the generated-frame count.

A port lands alone, behind its fallback, with the table of medians for base and head from
alternating runs on that machine, and a pair of screenshots when it can change the picture.
