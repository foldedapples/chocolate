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

## Chocolate FULL zip (chocolate-v0.1.0-alpha.2-windows-x64-FULL.zip)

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
| Root constants sent by changed span; `RootConstantsPart` count; `LARP_ROOT_CONSTANTS_WHOLE=1` off switch | VODKA `9ac7af7` (skuza-oss) | ✅ 3 unit tests (10,000 randomized partial sends leave the list holding the new block); larp-gpu, larp-core, larp-hle suites pass; no clippy findings in the change | CPU busy and submit zones with and without the switch; screenshots/motion (BENCHMARKING.md) |
| Build id in the exe, `BUILD.txt` and the zip checks | written here; VODKA v0.4.14's stale exe as the lesson | ✅ see the FULL zip table | — |
| Frame cap: VODKA's sleep + 1.5 ms spin | VODKA `f57e5a4` / MiniXS #482 | measured only (`tools/pacing-bench`, VODKA.md); **not adopted** | in-game A/B at 30/40/60 on a 6-core CPU |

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
