# Compatibility matrix

What each runner was seen to do on real hardware, route by route. Every cell is filled from
[`tools\bench\bench.ps1`](../BENCHMARKING.md) runs (three per route, matched settings: same
save and start point, frame generation off, dynamic resolution off, the same console profile,
warm cache) and from playing the route. There is no overall percentage: a cell says what
happened, and a runner is not called better until its cells are.

**Status: nothing below has been run yet.** Every cell reads *not tested*.

## Playability ladder

Each runner and machine gets exactly one rung, the highest whose every condition was seen in a
recorded run (log and route named). A rung is never given on reports alone.

| Rung | Condition |
|---|---|
| 0. Does not boot | the process exits or hangs before the first picture |
| 1. Boots | a picture (logo, loading screen), no menu |
| 2. Reaches menus | the title menu takes input |
| 3. Loads into gameplay | a save loads and the player moves |
| 4. Partially playable | some missions finish; a blocker (crash, softlock, missing draw that hides the way) is known |
| 5. Mostly playable | missions finish in a row; problems are cosmetic or have a workaround |
| 6. Fully playable | every behaviour row below *works* on the machine, including a one-hour session and save/reload |
| 7. Story completed | the story played to its end on this build, missions listed |

| Runner | Machine A | Machine B |
|---|---|---|
| chocolate | not rated | not rated |
| chocolate-candidate | not rated | not rated |
| vodka-v0.5.5 | not rated | not rated |
| vodka-v0.5.4 | not rated | not rated |

## Runners (pinned)

| Label | Build | Notes |
|---|---|---|
| `chocolate` | the alpha under test, from its FULL zip (record the tag) | |
| `chocolate-candidate` | the VODKA-based candidate, if one exists (record the commit) | see [vodka-candidate.md](vodka-candidate.md) |
| `vodka-v0.5.5` | skuza-oss/vodka `8c65543` | NVIDIA RTX only |
| `vodka-v0.5.4` | skuza-oss/vodka `901ec6c` (GTA6Port reference) | NVIDIA RTX only |

## Hardware

| Machine | GPU (VRAM) | Driver | CPU | RAM | OS | Display mode |
|---|---|---|---|---|---|---|
| A | RTX 5070 Ti (16 GB) | not recorded | Ryzen 9 9950X3D | not recorded | Windows 11 | not recorded |
| B | a 6–8 GB card, e.g. RTX 3060 8 GB | not recorded | not recorded | not recorded | not recorded | not recorded |

`bench.ps1` writes the exact values next to every CSV; copy them here.

## Per route

One table per machine. Each FPS cell holds the median of three runs: `avg / 1% low / p99 ms /
frames over 50 ms`. **Rendered** frames only; with frame generation on (separate table, never
counted toward the target) the displayed FPS goes beside it.

Targets: machine B at least 30 FPS with p99 at or below 33.3 ms; machine A 60 FPS or more.

### Machine A

| Route | chocolate | chocolate-candidate | vodka-v0.5.5 | vodka-v0.5.4 |
|---|---|---|---|---|
| startup (cold cache, time to control) | not tested | not tested | not tested | not tested |
| city-drive | not tested | not tested | not tested | not tested |
| camera-turns | not tested | not tested | not tested | not tested |
| aim | not tested | not tested | not tested | not tested |
| pause-map | not tested | not tested | not tested | not tested |
| gpu-heavy | not tested | not tested | not tested | not tested |

### Machine B

Same routes and columns as machine A: not tested.

## Behaviour (both machines)

Write *works*, *works with …* (what was seen), *fails: …* (what, with a log), or *not tested*.

| Check | chocolate | chocolate-candidate | vodka-v0.5.5 | vodka-v0.5.4 |
|---|---|---|---|---|
| Startup to control, warm cache | not tested | not tested | not tested | not tested |
| Aiming (camera, reticle, recoil) | not tested | not tested | not tested | not tested |
| Driving, 10 minutes | not tested | not tested | not tested | not tested |
| Cutscenes (picture, lip sync, audio drift) | not tested | not tested | not tested | not tested |
| Map transitions and fast travel | not tested | not tested | not tested | not tested |
| Save, quit, reload | not tested | not tested | not tested | not tested |
| One-hour session (memory, hitches, audio) | not tested | not tested | not tested | not tested |
| Audio: crackle, dropouts, missing voices, phone calls | not tested | not tested | not tested | not tested |
| Picture against the console (shadows, lighting, reflections, colour) | not tested | not tested | not tested | not tested |
| Shader replacements: none refused, stock used where one fails | not tested | n/a | n/a | n/a |
| `pc-setup` readings match the PC | not tested | n/a | n/a | n/a |

Missions played: record each by name with the route, so a later run can repeat it.
