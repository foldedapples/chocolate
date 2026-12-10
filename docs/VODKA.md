# VODKA: source study and comparison

VODKA is a GPL-3.0-or-later CNF Larp fork by skuza-oss (https://github.com/skuza-oss/vodka).
Pins (verified 2026-12-10 against the tags):

| Ref | Commit | Notes |
|---|---|---|
| `v0.5.1` | `f57e5a4` | studied version; one commit after v0.5.0 (pacing and audio hotfix) |
| `v0.5.0` | `6185e40` | |
| `v0.4.15` | `7c48fd8` | 33 commits before v0.5.1; the stale-runner fix |
| `v0.4.14` | `e665d89` | shipped a stale runner |

**How its history relates to ours.** VODKA is not a branch of LarpCity `main`. Its root commit
`ce75e9b` imports a different CNF source drop ("upstream cnf src_3 (67a25de)"), and our base
`85b5b41` is not in its history. Its code therefore cannot be cherry-picked; every port is a
re-port by hand, with credit. VODKA's README credits, among others: VIctory, XCL, Darner
(TrustNo1), CNF-larp-GTA-6 (roystonfernz21), gamingwithhomie/larp, VI-Ultrawide (outcome),
MFG-Unlocker (dashdogy), OceanDrive (SpaYco), MiniXS (#482, the hybrid spin-sleep frame cap),
GIMZZY (the audio suite), DropItLikeItsHot, Boxon, and many larpcity/larp pull requests.

Where an idea started upstream, the table names the original. "VODKA-own" means the commit
carries no other credit.

## Comparison

"Ours" is Chocolate `main`. LC = LarpCity v1.3.0 (`f2d29fe`); Darner = `f8a651e`.

### 1. CPU render preparation

| Candidate | VODKA v0.5.1 path | VODKA commit(s) | Origin | Ours / LC / Darner | Prerequisites | Risk | Verifiable without the game |
|---|---|---|---|---|---|---|---|
| **Root constants: send only the changed span** | `crates/larp-gpu/src/draw.rs` `Sent::constants` | `9ac7af7` | VODKA-own | All three skip identical whole blocks only (ours `draw.rs` `Sent::constants`). **Ported to Chocolate** (`d6599bd`) | none; uses the existing per-list shadow `had` | low: no descriptor lifetime involved | ✅ unit tests (span and 10,000 randomized partial sends); in-game A/B with `LARP_ROOT_CONSTANTS_WHOLE=1` |
| Thin lists: cheap recording on the title thread, translation on workers, in-order submit | `crates/larp-gpu/src/list/thin.rs` (`Front::put`, `hand_over`, `Recording::run`, `translate`, `submitted`), `list/thin/adapt.rs`, `queue.rs` `execute` | `a6ec222`, `6d08b4d` (default on), `2d1dc51`, `9ac7af7` | ReVictory `victory_gpu::list::thin` (file header); larpcity/larp#3863 (jfm1894 named; not merged into larpcity `main`) | none in any of the three | `set_table_noted` split, table-fill lock hooks, back-list pool; ~2.3k lines re-ported | **high**: data-race and ordering surface | partly: ordering and waits by unit test; rendering needs the game |
| `OMSetRenderTargets` dedup | `draw.rs` `set_targets` (compares RTV/DSV records) | `a6ec222` | VODKA-own | ours `draw.rs` `set_targets`: no dedup | audit what else `set_targets` does in ours (layout and clear tracking) | low–medium | mostly (D3D12 test) |
| SRV cache (`byte_views`, ~2,500 views per frame) | `draw.rs` `view_entry` | `2d1dc51`, fix in `9ac7af7` | VODKA-own | none | per-list state reuse | **medium**: a cache hit skips `readable(...)`, so a barrier the title moved mid-list could be lost | partly |
| `own_table_cache` (skip re-staging a standing table) | `draw.rs` | `9ac7af7` | VODKA-own | none | standing-table fast path | **high**: keyed by place, not content, so an in-list table rewrite may serve stale entries | no |
| Submit split / early sends (`sendprep`) | `crates/larp-gpu/src/host/sendprep.rs` | `64253c8` | GIMZZY | none | thin lists | high | no |

**Counters.** VODKA logs `sendprep` groups, the thin-list A/B verdict and the held-queue depth
(`queue.rs` `WAITING_LEN`). It has no per-translator CPU time, no submitting-thread wait time and
no GPU idle-gap metric. Ours already has Tracy submit zones (`submitzones.rs`), `framewaits`,
`LARP_CARD_TIMES` (`cardzones.rs`) and `LARP_GPU_TIMING`: better GPU-side timing. Before any thin-list
work, add a submit-wait zone and translator CPU counters, then measure whether CPU preparation or
the GPU is the bottleneck on the target routes.

### 2. Async compute on one GPU

| Candidate | VODKA v0.5.1 path | Commit | Origin | Ours / LC / Darner | Risk | Verifiable without the game |
|---|---|---|---|---|---|---|
| Title compute queues on a real `D3D12_COMMAND_LIST_TYPE_COMPUTE` queue (default on, `LARP_ASYNC_COMPUTE=0` off) | `queues.rs` `async_compute`, `compute_type`; `host.rs` compute allocators and lists; `barriers.rs` `record` (layouts rewritten to compute-queue layouts, **graphics-only layouts replaced with COMMON**) | `fb9c548`, `6d08b4d` | VODKA-own; CHANGELOG claims "+14.2% city 1% lows" (not reproduced) | All three map the title's compute queues to a second **DIRECT** queue; cross-queue order through `ID3D12CommandQueue::Wait` from `Host::order`. Fence ordering is the same in VODKA; only the queue type differs | **medium–high**: the COMMON substitution is a layout mismatch (debug-layer errors, possible corruption) | partly: a debug-layer test of the rewritten barriers on a compute list |

Whether our two DIRECT queues already overlap on the GPU depends on the driver; measure with a GPU
timeline (PIX or Nsight) before porting. The GPU-2 offload stays a separate experiment
(SOURCE-MAP.md, "Dual-GPU").

### 3. Pacing and audio (the v0.5.1 hotfix)

`git diff v0.5.0 v0.5.1` touches seven code files; each undoes a v0.5.0 regression or ports one
LarpCity fix.

| Candidate | VODKA v0.5.1 path | Commit(s) | Origin | Ours | Risk | Verifiable without the game |
|---|---|---|---|---|---|---|
| Frame cap: sleep to 1.5 ms before the tick, then spin | `crates/larp-gpu/src/frame.rs` `sleep_then_spin`, `SPIN_MARGIN` | `7bb2154` (introduced), `a6ec222` (250 µs, the regression), `f57e5a4` (back to 1,500 µs) | MiniXS #482 (Androtim/MiniXS) | `frame.rs` `wait`: plain `std::thread::sleep` to an absolute tick (no drift) | low: up to 1.5 ms of one core per frame | ✅ `tools/pacing-bench` (results below) |
| Power throttling: `EXECUTION_SPEED` opt-out | `larp-hle/src/runtime.rs` `use_console_timers` | `aa9281b` | VODKA-own | ours opts out of `IGNORE_TIMER_RESOLUTION` only | very low | ✅ `GetProcessInformation` read-back |
| Submit and fence-landing threads: MMCSS "Games" on CPUs with more than 12 threads, otherwise `ABOVE_NORMAL` | `host.rs` `boost_mmcss_games` | `f57e5a4` (reverts `a89d025`) | MiniXS #482/#501 | NORMAL, no MMCSS | medium: priority inversion on 6-core CPUs (#501) | no |
| Audio (Opus, DSP reverb) at `HIGHEST`; the title's `TIME_CRITICAL` mixer passed through unclamped | `larp-hle/src/modules/apu.rs`, `dsp.rs`, `placement.rs` | `f57e5a4` | GIMZZY v3 audio suite | XMA decoder at NORMAL; no Opus/DSP threads; no priority clamp, so the v0.5.0 clamp bug cannot occur | low–medium | no |
| DirectStorage workers at `BELOW_NORMAL` | `larp-hle/src/modules/dstorage.rs` `work` | `f57e5a4` | VODKA-own | NORMAL | low–medium (streaming starvation is why `a6ec222` raised it) | no |
| 25 ms fence-wait safety net | `apps/larp/src/hooks.rs` `fence_wait_detour` | `f57e5a4` | larpcity/larp#5602 (`dc60746`, jstBRA) on #4477 (`25234f6`, ExzoTikStyle) | none; ours waits on events (`fence.rs`) | high: patches a fixed title address | no |

### 4. VRAM and shader correctness

| Candidate | VODKA v0.5.1 path | Commit | Origin | Ours / LC / Darner | Risk | Verifiable without the game |
|---|---|---|---|---|---|---|
| 8 GB "VRAM shield" | `cardmem.rs` `tight_budget`, `poolheap.rs` (skips the HIGH residency pin), `heaps.rs` `trim_idle_card_spare`, `texheap.rs` `select_block_size` | `43d60e8`; `f9be808` removed the cold-texture LOW hint | cites larpcity #4650 (no matching larpcity `main` commit found) | ours: `cardmem.rs` share-under-10-GiB plus Darner's 512 MB headroom (ported), no residency calls. LC v1.3.0: four-tier `residency.rs`. Darner: `smallcard.rs` | medium | unit tests only |
| Compile-memory throttle | `pipeline/make.rs` `wait_for_commit_headroom` (pause below 4 GiB commit headroom, resume at 6 GiB) | `5120b1b` (#129) | VODKA-own | ours: `make.rs` `drawn_commit_headroom_low` (4 GiB, keeps drawn pipelines). Darner: `compilemem.rs` + `memguard.rs` (adaptive, 256 MB–6 GiB) | medium | ✅ for the decision logic (pure functions) |
| Black objects on NVIDIA: `USER_ZERO` on every graphics-stage user-data read | `draw.rs`, `shader_cache.rs` (13 replacement shaders retired in 0.5.0) | — | larpcity/larp#2811 (`038c34e`, cafeoh; fixes #433), NVIDIA-gated, part of the cache key | LC: `main` only, not v1.3.0. Darner: has it. Ours: none | medium (shader recompile) | ✅ its larp-shader unit tests |
| RTX 50 white cutscenes (PR #142) | `larp-shader/src/emit/bitcode/opt.rs` `narrow_raw_loads`: keep trailing-lane trimming, stop moving loads to the first used lane | inside `968eb93` (v0.5.0) | @nuntax, VODKA PR #142 | **not applicable**: ours, LC v1.3.0 and Darner have no `narrow_raw_loads`. The bug is in VODKA's own optimizer | — | — |

PR #142 is not vendor-gated; on AMD the change only loses the leading-lane narrowing. It still
goes on our test plan (BENCHMARKING.md, "RTX 50 white cutscenes"), because the scene that showed
the bug is a good check for any future raw-load optimization on Blackwell / 610.x drivers.

### 5. FULL ZIP build verification

VODKA v0.4.14's `build-release.ps1` zipped whatever `vodka.exe` was in the target directory
without rebuilding it. The zip held a new launcher with an exe older than v0.4.12, so features
of 0.4.12–0.4.14 showed in the UI but did nothing. v0.4.15 (`9edb006`, `434e9d2`, `3fa1cdd`,
`7c48fd8`) embeds `VODKA_BUILD_ID` (commit plus timestamp), rebuilds both programs, and
requires exactly one matching id in the staged exes and in the exes read back from the zip.

**Chocolate** (`419def9`): `apps/chocolate/build.rs` compiles `CHOCOLATE_BUILD_ID` (the full
commit, `-dirty` for uncommitted changes) into the exe, and `chocolate --version` prints it.
`tools/package/package.ps1` writes it and the exe's SHA-256 to `BUILD.txt`. It fails when the
staged exe, or the exe extracted back out of the final zip, names another build or differs in
bytes. `bin\configure.ps1` repeats the check on the user's machine (exit 6), which catches a
partly extracted update. Checked here: packaging an old exe with `-SkipBuild` after a new commit
fails; configure refuses a mismatched `BUILD.txt`. The zip's SHA-256 is published beside it, and
`BUILD.txt` carries the exe's own SHA-256. AmericasLauncher's layout and contract are unchanged.

## Pacing measurements (this PC, no game)

`tools/pacing-bench` runs the frame cap's wait against absolute ticks with 6 ms of work per
frame and `timeBeginPeriod(1)`, as the runner does. It compares our plain sleep with VODKA's
sleep plus a 1.5 ms spin, with no load, with half the logical CPUs busy and with all of them
busy. Ryzen 5 5600X (6c/12t), Windows 11 26300, Rust 1.98.1.

Second run, 480 frames per cell (the first, 240-frame run agreed):

| CPU load | Cap | Wait | Late p50 / p99 / max (µs) | Frame time p99 (ms) |
|---|---|---|---|---|
| none | 30 | sleep (ours) | 270 / 533 / 706 | 33.77 |
| none | 30 | sleep + spin | 0 / 0 / 10 | 33.33 |
| none | 40 | sleep (ours) | 263 / 533 / 656 | 25.42 |
| none | 40 | sleep + spin | 0 / 0 / 7 | 25.00 |
| none | 60 | sleep (ours) | 251 / 522 / 566 | 17.07 |
| none | 60 | sleep + spin | 0 / 0 / 14 | 16.67 |
| 6 of 12 threads | 30 | sleep (ours) | 284 / 609 / 806 | 33.78 |
| 6 of 12 threads | 30 | sleep + spin | 0 / 0 / 6 | 33.33 |
| 6 of 12 threads | 40 | sleep (ours) | 283 / 524 / 801 | 25.42 |
| 6 of 12 threads | 40 | sleep + spin | 0 / 0 / 35 | 25.00 |
| 6 of 12 threads | 60 | sleep (ours) | 271 / 517 / 5,038 | 17.08 |
| 6 of 12 threads | 60 | sleep + spin | 0 / 2 / 30 | 16.67 |
| 12 of 12 threads | 30 | sleep (ours) | 627 / 2,701 / 7,495 | 35.46 |
| 12 of 12 threads | 30 | sleep + spin | 0 / 2,317 / 5,087 | 35.21 |
| 12 of 12 threads | 40 | sleep (ours) | 622 / 3,197 / 9,588 | 27.45 |
| 12 of 12 threads | 40 | sleep + spin | 0 / 2,519 / 7,880 | 26.91 |
| 12 of 12 threads | 60 | sleep (ours) | 789 / 3,331 / 5,663 | 19.14 |
| 12 of 12 threads | 60 | sleep + spin | 0 / 2,620 / 4,238 | 18.87 |

The spin costs about 1.3–1.7 ms of one core per frame when the CPU has room (one cell read
3.3 ms). `GetThreadTimes` counts in scheduler ticks, so this figure is approximate, and the
fully loaded cells, which read 0, are not usable.

**What this shows.**
- With CPU to spare, our cap wakes about 0.27 ms late (p99 about 0.5 ms). It does not drift,
  because ticks are absolute, so average FPS is unaffected. The spin removes the lateness.
- With every core busy, which is the lower-end, CPU-bound case the 40 FPS target is about, both
  methods wake 2.3–3.3 ms late at p99. The spin improves p99 by only 0.4–0.7 ms there, and the
  core it spins on is one the game's own threads want.
- This matches VODKA's reasoning for going back from 250 µs to 1,500 µs: Windows sleep overshoots
  by about 0.5 ms here, more under load.

**Decision: not adopted yet.** The gain is under 1 ms of p99 against a 25 ms budget, and the cost
lands on the machines the target is for. It is worth an in-game A/B at 30/40/60 caps on a 6-core
CPU (BENCHMARKING.md, "Frame cap"): if PresentMon shows the cap's lateness in p99, port VODKA's
`sleep_then_spin` with its 1,500 µs margin behind a switch.

## What we did and did not adopt

- **Adopted:** root constants sent by changed span (low risk; unit-tested; counted, with an
  off switch). The build-id check, written for our packaging with VODKA v0.4.14 as the lesson.
- **Measured, not adopted yet:** the frame-cap spin tail (see the measurements above and the
  decision there).
- **Not adopted; need in-game A/B first:** thread priorities and MMCSS, DirectStorage priority,
  `USER_ZERO` (#2811), the VRAM shield, `OMSetRenderTargets` dedup, the SRV cache.
- **Separate high-risk projects:** thin lists (and `sendprep`), async compute on a compute-type
  queue.
- **Not applicable:** PR #142's optimizer fix, the 25 ms fence-wait net.

VODKA's published FPS gains (for example "+27% city CPU", "+14.2% city 1% lows") are its own
claims. None is used here until reproduced with BENCHMARKING.md's matched settings.
