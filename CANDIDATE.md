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
| d | `runtimes.cmd`, `bin\runtimes.ps1`, `runtimes.json` (same 42 pinned files as VODKA's `get-runtimes.ps1`); RR, INT8 and XeSS marked supported | passes; `package.ps1` not taken (it builds `apps/chocolate` and stages Chocolate's launch scripts) |
| e | record set guard (`record_guard.rs`, `RecordSetGuard` entry for `b99f876b…`); VODKA has the same build hash and `callhook::hook_entry` | passes |
| f | `docs/BENCHMARKING.md`, `tools/bench/bench.ps1` with runner `chocolate-next` | passes |

Not changed: crate names, the `VODKA-BUILD-ID` marker and `scripts/build-release.ps1`, the Tauri
launcher (still starts `vodka.exe`, not a workspace member). `larp-game` tests do not build on a
Linux host (`prompts/playstation.rs` uses `tracing` without the dependency there); that is VODKA's.

## Chocolate Menu: migration map (not ported)

| Piece (Chocolate `main`) | Lines | What VODKA has in its place | Effort |
|---|---|---|---|
| `third_party/m0-trainer-engine` (M0 Mod Menu's engine, vendored, `exclude`d from the workspace) | 24 files, ~92k incl. address tables | nothing; VODKA's own game hooks are `native_actions.rs` (hooks the title's per-frame input update), `mouselook.rs`, `vehicle.rs` | M: copy as is; then check its hooks against VODKA's at the same functions before turning it on |
| `larp-hle/src/trainer.rs` + `trainer/` (menu, actions, engine glue, prefs, toml, json, pads, rtpage) | ~8,000 | nothing | L: uses `crate::settings::{option, step_option}` and `settings/bridge.rs`, which VODKA's `settings.rs` (another model) lacks |
| `trainer/clock.rs` (game speed, an HLE module in `modules/mod.rs`) | 301 | nothing | S |
| `trainer/banner.rs` | 225 | nothing | S once the overlay takes pictures |
| `trainer/packs.rs`, `docs/packs/`, `chocolate packs check` | 1,050 + docs | nothing | M: packs folder becomes `%LOCALAPPDATA%\chocolate-next\packs` |
| `larp-gpu/src/overlay.rs` (`Content`, `Image`, `Place`, `put_content`, several panels at once) | 1,682 | `overlay.rs` 957: text `Panel`s in three slots, `show`/`hide` | L: the present paths (`Host::present`, frame generation's presents) draw the overlay; both must take pictures and sides |
| `overlay/side.rs`, `overlay/lettering.rs`, `overlay/painted*`, `overlay/panels.rs`, `overlay/font.rs` | 430 + 324 + 828 + 157 + 444 | `overlay/font.rs` 175 (bitmap text), `overlay/perf.rs` | L (with the line above) |
| gameinput: `trainer_input` (F11, pad chord, title input held while open), `is_open` checks in `mapmouse.rs` and `playstation.rs` | ~80 + 1,256 (`mapmouse.rs`) | `gameinput.rs` has the F10 settings share and `last_input()`; map/menu mouse is `gameinput/menumouse.rs` (from Darner) | M: add the trainer's share next to the settings share; the `is_open` checks go into `menumouse.rs` |
| app glue: `trainer::load` in `run.rs`, `note_mod*` in `mods.rs`, packs CLI in `main.rs` | ~40 | VODKA's `mods.rs` loads `.asi`/`.dll` without telling a menu | S |

Order: overlay (pictures, sides) first, then settings bridge, then trainer and gameinput, then
the engine, then packs. All of it is runtime behaviour: each step needs a run on the game.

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
| `7d241d31` | loader: `VirtualProtect` result checked on stub pages (#3323) | no (after.rs 132, replay.rs 398 ignore it) | S |
| `d8d21dec` | crash: module path length clamped (#2265) | no (crash.rs 616 slices unchecked) | S |
| `7b6c3f9f` | loader: malformed relocation offsets checked (#5663) | no (prepare.rs 151 adds unchecked) | S |
| `a0820f3e` | crash: throw metadata, TLS reads and fault code read only if readable (#5548) | no | M |
| `0f50bf7b` | dstorage: stop storing results before the drive fills (#5356) | no | S |
| `aa24b011` | xgamesave: a torn manifest no longer displaces the last complete save (#5210) | no | M |
| `f42ed230` | files: overflowing `fread` handed to the CRT (#4945) | partly: `saturating_mul`, no wrap, not handed on | S |
| `a5d03aaf` | shader: VALU scalar destination codes ≥ 128 refused, not a panic (#4293) | partly: `add_regs` returns an error, but accepts parked codes for every encoding | S, but `Cache: FULL` |

12 of 15 are absent and 3 partly present; none was found whole. The record set guard (Darner,
via Chocolate) is ported above.
