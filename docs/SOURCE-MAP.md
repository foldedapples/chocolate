# Source map and port plan

Pinned sources (2026-12-10):

| Project | Repository | Ref | Commit |
|---|---|---|---|
| Original CNF Larp (our base) | larpcity/larp | `v1c2a608-stock-original` | `85b5b41` |
| LarpCity (benchmark reference) | larpcity/larp | `v1.3.0` | `f2d29fe` |
| LarpCity main (for later ports) | larpcity/larp | `main` | `2344b09` |
| Darner | tyr0nsur/Darner | `main` | `f8a651e` (release tag `v2026.12.02.02` → `fa84f7e`) |
| AmericasLauncher | isaac-btw/AmericasLauncher | `main` | `62134d8` |
| VODKA | skuza-oss/vodka | `v0.5.1` | `f57e5a4` (also `v0.5.0` → `6185e40`, `v0.4.15` → `7c48fd8`) |

**How the histories relate.**
- Stock `85b5b41` is the root commit of LarpCity's `main`. LarpCity v1.3.0 is that root plus
  828 commits, so every LarpCity feature below can be ported as a cherry-pick of a specific
  commit, rather than a rewrite.
- Darner's NOTICE.md names LarpCity `main` at `0fb659f` (v1.3.0 + 38 commits) as its base.
  Matching lines suggests it also carries six later LarpCity commits: `dc60746` (#5602),
  `a0820f3`, `d4592b3` (#5490), `0605797` (#5399), `40f252a` (#5324) and `f42ed23` (#4945).
  This matching is heuristic.
- VODKA has its own history (root `ce75e9b`, a different CNF source drop) and does not contain
  `85b5b41`. Its changes are re-ported by hand with credit. The full study, with code paths,
  origins, risks and what was adopted, is in [VODKA.md](VODKA.md).
- So a Darner feature is either Darner's own work (it has a CARRY.md row and no LarpCity
  commit) or inherited from LarpCity. An inherited feature must be ported from its LarpCity
  commit, never through Darner, or the same subsystem gets pulled in twice.

## The stock path, file by file

| Stage | File, function |
|---|---|
| Start, settings | `apps/chocolate/src/run.rs` `run`, `effective_settings`; `crates/larp-core/src/config.rs` `Config::load` (`LARP_CACHE_DIR`, `LARP_DATA_DIR`, `LARP_GAME_DIR`) |
| Open the title's exe | `crates/larp-loader/src/prepare.rs` `prepare`; `crates/larp-loader/src/windows.rs` `load`, `load_title_dlls` |
| Compatibility layer | `crates/larp-hle` `HleResolver`, `HostPolicy` (bound in `run`); title settings `crates/larp-game/src/settings.rs` and `crates/larp-hle/src/settings.rs` |
| Shader translation | `crates/larp-shader/src/emit/mod.rs` `translate`; replacements `crates/larp-gpu/src/shader_replace.rs` `open` (needs `shader-replace\` beside the exe) |
| Pipeline (PSO) creation | `crates/larp-gpu/src/pipeline/make.rs` `make`, `make_here` |
| Command submission | `crates/larp-gpu/src/host.rs` `submit` (≈ line 8448); `ExecuteCommandLists` ≈ line 6074; per-submit sweeps `host.rs` `sweep`, `descriptor/stage.rs` `sweep` |
| Memory residency | `crates/larp-gpu/src/cardmem.rs` `look`, the budget model; `crates/larp-gpu/src/mips.rs` `Store::trim`, which drops textures the title has released |
| Archive streaming | `crates/larp-hle/src/modules/dstorage.rs` `open_file`, `execute`, `read_from`, `work`; timers in `dstorage/stats.rs` |
| Frame pacing | `crates/larp-gpu/src/frame.rs`, `framewaits.rs`; host frame `host.rs` `frame` (≈ 11918) |
| Presentation | `crates/larp-gpu/src/host.rs` `present` (≈ 12277); frame generation `dlssfg.rs` `present` |
| Input | `crates/larp-hle/src/modules/gameinput.rs`: keyboard polled with `GetAsyncKeyState` (≈ 1499), and the SDL pad thread `gameinput/sdl.rs` (`SDL3.dll`) |

## What the source confirmed, with upstream commits

| # | Finding | Upstream commit | In v1.3.0 | In Darner | Darner's own? | Depends on |
|---|---|---|---|---|---|---|
| 1 | All archive reads queue on one synchronous file handle per archive. **Ported** (`df25d701`) | #3951, squash `447b9cb` (branch commits `b624246`…`9967897`, aptenstudio; merged by Dr.Jumbled). Later fix `45a1509` (#5461) is not in v1.3.0 | yes | yes | inherited | none |
| 2 | Small cards have no headroom under Windows' budget. **Ported, guard only** (`6143118d`) | Darner `smallcard.rs`, CARRY.md row 2 | — | yes | own | cardmem (stock) |
| 3 | The descriptor stage sweep runs whole, under the submit lock | #3986, squash `e33e369` (Zeref) | yes | yes | inherited | its patch does not apply to stock: it needs the `stage.rs` history between them, including `97bf394` |
| 4 | Graphics PSOs are dropped and rebuilt; a commit-headroom guard | `0ef11a7` (v1.1.11), with `edb3dfe` (#1438) and `832d188` (#1313) | yes | yes | inherited | introduces the 4 GiB guard that 7, 11 and Darner's memory guard rely on |
| 5 | Compile workers do not boost the maker a draw waits on | `ecbd66e` (#2007) | yes | yes | inherited | the same commit carries the warm-manifest cache key (9) |
| 6 | DirectStorage: worker count capped by RAM, below-normal priority, no head-of-line blocking | `a9a94f5` (#1549); staging budget from `6ad6d87` | yes | yes | inherited | the bypass is bounded by `6ad6d87`'s staging budget |
| 7 | Residency priorities | `6308c71` (#1450) | yes | yes | inherited | `heaps`, `host`, `resource.rs` |
| 8 | Small owned copies in placed heaps | `45ea36c` (#1717) | yes | yes | inherited | `shadow.rs` |
| 9 | Shader and pipeline cache keys: what each scopes on | `459db13` (#376) adapter, driver and PIX; `3a4c0c7` (#1858) sampler places; `ecbd66e` (#2007) warm manifest; `70807aa` (#2206) `GENERATION=1`; `4a6c376` no version in the translator key; `93f0489` (#3683) and `03fc817` (#3875) per-program feature digests | yes | yes | inherited; Darner adds post-fx keying (CARRY row 5) | in this order; `70807aa` needs `3a4c0c7` |
| 10 | Compile memory guard during prewarm | Darner `compilemem.rs` + `memguard.rs`, CARRY row 11 | — | yes | own | 4 (the 4 GiB floor), and `Pending::defer` in `make.rs` |
| 11 | A quad-mask variant holds the title's frame | `d241fd1` (#1640) | yes | yes | inherited | `8a945e6` (#1277), 4, and prewarm `19d6bdb` (#970) |
| 12 | View table ownerless cap | `97bf394` | yes | yes | inherited | none |
| 13 | Frame pacing | `frame.rs` is unchanged in LarpCity except a refactor (`0e17413`). Real pacing work: `ba5dd55`, `888c82e`, `ffa799b`, `42f4ed8` (#503); after v1.3.0, `ef2e77c` (#5629) and `278c845` (#5673) | partly | Darner has its own capped clock (`DARNER_FRAME_RATE`) and `refreshpace.rs` | mixed | — |
| 14 | The aiming hitch | No commit or doc in LarpCity names a cause; it may only be in GitHub issues. Darner CARRY.md lists late-arriving textures causing short freezes as a known base issue | — | — | — | measure: dstorage waits and pipeline compiles while aiming |
| 15 | Fence-wait spin | `25234f6` (#4477), after v1.3.0; Darner's 25 ms timeout from `dc60746` (#5602) | no | yes | inherited | — |
| 16 | Darner-only: copy-back skip `wcnoback.rs`, helper priority `host/priority.rs`, `refreshpace.rs`, per-frame CSV `bench.rs`, adapter pick `adapter.rs` (one GPU) | — | — | yes | own | `wcnoback` hooks `Shadow::gpu_writes`; `bench.rs` uses `remote.rs` |

**Lag sources found in stock** (from source reading):
- There is no mouse input at all, so high mouse polling rates cannot cause lag in stock.
- The keyboard is polled every 8 ms, taking several mutexes.
- The SDL pad thread ticks every 1 ms.
- Pads keep driving the title while its window is unfocused.
- A key that maps to a pad button reaches the title both as a key and as a pad input
  (duplicate input).
- The launcher can override settings in ways that conflict; see LAUNCHER.md.

**What this phase added for measuring them:**
- The `dstorage-stats` build feature: per-request read, inflate, unpack, write and store time,
  plus queue and status waits, every 5 s in a release build.
- `file readers opened`, which counts the per-worker handles from finding 1.
- The memory line now shows shared GPU memory in use and the small-card headroom.
- Every run prints its command line, where each folder came from, and every `LARP_*`
  variable; the scripts print where each option came from.
- Stock's Tracy zone `submit: sweep` measures finding 3.

## Port order

Each port is one commit, cherry-picked from the commit above where possible, carrying a
`Ported-from:` line. It is taken only after the measurement in its row shows a problem.

| Priority | Port | Why now | Measure first |
|---|---|---|---|
| done | 1 (#3951) | serialized reads are the clearest streaming bottleneck | dstorage waits and traversal hitches on city-drive |
| done | 2 (smallcard guard) | low-VRAM cards are the target | shared memory in use, kept-texture drops, A/B with `LARP_SMALL_CARD_HEADROOM_MB=0` |
| 1 | 4 (keep drawn PSOs) | removes rebuild stalls when the camera turns; 10 and 11 need it | pipeline creations per second while turning |
| 2 | 5 + 9 (#2007, then #376, #1858, #2206, `4a6c376`) | one pass through the cache key, not two | first-launch vs warm compile counts; no stale blobs after a driver change |
| 3 | 3 (#3986) | only if `submit: sweep` shows up in slow frames | Tracy, camera-turns route |
| 4 | 6 (#1549 + `6ad6d87`) | together with 1 for streaming | dstorage queue waits after 1 |
| 5 | 10 (Darner compile-memory guard) | prewarm only at first; gameplay deferral needs a draw-correctness check | commit charge during prewarm on 16 GB |
| 6 | 7, 8 | memory pressure on 6–8 GB cards | residency and eviction after 2 |
| 7 | 11 | aiming and effects stalls | frame-time spikes while aiming |
| avoid | auto stream budget, Series S auto-switch, `DARNER_PACE`, mip bias, native 1440p | each changes quality or what the comparison measures | — |

A release build with `LARP_TIMINGS=1` (BENCHMARKING.md) answers most "measure first" cells
without a special build:
- `pipeline waits` and `draws dropped without a pipeline` while turning: port 4, then 5 + 9;
- `archive queue waits`: port 6;
- `GPU with nothing queued ... behind our CPU` together with a high `CPU prep`: port 3. Confirm
  it in Tracy (`submit: sweep`) before porting;
- the VRAM part: ports 7 and 8.

## Dual-GPU (experimental, not started)

- Darner's `adapter.rs` only chooses which GPU renders.
- PSOs and resources belong to one device, so compiling or keeping textures on GPU 2 does not
  help GPU 1.
- The one workload that can overlap primary rendering with a small transfer is per-frame
  post-processing at presentation: upscaling, then frame generation on GPU 2 driving the display.
- The cost is one finished-frame copy per frame: about 14.7 MB at 2560×1440 RGBA8, about
  2 ms on PCIe 4.0 x4, plus a cross-adapter fence wait.
- Plan:
  1. Enumerate GPU 2 by DXGI LUID and probe its capabilities.
  2. Copy one frame through a cross-adapter heap and time the copy and the fence wait.
  3. Run that pass on GPU 2 and compare against the same pass on GPU 1.

  It stays opt-in, falls back to one GPU, and is tested apart from frame generation.
