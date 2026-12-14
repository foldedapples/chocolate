# Notices

Chocolate is built on **LarpCity** (github.com/larpcity/larp) at tag `v1.3.1-rc.4`, commit
`68ab8ca4225e43c7211ad1c96bd2a43694b760ef`, with its whole history kept. LarpCity is itself
CNF Larp with its community's changes. Chocolate's own commits come after that one.

Upstream lineage and licences, all preserved:

- **VIctory** (github.com/Marvisak/VIctory) by Marvisak and contributors,
  GPL-3.0-or-later: the base of larp.
- **larp / CNF Larp / LarpCity** (github.com/larpcity/larp) and its contributors,
  GPL-3.0-or-later. Their authorship is in the git history.
- **XCL** (github.com/ivall/xcl), GPL-2.0-only, was used by larp as a
  behavioural reference only; no XCL code is included.
- **VODKA** (github.com/skuza-oss/vodka), v0.5.4, commit `901ec6c`, GPL-3.0-or-later.
  VODKA has a history of its own, so its changes are re-ported by hand; each commit
  message names the VODKA file or commit it follows.
- **Darner** (github.com/tyr0nsur/Darner), GPL-3.0-or-later. Ports name the Darner
  commit and author in their message.

Release zips also carry **Microsoft's DirectX 12 Agility SDK runtime** (`bin\D3D12\D3D12Core.dll`
and `d3d12SDKLayers.dll`, NuGet package `Microsoft.Direct3D.D3D12`). It is Microsoft's software,
distributed unmodified under Microsoft's licence, which ships beside it as
`bin\D3D12\LICENSE-Microsoft-D3D12.txt`. It is not covered by the GPL, and nothing in this project
is from or endorsed by Microsoft.

## Changes in this fork (on top of LarpCity v1.3.1-rc.4)

| Change | Source | Authors |
|---|---|---|
| D3D12MA built without the constexpr mutex constructor | tyr0nsur/Darner `3ff9641` | trustno1-coder |
| Chocolate Menu (F11 trainer for story mode) | Chocolate | foldedapples |
| Chocolate Menu's actions: the trainer engine in `third_party/m0-trainer-engine` (source and address tables unchanged; `ORIGIN.md` there) | AntiDajjal/m0-mod-menu `de9cd0e` (v1.7.5), GPL-3.0-or-later | Moiz Chouhan |
| Chocolate Menu's controls (Search and Favorites first in a list, Tab / Y for a favorite, number-pad navigation): the interaction patterns described in the project's public docs; no code or text taken | joeplenty/menyoo-dx12 `docs/`, MIT | joeplenty |
| Series S by default on cards of 8.5 GB or less | VODKA's launcher default; LarpCity's own figures (2-12 fps on 8 GB as Series X) | foldedapples |
| Runtime installer: the pinned download addresses and SHA-256s of `packaging/windows/bin/runtimes.json` | skuza-oss/vodka `scripts/get-runtimes.ps1` at `8c65543` (v0.5.5); each re-checked against its publisher | skuza-oss |
| Release builds with fat LTO, one codegen unit | skuza-oss/vodka `scripts/build-release.ps1` | skuza-oss |
| RT replacement shaders: counters only in diagnostics, procedural primitives skipped | skuza-oss/vodka `d582f18`, `c446437` | skuza-oss |
| Power-throttling opt-outs as separate calls (EcoQoS off on Windows 10) | skuza-oss/vodka `crates/larp-hle/src/runtime.rs` | skuza-oss |
| Record set guard (`apps/chocolate/src/record_guard.rs`, `RecordSetGuard` in `crates/larp-game/src/hooks.rs`): stops the title's 16-bit record-set capacity from overflowing into the heap | tyr0nsur/Darner `57764a64` `apps/darner/src/record_guard.rs` (earlier Darner by TrustNo1); names changed only | trustno1-coder |
| Fallback upscaling when NGX refuses DLSS for the sizes asked (`crates/larp-gpu/src/upscale_fallback.rs`, its hook in `dlss.rs`): a bilinear stretch instead of a frozen picture | tyr0nsur/Darner `57764a64` `crates/darner-gpu/src/upscale_fallback.rs`; switch renamed `LARP_UPSCALE_FALLBACK` | trustno1-coder |
| `chocolate pc-setup`: its checks and thresholds (game files, NVIDIA driver floor 572.16, NVIDIA driver number from the user-mode version, GPU preference, hardware scheduling, remappers, overlays, free space, RAM) | skuza-oss/vodka `launcher/src-tauri/src/pcsetup.rs` at `8c65543` (v0.5.5); reworked: no file is deleted, system changes need a typed yes | skuza-oss |
| Top-level RT structures built for fast trace (`LARP_RT_FAST_TRACE=0` turns it off) | skuza-oss/vodka `crates/larp-gpu/src/rt.rs` `fast_trace_flags` | skuza-oss |

The internal crate names (`larp-core`, `larp-gpu`, ...) and the `LARP_*` environment variables
are LarpCity's and are kept on purpose: upstream changes stay small diffs to take, and
AmericasLauncher's settings keep working.
