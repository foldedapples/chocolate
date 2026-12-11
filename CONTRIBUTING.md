# Contributing to Chocolate

Chocolate is a Windows runner built on [LarpCity](https://github.com/larpcity/larp) (GPL-3.0-or-later).
These rules are adapted from LarpCity's contribution guidelines. They apply to people and to AI
agents alike; `AGENTS.md` holds the one-line invariants and `docs/agents/` the detail per activity.
A problem that also happens on LarpCity belongs upstream at `larpcity/larp`.

## Pull request rules

1. **Small and focused.** One PR = one bug fix, optimization, feature, or one clearly related
   subsystem change. Refactoring goes in its own PR, apart from functional changes. Explain an
   architectural change in the PR before it merges. No new dependency without a reason in the PR.
2. **Never break Windows NVIDIA on `main`.** `main` stays buildable and fit for its release channel.
   A vendor or platform workaround is gated at runtime with the helpers larp already has —
   `is_amd()`, `is_discrete_nvidia()`, `is_nvidia_blackwell()` (`crates/larp-gpu/src/host.rs`),
   `on_wine()` — or the adapter's vendor id (Intel `0x8086` has no helper yet: add one rather than
   repeat the check). A workaround for one vendor is not assumed to work on another.
3. **Declare the cache impact:** `NONE`, `PARTIAL` or `FULL` in the PR template and as a
   `cache:*` label (see `AGENTS.md` §1 for which paths count). Never invalidate caches without
   need; never keep an incompatible cache to save compile time.
4. **Respect PR #376's blob scoping.** Native Windows PSO blobs stay scoped by adapter, driver
   version and PIX mode; `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
   must pass and is never weakened to get CI green. A runner with another cache (the VODKA-based
   candidate) keeps the same guarantees with its own regression test.
5. **Tests and honest validation.** A bug fix comes with a regression test that fails without it.
   Every PR states its validation level (below). Never tick a box you did not run.
6. **Pure LF and `bash -n` on `linux/`.** Executable bits stay set on scripts that had them.
7. **No binaries or copyrighted material** in the source tree: no `.exe`, `.dll`, `.pdb`, `.zip`,
   game files, dumps, keys, proprietary shader caches, credentials, personal data, or
   piracy/repack links. Users supply their own game files. Release zips are GitHub Release assets
   built by the `Release` workflow, never commits. All contributions are GPL-3.0-or-later.

## Branches

| Branch | For |
|---|---|
| `main` | The validated implementation; protected, never force-pushed |
| `amd-test`, `linux-test` | AMD and Linux/Proton work not yet fit for `main` |
| `experimental/vodka-next` | The VODKA-based candidate; not merged into `main` without runtime validation |
| `feature/*`, `fix/*`, `perf/*` | New work (an area prefix such as `audio/`, `gpu/`, `linux/` is fine too) |

Merged branches are deleted (GitHub does it on merge).

## Checks before a PR

Iterate on the focused test and the touched crate first, for example
`cargo test -p larp-hle --lib <filter>` then `cargo test -p larp-hle --lib`. Before opening or
merging, run on the PR's base:

```pwsh
cargo test --workspace
cargo check --workspace --features diagnostics
cargo build --release -p chocolate
cargo clippy --workspace --all-targets --features diagnostics
cargo fmt --all -- --check          # check only; see below
```

For a GPU cache change also run
`cargo test -p larp-gpu legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.

**Formatting:** `--check` only reports. Do not run a blanket `cargo fmt --all` in a functional PR:
format the files you changed (`rustfmt --edition 2024 <file>`), and look at `git diff --stat`
afterwards. `main` is not yet rustfmt- or clippy-clean, so CI blocks only findings on the lines a PR adds or
changes (`docs/agents/testing.md`).

**Toolchains:** the toolchain is the one `rust-toolchain.toml` pins (MSVC). LarpCity's guidelines
name Rust 1.100.0; Chocolate moves to a newer toolchain only in its own PR with the full checks.
GNU validation, where you have the GNU toolchain and MinGW: put the matching MinGW runtime DLL
directory first on `PATH`, set `$env:RUSTFLAGS = '-C link-arg=-luuid'` for `larp-gpu`, use a
separate target directory (`$env:CARGO_TARGET_DIR = 'target\gnu-lint'`) for GNU clippy, and clear
those variables afterwards. Say in the PR which toolchains you ran; without one, say so — no
claim of dual-toolchain compatibility without both runs.

## Validation level

Every PR names the highest level it reached, and the template asks for the details:

Not tested · Static analysis · Unit-tested · Integration-tested · Synthetic benchmark ·
Hardware-tested · In-game tested · Extended gameplay tested

A synthetic benchmark is not proof of a gameplay improvement, and a result on one GPU vendor or OS
is not a result on another: untested hardware is written down as unverified.
`docs/agents/testing.md` lists what a hardware or in-game run records.

## Performance PRs

State the bottleneck and the evidence that it exists on current `main` (profile, log, capture),
the change, the expected effect, compatibility, memory and cache implications, and the method.
Record before/after numbers as they apply: native FPS, 1% lows, frame-time percentiles, CPU and
GPU use, RAM and VRAM, shader compile time, audio underruns, synchronization stalls. Base and
head on the same machine, alternating runs, medians. Never trade rendering accuracy, audio,
physics, progression or stability for FPS.

## Upstream fixes (LarpCity, VODKA, Darner, others)

Name the repository and commit, understand the change, check the licence is compatible, keep the
author (credit in the commit message, `Co-authored-by` for human co-authors), keep or add its
regression test, state the cache impact, and port fixes one focused PR at a time — never a
wholesale merge of unrelated upstream commits. `third_party/` keeps its licences and `ORIGIN.md`
provenance; a change to vendored code is recorded there.

## Areas and review

Contributors with a record of clean, tested PRs or accurate triage may be invited to triage
(labels, missing `zip-logs`, duplicates) or to review an area: GPU/D3D12, shader translation,
NVIDIA, AMD, Intel, Linux/Proton, audio, input, memory, performance, launcher integration,
security, release engineering. Merges to `main`, `amd-test` and `linux-test` need green CI, a
review, documented testing and no open critical regression. `v*` tags are created only by the
`Release` workflow or a repository admin. An AI agent never poses as an independent reviewer.

### Labels and queues

`cache:none|partial|full`, `size:XS…XL`, a `goal:*` label, and area labels (`gpu`, `shader`,
`audio`, `memory`, `crash`, `performance`, `nvidia`, `amd`, `intel`, `linux`, `security`).
`needs-hardware-testing` / `needs-gameplay-testing` until that testing is reported;
`reviewed-ready` only after a review against `AGENTS.md` found nothing open.

- New issues: `is:issue is:open label:triage`
- Low-risk, no-recompile PRs: `is:pr is:open label:cache:none -label:size:XL`
- Reviewed, waiting for final approval: `is:pr is:open label:reviewed-ready`
