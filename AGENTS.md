# AGENTS.md — Contributor & AI Agent Rules for `foldedapples/chocolate`

Keep work focused, verified, and lightweight. All AI agents (Claude Code, Codex, Cursor, Copilot, custom harnesses) and contributors must follow these rules before creating issues, opening PRs, or posting reviews.

## 1. Hard Invariants (Never Violate)
- **PR #376 PSO blob scoping (`crates/larp-gpu/src/pipeline/blobs.rs`):** Never weaken native Windows per-adapter / per-driver / per-PIX scoping. `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` must pass.
- **Platform gating (`CONTRIBUTING.md` Rule 2):** vendor- and platform-only workarounds are gated at runtime (`is_amd()`, `is_discrete_nvidia()`, `on_wine()`, the adapter vendor id) or target `amd-test` / `linux-test` — never break Windows NVIDIA `main`.
- **No binaries or copyrighted assets:** Never commit `.exe`, `.dll`, `.pdb`, `.zip`, game dumps, proprietary SDKs, or trademarked game titles.
- **Pure LF on `linux/*`:** Every `linux/*.sh` and `linux/*.env` file must be pure LF (`0` CR bytes) and pass `bash -n`.
- **Valid `locales/*.json`:** Every locale file must parse as valid UTF-8 JSON (checked in Hygiene CI).
- **Shader cache & milestones:**
  - `Cache: NONE` (does not touch `crates/larp-shader/`, `shaders/`, `crates/larp-gpu/src/shader_cache.rs`, or blob keys) -> target the active `Cache: NONE` milestone.
  - `Cache: PARTIAL` / `Cache: FULL` (touches `crates/larp-shader/`, `shaders/`, or `crates/larp-gpu/src/shader_cache.rs`) -> batch into the active `Cache: FULL` milestone. Any new `crates/larp-shader/src/` module outside `emit/by_hash/*.rs` and `emit/sites/table.rs` must be registered in `larp_shader::sources()` (`crates/larp-shader/src/lib.rs`) so stale translations are never silently reused.

## 2. Issues & Bug Reports (NEVER Create Duplicates)
- **Mandatory search before filing:** search open and closed issues first (`gh issue list -R foldedapples/chocolate --state all --search "<keywords>"`); a problem that also happens on LarpCity belongs upstream at `larpcity/larp`.
- **Append instead of duplicating:** if an issue matches on repro steps or diagnostic signature (a crash code alone is a clue, not a match), comment on it with your hardware, build and logs.
- **Required fields for bug reports:** Chocolate version (window title or `chocolate.exe --version`), cache state, GPU + driver, OS, profile (`series-s` / `series-x`), env vars/mods, and `chocolate.exe zip-logs` (plus `LARP_D3D12_DRED=1` for `0x887A0005` / `0x887A0006`).
- **Diagnostics are the user's to publish:** an agent posts a log, `zip-logs` archive or settings file only with the user's explicit approval for that file and that issue.
- **Stay strictly on-topic:** No speculative threads, off-topic chat, or logless one-liners.

