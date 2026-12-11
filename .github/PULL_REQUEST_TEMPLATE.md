## Summary
<!-- What this PR fixes or improves, in two or three sentences. Link the issue: Fixes #123 -->

## Should This Land? (Required — see `AGENTS.md` §3)
- **Linked issue & reproduction:** *(Fixes #... — how was the bug reproduced or the bottleneck profiled on current `main`? Blind "fix X" / "optimize CPU" PRs without a repro or profile are parked or declined)*
- **Why this is the simplest fix:** *(why it is needed, and why a smaller change would not do)*
- **Project goal (`goal:*`):** *(shader-compile-speed / pipeline-caching / stability-crashes / frame-pacing-perf / visual-accuracy / amd-linux-parity / input-audio-ux / security-ci)*
- **Net cost:** *(approx. lines added/removed, new dependencies, new hot-path work, new `unsafe`)*
- **New `LARP_*` env vars / settings:** *(None — or each one with the plan to make it default or remove it)*
- **Overlapping open PRs:** *(None — or the PR numbers and how this relates)*

## Problem and root cause
<!-- The exact code path, D3D12/Vulkan rule, driver or timing behaviour behind the bug or bottleneck. -->

## Implementation
<!-- What changed and why this way. Affected subsystems (GPU, shader, audio, input, memory, loader, launcher, Linux, CI, docs). Architectural changes are explained here before merge. -->

## Upstream references
<!-- None — or repo + commit for each ported fix (LarpCity, VODKA, Darner, ...), its author, and how it was adapted. -->

## Shader / Pipeline Cache Impact
<!-- Check ONE and add the matching cache:* label. It goes into the release notes (docs/releases.md). -->
- [ ] **NONE**: changes nothing in the shader cache key (tests, comments, docs and version bumps are not part of it)
- [ ] **PARTIAL**: changes a scoped translator module, a rule by hash or a replacement shader. Programs that re-translate: *(e.g. 12 of 1,110)*
- [ ] **FULL re-translate**: changes a core translator file (`larp_shader::sources()`), `crates/larp-gpu/src/shader_cache.rs` or a translator switch default
- **Pipelines that rebuild:** *(0 if the DXIL is byte-identical and blob names are unchanged; otherwise roughly how many, and why)*

## Hardware compatibility
- [ ] Safe for **Windows NVIDIA** on `main`
- [ ] AMD-specific (gated with `is_amd()` or targets `amd-test`)
- [ ] Intel-specific (gated on the adapter vendor id)
- [ ] Linux / Proton-specific (gated with `on_wine()` or in `linux/` scripts)
- **Verified on:** *(which of NVIDIA / AMD / Intel / Linux were actually run; the rest is unverified)*

## Validation level
<!-- Highest level reached, and nothing above it. See docs/agents/testing.md#validation-levels -->
- [ ] Not tested
- [ ] Static analysis
- [ ] Unit-tested
- [ ] Integration-tested
- [ ] Synthetic benchmark (measures a mechanism, not gameplay)
- [ ] Hardware-tested
- [ ] In-game tested
- [ ] Extended gameplay tested

**Hardware / in-game record** *(if run)*: CPU · GPU + driver · OS build · RAM / VRAM · Chocolate version + commit · profile · settings + resolution · cache cold/warm · duration · results

## Checks run
<!-- Tick only what you ran yourself; say which toolchain (`rustc -V`). Do not tick what you left to CI. -->
- [ ] Regression / unit test added (fails without the fix)
- [ ] `cargo test --workspace` — *(passed / failed / ignored counts)*
- [ ] `cargo check --workspace --features diagnostics`
- [ ] `cargo build --release -p chocolate`
- [ ] `cargo clippy --workspace --all-targets --features diagnostics` — no new findings in changed files
- [ ] `cargo fmt --all -- --check` — changed files formatted
- [ ] GPU cache change: `cargo test -p larp-gpu legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
- [ ] Toolchains: *(MSVC `rustc -V` … / GNU `rustc -V` … or "GNU not run")*

## Before / After evidence (required for `perf`, `shader` and `gpu` PRs)
- **Method:** *(machine, base vs head commit, alternating runs, medians)*
- **Results:** *(native FPS, 1% lows, frame-time p50/p99, CPU/GPU use, RAM/VRAM, compile time, audio underruns — what applies)*
- **Shader / GPU spec check:** *(for `larp-shader/` or `larp-gpu/`: wave32 NVIDIA and wave64 AMD impact; Debug Layer / validation / DRED)*

## Risks and rollback
- **Known risks / possible regressions:**
- **Licensing and attribution:** *(new third-party code or assets and their licences; authors credited — or "none")*
- **Rollback:** *(revert this PR's squash commit; anything else to undo, e.g. a cache folder or setting)*

## Hygiene
- [ ] One focused change (no unrelated refactors or bundled features)
- [ ] Every changed line reviewed by the author; `locales/*.json` still valid
- [ ] No binaries (`.exe`, `.dll`, `.pdb`, `.zip`), game files, dumps, keys, credentials or repack links
- [ ] `linux/*.sh` / `linux/*.env` edits are pure **LF** and pass `bash -n`
- [ ] Native Windows PSO blob scoping in `crates/larp-gpu/src/pipeline/blobs.rs` (PR #376) unchanged
