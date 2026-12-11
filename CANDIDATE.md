# chocolate-next: an experimental Chocolate candidate on VODKA

**Experimental. Not for `main`.** This branch (`experimental/vodka-next`) must never be merged
into Chocolate `main` without the runtime benchmarks in the promotion rule below. Nothing on it
has been run on hardware; nothing here claims it performs better than Chocolate.

## Provenance

| | |
|---|---|
| Base tree | VODKA (skuza-oss/vodka) tag `v0.5.5`, commit `8c65543e1b02bdb7c3c84e28a6f285f5685c7121` |
| Compared with | Chocolate (foldedapples/chocolate) `main` at `cc25d39152e448c56a2a91650430b24a85b84cf0` |
| History | VODKA's own history up to `8c65543`, authors, dates and code unchanged; Chocolate's changes are separate commits on top. Two things were filtered out of that history before it was published here, so its commit IDs differ from VODKA's: `.github/assets/jason-reflection-hair-only.png` (a screenshot of the game; this repo carries no game imagery) and AI co-author trailer lines in commit messages. The tree at the `v0.5.5` commit is otherwise byte-identical to VODKA's. |
| Licence | GPL-3.0-or-later (both trees); VODKA's `LICENSE` and the notices under `third-party/` and `crates/larp-gpu/d3d12ma/` are kept as they are |

When the branch was made, `v0.5.5` was VODKA's newest tag and `main` of VODKA was at the same commit.

## Purpose

`docs/perf/vodka-candidate.md` on Chocolate `main` plans a Chocolate build on VODKA's crates. This
branch is its first step: VODKA's tree as it is, with Chocolate's identity added in small commits,
so that it can be built and run side by side with Chocolate and VODKA and benchmarked. It is
named `chocolate-next` and keeps its own data and cache folders, so it never shares saves or
caches with either.

## Promotion rule