## 3. Opening Pull Requests ("Should This Land?" Gate)
- **Check existing PRs first:** search open PRs (`gh pr list -R foldedapples/chocolate --search "<keywords>"`) and build on an overlapping one rather than competing with it.
- **Map to one Project Goal (`goal:*` label):** Every PR should clearly serve one of the 8 active goals:
  1. `goal:shader-compile-speed` — Faster cold shader translation & pipeline compilation (bit-exact DXIL, zero visual regression)
  2. `goal:pipeline-caching` — Reliable pipeline/blob caching & fewer rebuilds (preserving PR #376)
  3. `goal:stability-crashes` — Fixing crashes, hangs, watchdogs, DXGI device removals, and VRAM/RAM leaks
  4. `goal:frame-pacing-perf` — Measurable CPU/GPU frame-time p99 & hitch reductions (backed by before/after A/B numbers)
  5. `goal:visual-accuracy` — Fixing confirmed shadow/lighting/reflection/upscaler bugs (with before/after screenshots)
  6. `goal:amd-linux-parity` — Bringing Windows AMD Radeon and Linux/Proton/SteamOS to parity cleanly behind runtime gates
  7. `goal:input-audio-ux` — Fixing controller/KBM input bugs, audio stutter/crackle, and clean F10/launcher UX
  8. `goal:security-ci` — Supply-chain hardening, CI speed/reliability, and anti-malware defenses
- **Explicit Non-Goals (will be declined or parked):**
  - **Env-var sprawl:** No new `LARP_*` environment variables or `options.ini` switches unless the PR states a concrete plan to either promote it to default or remove it.
  - **Game mods / DMCA risk:** This repo is strictly a compatibility layer. Requests or PRs involving game content mods, copyrighted assets, trademarked icons/logos, or third-party repacks are off the table.
  - **Unmeasured micro-optimizations:** Perf PRs that add locks, `unsafe`, or code complexity without real before/after benchmarks or frame-time p99 numbers will be parked/declined.
  - **Blind prompt-driven PRs (no issue or reproduction):** Do not open PRs from vague prompts (e.g., "fix audio cracks", "optimize CPU") without a linked GitHub issue and concrete reproduction steps, log evidence, or a profiler hotspot on current `main`.
  - **Mega-PR bundles & speculative refactors:** One focused change per PR so `git bisect` stays clean.
- **State net cost:** In the PR body, state approximate lines added/removed, any new `LARP_*` flags, and any new hot-path work.
- **Use and write shared helpers:** when code reads, parses or decides something another part of larp also does, call the existing helper, or add one and move the copies onto it, so behaviour can't drift between copies. Example: every on/off `LARP_*` switch goes through `larp_core::switch::on` ([coding](docs/agents/coding.md#shared-helpers-not-copies)).
- **Before / After evidence required for `perf`, `shader`, and `gpu` PRs:** Include measured numbers (`chocolate translate --jobs 8 <path>` wall time — pass the same input path for both measurements, or use the same `LARP_GAME_DIR` when omitting the path — DXIL byte delta, FPS / frame-time p99, or VRAM/RAM delta). For `larp-shader/`, confirm both **wave32 (NVIDIA)** and **wave64 (AMD)** impact. For `larp-gpu/` / RT, check D3D12/Vulkan spec validity (Debug Layer / validation / DRED).
- **Regression test required (code/bugfix PRs):** Add a unit test covering the fixed edge case or invariant (not required for pure `docs/`, `locales/*.json`, or `linux/*.sh` PRs).
- **Honest verification:** Only check build/test/hardware boxes you actually ran.
- **Validation level:** every PR names the highest level it reached (Not tested … Extended gameplay tested) and what ran; hardware, vendors and OSes not run are written as unverified ([testing](docs/agents/testing.md#validation-levels)).
- **Required checks:** run the five commands in `CONTRIBUTING.md` (tests, diagnostics check, release build, clippy, `fmt --check`) before opening or merging; name the toolchains you ran.
- **Labels:** every PR gets `cache:*`, `size:*`, a `goal:*` and its area labels; `reviewed-ready` only after a full review, and an agent never stands in for a required human approval ([reviewing](docs/agents/reviewing.md#labels)).
- **Upstream ports** (LarpCity, VODKA, Darner): name the repo and commit, check the licence, keep the author, keep or add the regression test, one fix per PR ([CONTRIBUTING](CONTRIBUTING.md#upstream-fixes-larpcity-vodka-darner-others)).
- **Tests never flake:** assert on typed values, not captured log text; no timing-dependent asserts; isolate tests that read process-wide state ([testing](docs/agents/testing.md)).
- **Timing evidence:** base and head on the same machine, alternating runs, medians; list the programs whose DXIL changed ([coding](docs/agents/coding.md)).
- **Stacked PRs:** say "builds on #N" in the description and merge in that order.
- **Keep pushed history:** bring a PR up to date by merging `main` in, never by force-pushing a rebase; check against the PR's base commit, not a moving `main`.
- **After a push dismisses a review, re-request it** so the reviewer is notified.
- **Rust formatting:** Do not run `cargo fmt --all` blindly as a routine check in this workspace. A blanket formatting pass can rewrite many unrelated files. Use the repository toolchain, inspect `git diff --stat` and `git status --short` immediately after formatting, and restore unrelated churn. Keep workspace-wide formatting out of focused functional PRs unless it is explicitly requested.

## 4. Reviewing Pull Requests (Humans & Review Agents)
- **Step 1 — "Should This Land?" Gate (BEFORE line-by-line code review):**
  Ask first: *(1) Do we actually need this — is there a linked issue plus a real reproduction or profiled hotspot on `main`? (2) Does it add bloat, unnecessary complexity, or env-var sprawl? (3) Is it overengineered (could a smaller targeted fix do the job)? (4) Are there overlapping open PRs?*
  Every reviewer (human or AI) has 4 explicit verdicts:
  - **`APPROVE`** — Passes both "Should This Land?" and correctness/safety checks (with hardware A/B evidence when required).
  - **`REQUEST-CHANGES`** — Wanted change, needs concrete fixes or missing A/B hardware benchmarks.
  - **`PARK`** (add `parked` label) — Potentially useful, but missing proof, superseded by an active stack, or stale/unresponsive author; close with a clear summary so it can be reopened cleanly later.
  - **`DECLINE`** (add `declined` label) — Fails the "Should This Land?" gate (non-goal, blind/unreproduced fix, bloat/overengineering, env-var sprawl, unmeasured complexity, or duplicate of a better PR); close rather than nitpicking forever.
- **Review related PRs together, merge separately:** When multiple open PRs touch the same issue, area, or non-hub files, review the group together, pick the merge order, and park/close duplicates — do **not** squash unrelated PRs into one mega-PR (keep `git bisect` intact).
- **Always read all existing reviews and comments first** so you never repeat already-raised points or miss fixes pushed in later commits.
- **Verify against the exact PR head SHA** and real source lines — never guess line numbers or spec rules.
- **Review beyond the hunk:** read the changed functions' callers and the code around them; duplicate logic, a second reader of the same setting, and interactions with untouched code only show there.
- **Be concrete and concise:** Cite `file:line`, explain the exact bug/spec rule, and use `COMMENT` (not `APPROVE`) if runtime/hardware checks are still needed.
- **Fork CI safety:** Never click "Approve and run" on a fork PR modifying `.github/workflows/`, `**/.cargo/`, `.cargo/config.toml`, `**/build.rs`, `**/Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, or launcher/shell scripts without inspecting every changed line first; approve only runs for a PR's current head ([reviewing](docs/agents/reviewing.md)).
- **Review findings meet the PR's history:** a reviewer may lack context the author has; answer a finding with the reason rather than changing course silently, in a new comment rather than an edit, so other agents see it.
- **Re-review the delta:** after a full first round, later rounds review what changed since the last reviewed commit.

## 5. Release Candidates & Revert-First Policy
- **Play before a release:** a release marked Latest is played on Windows NVIDIA first; Windows AMD and Linux/Proton are soaked where testers have them, and those not run are named under its Known issues ([releasing](docs/agents/releasing.md#channels)).
- **Revert first on regressions:** When a merged PR causes a confirmed visual, crash, or performance regression, **revert it first** cleanly instead of stacking speculative band-aid fixes on top of a broken commit.

## 6. Releases, Branches & Commits (`foldedapples/chocolate`)
- **Every finished batch of work ends on `main` as one new version:** a prerelease (`X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`) until it has been played, a release marked Latest (`X.Y.Z`) once it has; next unused number, never move a tag; the version, `CHANGELOG.md`, the Windows FULL zip and its SHA-256, built and published by the Release workflow from that exact commit; wait for it and verify the public assets before reporting ([releasing](docs/agents/releasing.md)).
- **Every change to `main` goes through a pull request:** the `Protect main` ruleset requires one, with the CI checks Hygiene, Linux Scripts, Windows Build & Tests, Wine Tests and Format & Clippy (changed lines) green; a runtime change (GPU, shaders, audio, pacing, memory, the menu's game hooks) also needs the runtime evidence §3 asks for. A merged branch is deleted; `main` blocks force-push and deletion; never rewrite its history ([releasing](docs/agents/releasing.md#branches)).
- **Branches:** `main` (validated), `amd-test`, `linux-test`, `experimental/vodka-next` (never merged into `main` without runtime validation), and `feature/*`, `fix/*`, `perf/*` or an area prefix for topic branches.
- **Channels:** Nightly (CI artifact of `main`), Prerelease (alpha, beta, rc: not yet played) and Release (Latest: played on Windows NVIDIA); nothing becomes a Release on unit tests alone ([releasing](docs/agents/releasing.md#channels)).
- **Commits carry the maintainer's identity and nothing private:** author and committer are the repo owner's configured GitHub identity; no AI co-author or session trailers, session links, prompts, transcripts, secrets, or private paths in commit messages, PRs, release notes, logs or artifacts; read the staged diff and the final message before every push ([committing](docs/agents/committing.md)).
- **Credit stays:** never drop a human contributor's authorship or `Co-authored-by`, or an upstream licence notice (`LICENSE`, `NOTICE`, `third_party/`).
- **Public history is rewritten only with the owner's written approval** of a specific plan ([committing](docs/agents/committing.md#old-history)).
- **Workflows:** top-level `permissions` read-only; `contents: write` only on a job that publishes; no new secrets without the owner.

## 7. Instruction Files Stay Lean
- `AGENTS.md` (and `CLAUDE.md`, which imports it) holds only invariants and one-line rules; agents load it whole on every task. Detail goes in one doc per activity under `docs/agents/` (`coding.md`, `reviewing.md`, `testing.md`; later e.g. `debugging.md`, `issues.md`), read only for that activity. A new rule adds one line here and its explanation in the activity's doc, not a new file.
