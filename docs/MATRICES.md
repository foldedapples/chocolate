# Compatibility and performance matrices

Legend: **✅ verified here** · **❌ verified failing** · **⏳ not run here**, with the reason and
the command to finish it. Nothing marked ⏳ is claimed.

Test machine available here: AMD Ryzen 5 5600X (6c/12t), 32 GB RAM, NVIDIA GeForce RTX 3060
12 GB (one GPU), Windows 11 Pro 10.0.26300. This machine has no game files, no .NET SDK and
no second GPU.

## Builds (2026-12-10)

| Runner | Commit | Command | Result |
|---|---|---|---|
| CNF stock | `85b5b41a99d7` | `cargo build --release -p larp` | ✅ 143 s, `larp.exe`, `--version` and `run --help` checked |
| LarpCity v1.3.0 | `f2d29fea48a9` | `cargo build --release -p larp` | ✅ 123 s, `larp.exe`, `run --help` checked |
| Darner | `f8a651eb6781` | `cargo build --release -p darner` | ✅ 131 s, `darner.exe` |
| VODKA v0.5.1 | `f57e5a4` | `cargo build --release -p larp --bin vodka` | ✅ 175 s, `vodka.exe`; `run --help` takes `--execute`, `--console`, `--stream-budget`, `--card-budget` as `bench.ps1` passes them. A source build reports `vodka 0.1.0`, build id `dev` (its release zips carry a real id) |
| Chocolate | `main` (see `git log`) | `cargo build --release -p chocolate` | ✅ no warnings; 7 ported unit tests pass; CLI validation checked |

## Will it start and keep running (2026-12-10)

Checked from source against stock, LarpCity main `c69a290`, VODKA `v0.5.2`
and Darner `765078c`; nine fixes ported, plus setup checks. Details: [BOOT-CHECK.md](BOOT-CHECK.md).

| Check | Result |
|---|---|
| Chocolate's own changes on the way to the game starting | ✅ none in the way (launch line, delay-loaded `d3d12.dll` and its exports, root-constant tracking, per-worker reads, paths) |
| `chocolate nv-profile` against this PC's driver (616.56, RTX 3060) | ✅ reads "not set (the driver's 512 MiB)" for chocolate.exe; nothing written |
| Warning before `run --execute` when the heap is under 1024 MiB; `LARP_NV_CHECK=0` skips it | ✅ |
| `configure.ps1` heap read (`Get-ChocolateShaderHeap`), missing exe gives none | ✅ under Windows PowerShell 5.1 |
| Ported fixes compile and their tests pass (`cargo test -p chocolate -p larp-gpu -p larp-core -p larp-hle -p larp-game`) | ✅ |
| Game start, chapter 1 past the binoculars, long sessions, sound | ⏳ needs the game |

## AmericasLauncher compatibility

| Check | CNF stock (Custom 1) | Darner f8a651e (Custom 2) | LarpCity v1.3.0 (Community CNF-Larp: own FULL-zip path) | Chocolate (Custom 3) |
|---|---|---|---|---|
| Source pins to the exact commit | ✅ git sequence verified (tag) | ✅ git sequence verified (commit) | ⏳ prebuilt zip from git.gtahub.st; compare its startup version line | ✅ (branch) |
| Update check compares with the pinned ref | ✅ ls-remote output verified | ✅ (a pinned commit is its own remote) | n/a (release API) | ✅ |
| Builds from source (outside the launcher) | ✅ | ✅ | n/a | ✅ |
| Exe detected (`larp.exe` / `darner.exe` / `chocolate.exe`) | ✅ by source (`DetectBuiltExe`) | ✅ by source | n/a | ✅ by source |
| Launch args `run "<exe>" --execute --console …` accepted | ✅ `--help` checked | ✅ by source (`apps/darner/src/main.rs:150-170`) | n/a | ✅ |
| Patched launcher compiles | ⏳ needs .NET 8 SDK | ⏳ | ⏳ | ⏳ |
| Setup from a user-selected game folder | ⏳ no game files | ⏳ | ⏳ | ⏳ |
| Paths with spaces | ⏳ | ⏳ | ⏳ | ✅ direct launch: quoted path reaches the runner intact (launcher ⏳) |
| Series S / Series X | ⏳ | ⏳ | ⏳ | ⏳ |
| Play / Stop, log and exit code | ⏳ | ⏳ | ⏳ | ⏳ |
| Own install / config / cache paths | `%LOCALAPPDATA%\larp` (shared with LarpCity unless `LARP_CACHE_DIR` is set) | `%LOCALAPPDATA%\darner\cache-next` and `\data` (`DARNER_CACHE_DIR` / `DARNER_DATA_DIR`), logs in `%LOCALAPPDATA%\darner\logs` | `%LOCALAPPDATA%\larp` or the package scripts' dirs | ✅ `%LOCALAPPDATA%\chocolate` |
| Saves and mods kept across switch/update | ⏳ | ⏳ | ⏳ | ⏳ |
| Launcher vs direct, same resolved settings | ⏳ | ⏳ | ⏳ | ⏳ (Chocolate logs every `LARP_*` var to compare) |