chocolate-next replaces nothing until it wins on measurements. It is promoted only when the
[compatibility matrix](https://github.com/foldedapples/chocolate/blob/main/docs/perf/compatibility-matrix.md)
(Chocolate `main`, `docs/perf/compatibility-matrix.md`) has its `chocolate-candidate` column
filled on **both test PCs** (machine A, RTX 5070 Ti; machine B, a 6–8 GB card), from **three
`tools/bench/bench.ps1` runs per route** (runner label `chocolate-next`, matched settings, see
`docs/BENCHMARKING.md`), and it beats `chocolate` there with no behaviour row worse. Until
then the branch is not merged into `main`, and nothing on it is described as faster.

## What is on the branch

Built with `wcheck.sh <worktree> --workspace --tests` (`cargo check --target
x86_64-pc-windows-msvc`, type-check only, no link, nothing run). VODKA's vendored C under
`third-party/` (libopus, libdeflate) does not compile against the mingw headers used for the
check, so for those files only a stand-in compiler emitted empty objects; every Rust crate and
every other C file was checked for real.

| Step | Change | Check |
|---|---|---|
| base | VODKA v0.5.5 as it is | passes, 0 warnings (fails only in libopus/libdeflate C without the stand-in) |
| a | data and cache under `%LOCALAPPDATA%\chocolate-next` (`larp_core::config::APP_DIR_NAME`; also `bindings.ini`'s fallback) | passes |
| b | `chocolate-next.exe`; `--version` `0.1.0-experimental.1 (on VODKA v0.5.5)`; window caption ` \| chocolate-next <version> <fps> …` (`larp_core::identity`) | passes; `larp-core` tests pass on Linux |
| c | Chocolate's `pc-setup` with `larp_core::runtimes`, `larp_gpu::hwinfo`, `config::shared_dir`, the shipped-shader list; NVIDIA heap check uses VODKA's `nvprofile` | passes |
| d | `runtimes.cmd`, `bin\runtimes.ps1`, `runtimes.json` (same 42 pinned files as VODKA's `get-runtimes.ps1`); RR, INT8 and XeSS marked supported | passes; main's `package.ps1` not taken as it is (it builds `apps/chocolate` and stages Chocolate's launch scripts); chocolate-next's own is below, [Testing on hardware](#testing-on-hardware) |
| e | record set guard (`record_guard.rs`, `RecordSetGuard` entry for `b99f876b…`); VODKA has the same build hash and `callhook::hook_entry` | passes |
| f | `docs/BENCHMARKING.md`, `tools/bench/bench.ps1` with runner `chocolate-next` | passes |

Not changed: crate names, the `VODKA-BUILD-ID` marker and `scripts/build-release.ps1`, the Tauri
launcher (still starts `vodka.exe`, not a workspace member). `larp-game` tests do not build on a
Linux host (`prompts/playstation.rs` uses `tracing` without the dependency there); that is VODKA's.

## Native build (MSVC) and tests

On a Windows PC (MSVC Build Tools 14.44, Rust 1.98.1 from `rust-toolchain.toml`), from a clean
target folder. Nothing was run on the game: there is no game on that PC.

| Tree | Command | Result |
|---|---|---|
| `651a767c` (VODKA v0.5.5 + steps a–f) | `cargo build --release -p larp` | passes, 0 warnings, 3 m 42 s; libopus and libdeflate compile for real with MSVC (no stand-in); `chocolate-next.exe --version` prints `chocolate-next 0.1.0-experimental.1 (on VODKA v0.5.5)` |
| this head | `cargo build --release -p larp` | passes, 0 warnings, 5 m 06 s (the engine compiles in); `--version` as above; `chocolate-next.exe pack-check docs/packs/sample/nova-flare` prints `ok     Nova Flare 1.0.0 by Chocolate (5 abilities)` |
| this head | `cargo test --workspace --no-fail-fast` | 1 failure, VODKA's: `larp-ultrawide` `patches::output_tests::output_dump` writes `/tmp/out_patch.bin`, a folder Windows does not have (crate untouched here). Every other target passes: app 35 (+1 ignored), `larp-gpu` 300 (+11 ignored, need D3D12), `larp-hle` 191 (+3), `larp-loader` 14, the rest 16, 41 (+2), 70, 146 (+7), 4, 2, 2; `larp-ultrawide` 27 of 28 |

Per crate while porting (debug, `cargo test -p <crate> --lib`): `larp-gpu` overlay tests 9/9,
`larp-hle` 191 passed / 3 ignored, `larp-loader` 14/14, the app (`cargo test -p larp --bins`)
35 passed / 1 ignored. The app's `pcsetup::tests::system_wide_changes_need_a_yes` failed on
`651a767c` (step c changed the text, not its test); fixed in `7f69fadf`.

## Testing on hardware

### The package

`tools/package/package.ps1` (Windows PowerShell, MSVC Build Tools, the Windows SDK's `dxc`)
builds `chocolate-next.exe` as VODKA builds its releases (fat LTO, one codegen unit,
`-C target-cpu=x86-64-v3`: any AVX2 CPU, never `native`) and writes
`dist\chocolate-next-v<version>-<commit8>-windows-x64.zip` and its `.sha256`:

```
series-s.cmd  series-x.cmd  runtimes.cmd  zip-logs.cmd  SETUP.txt  BUILD.txt  CANDIDATE.md  LICENSE
bin\chocolate-next.exe  bin\launch.ps1  bin\runtimes.ps1  bin\runtimes.json  bin\shader-replace\
licenses\  (D3D12MA, VI-Ultrawide, opus, libdeflate, M0 trainer engine)
packs-sample\  (docs/packs: README, schema, the sample pack)
```

It is based on main's script (layout, path remapping, allow-list, local-path scan, BUILD.txt,
the exe checked inside the zip), not on VODKA's `scripts/build-release.ps1`, which builds
`vodka.exe` and the Tauri launcher. From VODKA's it takes the release flags and the build ID
(`VODKA_BUILD_ID`, commit and time), which must be the only one in both the staged and the
zipped exe. No DLL is in the zip: `runtimes.cmd -Action All` downloads the Agility runtime
(required: without `bin\D3D12\` no device is made), DLSS, Streamline and the rest from their
publishers, hash-checked against `bin\runtimes.json`. No `.pdb`, game file or local path is
let in (for that, `larp_core::policy` finds the source tree by its marker as on main, `53711a14`,
and the vendored C is built with `/d1trimfile`).

Run on the build PC at `4076edf9` (7 m 45 s build): 186 files (163 under `bin\shader-replace`,
94 of them `.dxil`), 13.1 MB; the `.sha256` matches `Get-FileHash`; from the extracted folder
`--version` and `pack-check packs-sample\sample\nova-flare` print as in step 4 below;
`series-x.cmd` stops with exit 12 without `bin\D3D12\`, and with a stand-in game exe it set
chocolate-next's folders over an outside `LARP_DATA_DIR`, passed the title arguments, wrote the
log and `game-path.txt`, and `zip-logs.cmd` zipped the log and `BUILD.txt`. Nothing in the game.

### Folders, and a Chocolate install's saves

chocolate-next's defaults are under `%LOCALAPPDATA%\chocolate-next` (`APP_DIR_NAME`, step a):
`data\` (saves in `<title id>\storage`, `settings.ini`, `crashes.log`, `stalls.log`),
`cache\` (pipelines, translated shaders), `packs\`, and, from `series-*.cmd`, `logs\`.
`bin\launch.ps1` sets `LARP_DATA_DIR` and `LARP_CACHE_DIR` to those two for the run even when
they are set outside, refuses to start from a folder that holds a Chocolate install
(`configure.cmd` or `bin\chocolate.exe`), and `bindings.ini` goes beside `series-x.cmd` in
chocolate-next's own folder. Chocolate main keeps saves in its install's `data\<title id>\storage`
(from its `series-*.cmd`) or `%LOCALAPPDATA%\chocolate\data` (started bare); VODKA and LarpCity
in `%LOCALAPPDATA%\larp`. None of them is opened.

To test with a Chocolate save, **copy** it, never move it, and not `settings.ini` (chocolate-next
writes VODKA's settings model):

```
robocopy "<Chocolate install>\data\<title id>\storage" "%LOCALAPPDATA%\chocolate-next\data\<title id>\storage" /E
```

Save-format compatibility between the two trees is unchecked (Chocolate has the torn-manifest
fix `aa24b011`, VODKA does not); keep the original.

### Steps on the test PC

1. `powershell -ExecutionPolicy Bypass -File tools\package\package.ps1` on a checkout of this
   branch (or take a zip built from it); check
   `(Get-FileHash -Algorithm SHA256 <zip>).Hash` against the `.sha256`.
2. Extract into a new folder (not a Chocolate or VODKA install); `BUILD.txt` names the commit.
3. `runtimes.cmd -Action All` (Agility, DLSS, Streamline, …; `runtimes.cmd` alone shows status).
4. `bin\chocolate-next.exe --version` prints `chocolate-next 0.1.0-experimental.1 (on VODKA v0.5.5)`;
   `bin\chocolate-next.exe pack-check packs-sample\sample\nova-flare` prints `ok     Nova Flare …`.
5. Cold run: no `%LOCALAPPDATA%\chocolate-next\cache` yet (rename it aside for a later cold
   run). `series-x.cmd "D:\Games\Title\game_scarlett_master.exe"`; later runs `series-x.cmd`.

### What to check

| Check | How | Where it shows |
|---|---|---|
| Engine attaches on game build 1.0.2.1 | Open the menu once in Story mode, in the world; Settings > engine status | log `menu           live engine started …`, `menu engine    …` lines; status row "ready" / "the engine is attached" (not "Unavailable") |
| F11 opens and closes the menu | F11 in the world, again to close; also the pad shortcut; the title must not take the input while open | menu shows and goes; mouse look and the game's actions stop while open, come back after |
| Side picture, both present paths | Frame generation off (`Host::present`), then DLSS-FG on (`frame_generator = dlss`, `frame_generation = 2x` in the F10 menu or `data\<title id>\settings.ini`) | the side panel drawn on both, opaque (no blend pass, by design here); no flicker on generated frames |
| Game speed | Menu > Settings > game speed, a few steps, then back to 1x; "Keep Game Speed at Start" | "Game speed …x." note; the world slows/speeds; audio follows without crackle |
| Audio | 10 minutes of driving and a cutscene | no stutter, crackle or desync |
| Pipeline compile time, cold and warm | Time from start to the world with the "Compiling Pipelines" banner gone, cold cache then the same save warm; F9 shows `compiling … now, … queued` | log `pipeline warm manifest: loaded …` on the warm run; note both times |
| Performance (promotion) | `tools/bench/bench.ps1`, runner `chocolate-next`, `docs/BENCHMARKING.md` | the compatibility matrix on Chocolate `main` |

### Logs

The branch has no `zip-logs` command. `series-*.cmd` writes everything the runner prints to
`%LOCALAPPDATA%\chocolate-next\logs\chocolate-next-<time>-<console>.log` (the first line names
the build ID); crashes go to `data\<title id>\crashes.log`, stalls to `data\stalls.log`.
`zip-logs.cmd` zips the five newest logs, those notes, `settings.ini`, `bindings.ini` and
`BUILD.txt` (never saves or caches) into `%LOCALAPPDATA%\chocolate-next\chocolate-next-logs-<time>.zip`.

### CI

No workflow on this branch builds it (only VODKA's two issue-comment guards are here). Main's
`nightly.yml` cannot be pointed at it: `workflow_dispatch` with `--ref experimental/vodka-next`
runs the branch's copy of the file, which does not exist, and main's job calls main's
`package.ps1` and checks `bin\chocolate.exe`. A branch workflow would need its own file here
(`push` on this branch, top-level `contents: read`, `windows-latest`, `tools/package/package.ps1`,
upload the zip as an artifact; no secrets: the runtimes are not bundled); a dispatch-only one
would also have to exist on `main` to be dispatchable. None is added.

## Chocolate Menu: what is ported

Taken from Chocolate main `cc25d391`, one commit per piece, each building and with its tests
passing on Windows. All of it is runtime behaviour that has never run on the game.

| Piece | Status | Commit |
|---|---|---|
| overlay: a side place that shows a painted picture; `side.rs` (the menu's panel), `lettering.rs`, `Image`, `perf::shown` | ported; **opaque** (see below) | `a227e0f2` |
| settings bridge (`option`, `step_option`) | ported unchanged onto VODKA's `settings.rs` | `e37fecda` |
| M0 trainer engine (vendored, `third-party/m0-trainer-engine`, workspace-excluded) | ported unchanged; hooks checked against VODKA's | `7b28b244` |
| trainer (menu, actions, engine glue, prefs, toml, json, pads, rtpage), `clock.rs` (game speed, an HLE module), `banner.rs`, `packs.rs`, `docs/packs/` | ported; folders and names adapted to chocolate-next | `edf80f98` |
| gameinput: F11 / pad shortcut share, the title's input held while open | ported onto VODKA's poll | `810f1499` |
| app glue: `trainer::load` in `run.rs`, mods noted in `mods.rs`, `pack-check` in `main.rs` | ported | `b430b2d4` |

Not ported, and why:

- **The blend pass.** Chocolate draws the side menu with a pixel shader that lets the game show
  through it (alpha about 0.9). VODKA copies every panel opaque with `CopyTextureRegion`; the
  side picture goes through that same copy, its alpha dropped. A blend pass needs a root
  signature, a PSO per back-buffer format and HDR handling on both present paths, and can only
  be checked on hardware.
- **Chocolate's `panels.rs` / `painted/*`** (its small painted performance strip): the menu does
  not need them; VODKA's own `perf.rs` panel is kept.
- **Chocolate's `LARP_TRAINER` page for Z-ROX** (`menu_share`): not part of Chocolate Menu.
- **Chocolate's extra mod folders** (`%LOCALAPPDATA%\chocolate\mods`, `larp`, `victory`): the
  Mods page lists VODKA's folders (`LARP_MODS_DIR`, `mods` beside the exe).

## Chocolate vs VODKA: which implementation the candidate uses and why

| Subsystem | Used | Why |
|---|---|---|
| Overlay drawing (present paths, encode, HDR PQ, palettes) | VODKA's, with Chocolate's side place added | VODKA's draws on both present paths (`Host::present`, DLSS-FG's) through one `record`; the side goes through it, so both paths draw the menu. Chocolate's blend pass not taken (above). |
| Menu panel picture and lettering | Chocolate's `side.rs`, `lettering.rs` | VODKA has nothing like them; self-contained painters. |
| Settings model and F10 menu | VODKA's | Same model as Chocolate's (`Opt`, `State`, `change`), so Chocolate's bridge reads and steps VODKA's options through VODKA's own `change`. |
| Input poll | VODKA's, with Chocolate Menu's share added | VODKA joins the host pads before the menus; the menu sees that one pad in slot 0. One flag (`mnk::MENU_OPEN`) now means "a layer menu has the input", so VODKA's mouse, wheel, cursor, map/menu mouse (`mouselook::ui_mode`), native actions and touchpad block for either menu, in place of Chocolate's separate `trainer::is_open` checks in its `mapmouse.rs`/`playstation.rs`. |
| Game hooks (native actions, weather, mouse look, vehicle) | VODKA's | Kept. The engine's 119 hook addresses overlap VODKA's at one: `+0x2370f50` (weather `update_dynamic`), whose entry VODKA hooks while the engine rewrites the call to it at `+0xb0c9bd`; different bytes, as on Chocolate where weather.rs hooks the same entry. |
| Trainer engine | M0's (vendored), as on Chocolate | VODKA has no trainer. |
| Game speed (title clock imports) | Chocolate's `clock.rs` | No VODKA module answers those imports. |
| Mod loader | VODKA's `mods.rs`, telling the menu | VODKA's loader is the one that runs; it now reports to the Mods page. |
| Runtimes page | `larp_core::runtimes` with VODKA's backends marked supported (step d) | XeSS, RR and INT8 exist in VODKA's renderer; the page's test was changed to expect XeSS installable. |
| Community packs | Chocolate's, in `%LOCALAPPDATA%\chocolate-next\packs` | VODKA has none; separate folder so it never shares with Chocolate. |
| Performance panel | VODKA's `perf.rs` (+ `shown()`) | Kept; the menu's dot reads it. |
| Crash handler | VODKA's, with Chocolate's `readable()` checks | Below. |
| Loader stubs (`after.rs`, `replay.rs`) | VODKA's, with the protect checks | VODKA's have no `FlushInstructionCache` after the protect; left as VODKA has it. |

Known behaviour to check on hardware: F11 is always taken from the title by the menu (VODKA's
`bindings.ini` parser accepts F11 for its own bindings); the engine attaches only on the game
build its tables are for, at the menu's first opening; the side panel is opaque.

## LarpCity fixes Chocolate has and VODKA lacks (sample)

Chocolate's history and VODKA's share no commit (`git merge-base` finds none), so the sample is
15 crash and corruption fixes on Chocolate `main` touching `crates/`, from Chocolate's import of
LarpCity (2026-12-05) to `cc25d391`, each checked by grep for its code in VODKA v0.5.5.

| Chocolate commit | Fix | In VODKA v0.5.5 | Effort |
|---|---|---|---|
| `10bc4f8f` | pe: entry RVA outside `SizeOfImage` rejected (#2232) | no | S |
| `581b4caa` | xgamesave: oversized blob not reported with a wrapped size (#3557) | no | S |
| `237d3ba0` | crash: `clwb` decoding and loop end checked (#5126) | no (`clwb_loop` without its end check) | S |
| `0b4482ff` | xmem: block header validated before free (#4929) | no | M |
| `3ae839f0` | xmem: overflowing physical map sizes refused (#3944) | partly: allocation uses `checked_mul`, the map path `n * PAGE` (xmem.rs 774) does not | S |
| `bc1f1dbb` | gpu/memory: pages past the directory's 32-bit offsets left unmapped (#4974) | no | M |
| `ed1373a7` | dstorage: `record_len` summed in u64 (#3517) | no, but VODKA sums in `usize`, which cannot wrap on x64 | S |
| `7d241d31` | loader: `VirtualProtect` result checked on stub pages (#3323) | no (after.rs 132, replay.rs 398 ignore it); ported `8592c0bd` | S |
| `d8d21dec` | crash: module path length clamped (#2265) | no (crash.rs 616 slices unchecked) | S |
| `7b6c3f9f` | loader: malformed relocation offsets checked (#5663) | no (prepare.rs 151 adds unchecked); ported `4e1915ec` | S |
| `a0820f3e` | crash: throw metadata, TLS reads and fault code read only if readable (#5548) | no; ported `c1dd0994` | M |
| `0f50bf7b` | dstorage: stop storing results before the drive fills (#5356) | no | S |
| `aa24b011` | xgamesave: a torn manifest no longer displaces the last complete save (#5210) | no | M |
| `f42ed230` | files: overflowing `fread` handed to the CRT (#4945) | partly: `saturating_mul`, no wrap, not handed on | S |
| `a5d03aaf` | shader: VALU scalar destination codes ≥ 128 refused, not a panic (#4293) | partly: `add_regs` returns an error, but accepts parked codes for every encoding | S, but `Cache: FULL` |

12 of 15 were absent and 3 partly present; none was found whole. Three are now ported
(relocation offsets, `VirtualProtect` results, crash `readable()` checks), each in its own commit
naming the original; the other twelve are not. The record set guard (Darner,
via Chocolate) is ported above.
