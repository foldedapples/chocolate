# Development backlog

The work still to do, by priority, with the evidence behind each item. Pinned 2026-12-11:

| Tree | Commit |
|---|---|
| Chocolate `main` | v0.1.0-alpha.11 |
| LarpCity `main` | `540346c1` |
| VODKA | `v0.5.5` (`8c65543`) |
| Darner | tyr0nsur/Darner `57764a64` |
| Menyoo DX12 | joeplenty/menyoo-dx12 `5169059` (plugin SDK only; its menu core is not public) |

Everything below was found by reading source. **Nothing was run in the game or measured on
hardware.** Speed items need a before/after with [`tools\bench\bench.ps1`](../BENCHMARKING.md)
before they land (AGENTS.md). "Done" items are in the [changelog](../../CHANGELOG.md).

## Done in v0.1.0-alpha.10 and alpha.11

- Record set guard (Darner): heap corruption from the title's 16-bit record-set capacity.
- 20 LarpCity crash and correctness fixes (xmem, RT meshlets, heap-growth OOM retry, the
  crash handler's decoding, the COPY_SOURCE barrier, descriptor rings, DirectStorage ranges,
  storage and saves, texture layouts, 3D mips, the PE loader, temp files, a handle leak).
- Shader replacements the driver refuses fall back to the translation from the next start.
- Chocolate Menu: no stack overflow from a deep settings file; a bad settings file is kept
  aside; saves flushed; pack files read once.
- XMA underrun and slow-pass counters (`XMA audio:` line).
- `pc-setup`, `recommend --profile`, the compatibility matrix and its playability ladder.

## P0: crashes, corruption, broken rendering

| Item | Source | Effort | Risk | Validation |
|---|---|---|---|---|
| LarpCity `2447376c` follow-up `3bd694ac` (split submit scopes around copies) | LarpCity | M (+750) | medium | its tests; play: phone photos, map |
| DLSS refusal leaves a frozen picture behind a live UI: draw a plain upscale instead | Darner `crates/darner-gpu/src/upscale_fallback.rs` (Chocolate `crates/larp-gpu/src/dlss.rs` returns) | M (~300) | low | an output size NGX refuses |
| Driver compiler out of memory (`ptxas fatal`) ends the process: gate compiles on commit headroom | Darner `memguard.rs`, `compilemem.rs` (Chocolate gates only kept pipelines, `pipeline/make.rs`) | L (~1.1k) | medium | 8 GB card, cold cache |
| Water tiles lost on 32-lane hosts (hash `1aa247ed3653b616` to `LanePairs`) | Darner branch `port/pr-700` | XS | medium (shader cache) | water on NVIDIA, AMD, Intel; wave32 and wave64 |
| Wave64-on-wave32 shader faults: `ca056094`, `5abd782a`, `ddeceb8c`, `ee93df2d`, `2d9f0628`, `1b239079`, `5f05d69b` | LarpCity | M | medium (retranslation) | their tests; DXIL diff; play |

## P1: frame pacing, stutter, audio, memory

| Item | Source | Effort | Risk | Validation |
|---|---|---|---|---|
| No same-frame full wait for a pipeline still compiling (hitches) | LarpCity `ebd92b72` (6 prerequisites, conflicts with Chocolate's `make.rs`) | L | high | p99 and spikes over 50 ms, cold and warm cache |
| The XMA heap's lock is held across zero-filling and page locking; the decoder waits on it per block | `crates/larp-hle/src/modules/audio.rs` `heap_alloc` | S | low-medium | the new underrun count while a sound bank loads |
| XMA decode-ahead and an immediate refill on read | VODKA `audio.rs` (`fill_block`, `advance_read`) | M | medium (phone-audio carry) | underrun count before/after |
| XMA decoder priority (HIGHEST and MMCSS "Pro Audio") | VODKA `raise_for_audio` | S | low-medium on 4-6 cores | underrun count under load |
| Opus decode under the APU connection lock blocks result polling | `crates/larp-hle/src/modules/apu.rs` `XApuEnqueueCommand` | M | medium | phone calls; underruns |
| Title fence wait may sleep the full 25 ms when a list's write moves the fence | `apps/chocolate/src/hooks.rs` fence detour (`TIMEOUT_HITS` already logged) | S to check | — | read `TIMEOUT_HITS` in a log first |
| Title thread priorities (streaming pager starved) | Darner `title_priority`, `host/priority.rs` | M | medium (inversion) | load times; p99 |
| Relay and lander thread priority | VODKA `boost_mmcss_games` | S | low-medium | p99 under background load |
| Frame wait overshoot: sleep then spin the last 1.5 ms | VODKA and Darner `sleep_then_spin` | S | low (a core's 1.5 ms) | frame-time spread with a cap |
| `PLACED_TEXTURES` grows for the whole run | `crates/larp-gpu/src/resource.rs` | M | medium | the 60 s memory line over an hour |
| Mmap'd pipeline catalogs | LarpCity `0427db34` | M | medium | start time, RAM |

## P2: optimization and compatibility

| Item | Source | Effort | Risk |
|---|---|---|---|
| Pick the GPU that runs the game (hybrid laptops) | Darner `adapter.rs` | S | low |
| libdeflate before zlib-rs for DirectStorage | Darner `inflate_fast.rs` (new C dependency) | M | low-medium |
| AVX2 BCPack decoder | LarpCity `79781057` | L | low |
| Allocation per submission and per present (`lists`/`firsts`, barrier vectors) | `crates/larp-gpu/src/host.rs`, `barriers.rs` | S | low |
| Decoder thread wakes every 2 ms with nothing to do | `audio.rs` decoder loop | S | low |
| `LARP_SL_BUFFERS` default 4 vs VODKA's 2 (DLSS-G pacing) | VODKA v0.5.2 | XS | low, measure first |
| Remaining LarpCity commits (about 85, most clean) | [audit table](#larpcity-commits-not-yet-in-chocolate) | — | per commit |

## P3: menu, tools, polish

| Item | Source | Effort |
|---|---|---|
| Menu: a closed-menu fast path (no allocation per input poll) and a whole-menu off switch | menu audit (`gameinput.rs`, `trainer/menu.rs`) | S |
| Menu: file work off the input thread (saves, first open, pack import) | `trainer/menu.rs`, `trainer.rs` | M |
| Menu: pack writes by temp file and rename; import keeps the old pack until the new one is in | `trainer/packs.rs` | S |
| Menu: page keys repeat and speed up while held | `trainer/menu.rs` | S |
| Menu: `catch_unwind` around input and painting | `trainer.rs`, `overlay/side.rs` | S |
| Per-frame CSV of where each frame's time went | Darner `bench.rs`, `frame_log.rs` | L |
| Audio rows in the F9 panel (underruns, slow passes) | `overlay/perf.rs` + `audio::underrun_counts` | S |
| Runner PR for AmericasLauncher (install, update, save isolation, presets, runtimes, Play/Stop) | AL `d835199` VODKA runner | M, in AL's repo |

## LarpCity commits not yet in Chocolate

At `540346c1`, 118 commits follow Chocolate's base `c3a4c820`. 20 are in alpha.11. In a trial,
89 of the 118 cherry-picked cleanly on their own and 7 conflicted in series (`013fcd68`,
`19200f0c`, `f331b99e`, `f882d559`, `443a1fa7`, `fc99aeea`, `960c8013`). Skip: Proton docs
`5160667b`, pr-groups `19200f0c` (tool removed), CI `df2b8e0f` and `1b8f2cd5`, XDG paths
`3adbf390`, milestone docs `f5b97f66`, empty `d62a65b6`.