## Chocolate FULL zip (checked on alpha.2; alpha.3 in its release notes)

| Check | Result |
|---|---|
| `tools\package\package.ps1` builds, stages, checks and zips | ✅ 166 files, 85 replacement shaders, 10.1 MB; `.sha256` matches |
| Exe, `BUILD.txt` and the exe read back out of the zip name the same build id and SHA-256 | ✅ checked by the script on every package |
| A stale exe is refused (new commit, old exe, `-SkipBuild`) | ✅ packaging fails: "a stale or foreign exe" |
| `configure.cmd` refuses an exe that is not `BUILD.txt`'s build (partly extracted update) | ✅ exit 6 with a message |
| No local paths, symbols, game files or settings in the zip | ✅ checked by the script (it failed twice on embedded paths until those were fixed) |
| Clean extraction to a path with spaces; `configure.cmd` with a typed game folder | ✅ picks the game exe and skips a crash reporter |
| `bin\configure.ps1 -GameDir` through AmericasLauncher's own `Read-Host` wrapper | ✅ |
| Rerun configure, then extract the zip again over the install | ✅ `options.ini` edits, `data\` and `mods\` kept |
| `series-s.cmd` / `series-x.cmd`: settings and their sources, runner start, `exit N` line | ✅ up to the runner refusing the stand-in exe (no game files here) |
| An outside `LARP_FRAME_RATE` wins over options.ini and is reported | ✅ |
| A bad budget in options.ini is refused with a message and exit 2 | ✅ |
| Nothing written to `%LOCALAPPDATA%` (install-local `cache\` and `data\`) | ✅ |
| Game boots and plays from the zip | ⏳ needs your game files |
| AmericasLauncher installs this zip as a fresh install | ❌ not possible without a launcher change (LAUNCHER.md) |

## Chocolate changes so far and how each was checked

| Change | Source | Checked here | Still needs (in game) |
|---|---|---|---|
| Own identity: `chocolate.exe`, `%LOCALAPPDATA%\chocolate` | — | ✅ startup lines show the folders | — |
| Budget validation, `LARP_UPSCALER=0` consistency, dstorage cap warning, effective-settings block | — (found by audit) | ✅ bad `--stream-budget` / `--card-budget` rejected; settings block printed | launcher-started run: compare its block with a direct run |
| DirectStorage: a file handle per worker | larpcity/larp#3951 (b624246, e06f3d4, 9f3c31b, 9967897) | ✅ 3 upstream tests pass; synthetic read benchmark (below) | diag-build dstorage report: read ms per request, Submit→status p99, traversal hitches on city-drive |
| Small-card headroom (512 MB under a budget below 7,680 MB) and shared-memory use in the memory line | Darner `smallcard.rs` @ f8a651e (guard only; Series S switch not ported) | ✅ 4 unit tests | 6–8 GB card: shared use, kept-texture drops, frame times, screenshots/motion A/B with `LARP_SMALL_CARD_HEADROOM_MB=0` |
| Root constants sent by changed span; `RootConstantsPart` count; `LARP_ROOT_CONSTANTS_WHOLE=1` off switch | VODKA `9ac7af7` (skuza-oss) | ✅ 3 unit tests (10,000 randomized partial sends leave the list holding the new block); larp-gpu, larp-core, larp-hle suites pass; no clippy findings in the change; CPU cost on a real D3D12 list (below) | CPU busy and submit zones with and without the switch; screenshots/motion (BENCHMARKING.md) |
| Build id in the exe, `BUILD.txt` and the zip checks | written here; VODKA v0.4.14's stale exe as the lesson | ✅ see the FULL zip table | — |
| Frame cap: VODKA's sleep + 1.5 ms spin | VODKA `f57e5a4` / MiniXS #482 | measured only (`tools/pacing-bench`, VODKA.md); **not adopted** | in-game A/B at 30/40/60 on a 6-core CPU |
| Opt-in timings line, `LARP_TIMINGS=1`: CPU prep, GPU idle, pipeline waits, archive queue waits, VRAM (BENCHMARKING.md) | written here | ✅ 2 unit tests; release build; off by default (one flag load per place, none per draw) | read the line on city-drive; check it against PresentMon `CPUBusy`/`GPUBusy` |
| `dstorage-stats` lines at info, so a release build prints them | found in review | ✅ builds with `--features larp-hle/dstorage-stats` | the report in a release run |
| Setup and packaging fixes: `--version` read through Process (PowerShell 5.1 made the exe's stderr note fatal), VC++ check first, title arguments through `CHOCOLATE_TITLE_ARGS`, relative paths, build variables restored | found in review | ✅ `-NoAgility` package with relative `-OutDir`; extracted to a path with spaces; configure; `series-x.cmd -- -windowed "two words" -Debug -- tail` reaches the runner as 5 arguments; relative `cache_dir` lands in the install folder | AmericasLauncher install of a zip with `bin\D3D12` |

### CPU cost of root constants, whole vs changed span (not in game)

`tools/rootconst-bench`: one direct command list on the RTX 3060 (NVIDIA driver 616.56), a root
signature with one block of 8–60 constants, 20,000 sets per trial, median of 9 trials. Each set
changes `changed` words starting at `at`. "Whole" is stock: an equal block is skipped, and a
changed one is sent whole. "Span" is the port: compare, copy the span, send words `lo..=hi`.
Two runs agreed within a few percent; this is the second.

| Words | Changed | At | Whole ns | Span ns | Saved |
|---|---|---|---|---|---|
| 8 | 1 | 4 | 21.7 | 12.6 | 42% |
| 8 | 4 | 0 | 22.2 | 16.3 | 27% |
| 8 | 8 | 0 | 20.6 | 19.1 | 7% |
| 16 | 1 | 8 | 32.3 | 16.0 | 50% |
| 16 | 8 | 4 | 30.3 | 21.0 | 31% |
| 16 | 16 | 0 | 31.4 | 30.2 | 4% |
| 32 | 1 | 16 | 48.6 | 20.4 | 58% |
| 32 | 16 | 8 | 49.0 | 35.1 | 28% |
| 32 | 32 | 0 | 49.5 | 48.0 | 3% |
| 60 | 1 | 30 | 97.6 | 28.6 | 71% |
| 60 | 4 | 0 | 98.3 | 32.8 | 67% |
| 60 | 30 | 15 | 102.0 | 74.6 | 27% |
| 60 | 60 | 0 | 98.2 | 96.4 | 2% |

What this shows:
- The span is never slower here, even when every word changes.
- The gain is 10–70 ns per changed block. That matters only in proportion to blocks per frame:
  10,000 partly changed blocks of 32 words would save about 0.3 ms per frame. The diagnostics
  build's table-fill line gives the real count ("blocks of constants N (M of them sent in part)").
- It measures the CPU only. The GPU front end reads a shorter command stream too; that needs a
  game run.

### Synthetic check of the #3951 port (not in game)

`tools/dstorage-readbench`: 12 threads (stock's DirectStorage worker count on this 12-thread
CPU), 400 random 64 KiB–1 MiB `seek_read`s each, over a 4 GB file. The drive is a TEAM T253
1 TB SATA SSD that Windows reports as SSD, so the port's seek-penalty guard allows side-by-side
reads. Two alternating rounds were run; each row below is the second round.

| Mode | Handles | mean ms | p50 ms | p99 ms | max ms | MB/s |
|---|---|---|---|---|---|---|
| uncached (`FILE_FLAG_NO_BUFFERING`) | one shared (stock) | 11.6 | 0.92 | 194.9 | 658.7 | 343 |
| uncached | one per worker (port) | 12.6 | 12.55 | 18.9 | 22.1 | 366 |
| OS-cached, warm | one shared (stock) | 0.75 | 0.05 | 23.3 | 143.0 | 5,363 |
| OS-cached, warm | one per worker (port) | 0.34 | 0.26 | 1.1 | 1.8 | 13,395 |

What this shows:
- On a drive-bound SATA SSD, the port barely changes throughput (+7%). It removes the long
  tail: p99 is about 10× lower and the worst read about 30× lower. With one shared handle,
  reads queue unfairly behind each other, which is what a streaming hitch looks like.
- Warm reads gain 2.5× throughput.
- This is a model of the mechanism. In-game streaming waits and traversal hitches still need
  measuring (BENCHMARKING.md, "DirectStorage").

## Performance (same quality)

| Machine | Runner | Route | Runs | Avg FPS | p99 ms | 1% low | >50 ms | Pass |
|---|---|---|---|---|---|---|---|---|
| any | any | any | ⏳ | no game files on this machine; see BENCHMARKING.md | | | | |

## Experimental dual-GPU

⏳ Not started. It depends on single-GPU traces, and this machine has one GPU.
