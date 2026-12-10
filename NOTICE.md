# Notices

Chocolate is a fork of **CNF Larp** (github.com/larpcity/larp), imported at tag
`v1c2a608-stock-original`, commit `85b5b41a99d7685823ce43854b5f524f3109f536`
("Initial import of larp source (commit 1c2a608, GPL-3.0-or-later)").

Upstream lineage and licences, all preserved:

- **VIctory** (github.com/Marvisak/VIctory) by Marvisak and contributors,
  GPL-3.0-or-later: the base of larp and of this fork.
- **larp / CNF Larp** (github.com/larpcity/larp) and its contributors,
  GPL-3.0-or-later.
- **XCL** (github.com/ivall/xcl), GPL-2.0-only, was used by larp as a
  behavioural reference only; no XCL code is included.
- **Darner** (github.com/tyr0nsur/Darner), GPL-3.0-or-later. Changes ported
  from Darner are separate commits whose messages carry an
  `Ported-from: tyr0nsur/Darner@<commit> <path>` line and the original
  author.
- **LarpCity v1.3.0** (github.com/larpcity/larp, tag `v1.3.0`, commit
  `f2d29fea48a920b608c2e750d25ebfe06e0288c2`), used as a benchmark and
  reference; ports carry `Ported-from: larpcity/larp@<commit> <path>`.

Release zips also carry **Microsoft's DirectX 12 Agility SDK runtime** (`bin\D3D12\D3D12Core.dll`
and `d3d12SDKLayers.dll`, NuGet package `Microsoft.Direct3D.D3D12`). It is Microsoft's software,
distributed unmodified under Microsoft's licence, which ships beside it as
`bin\D3D12\LICENSE-Microsoft-D3D12.txt`. It is not covered by the GPL, and nothing in this project
is from or endorsed by Microsoft.

The internal crate names (`larp-core`, `larp-gpu`, ...) and the `LARP_*`
environment variables are kept on purpose: they keep upstream ports
reviewable as small diffs, and AmericasLauncher's CNF settings keep working.

## Ported changes in this fork

| Chocolate commit | Source | Authors |
|---|---|---|
| `df25d701`, `8dc72329` | larpcity/larp #3951, squash-merged as `447b9cb` (in v1.3.0): a DirectStorage file handle per worker, seek-penalty check | aptenstudio (PR), merged by Dr.Jumbled |
| `6143118d` | tyr0nsur/Darner@f8a651e `crates/darner-gpu/src/smallcard.rs` (budget headroom only) | Darner contributors |
| `7c178e28` | larpcity/larp `c3f96fc6` (D3D12 runtime fallback, `LARP_AGILITY`, delay-loaded `d3d12.dll`; itself ported from VIctory-NVIDIA `0f0ada19`, `e69e39c5`) and `f30f2214` (#2133, checked arithmetic), as in v1.3.0 `apps/larp/src/agility.rs` | ABDULKADİR ATEŞ; turnip |
| `0f559dc0` | larpcity/larp `cf2ef8f` (view finish job spinning on an object the instance map lacks), cherry-picked | Molier |
| `e5e7585d`, `244053c8` | larpcity/larp `7c24b49` (#709, range allocator's slot ensure under its lock), cherry-picked; itself from Victory-xmem PR #466 | deebsy; vMohammad24 |
| `51d8c72e` | larpcity/larp `1822959` (audio mix lock leak; the patch only, not its logging hook) | ktaylor9200 |
| `72f8fb49` | larpcity/larp `97bf394` (cap on ownerless placed views), cherry-picked | mikakod |
| `9a6f2c25`, `0ceaaa31` | larpcity/larp `0cf2a35` (#2378) and `f2f86d2` (#5065), cherry-picked | vanya890 |
| `bff0943b` | larpcity/larp `0f50bf7` (#5356, the decoded-result store keeps 10 GB free) | Jeff Mitchell |
| `b6ea9fca` | larpcity/larp `apps/larp/src/nvprofile.rs` at `c69a290` (`dfb445b`, `4b5b77a`, `038761e`, `fa29b64`), itself from Darner's `nvprofile.rs` | gamingwithhomie, Kal0s-design, xinxin, Logan; tyr0nsur |
| `ae642110` | tyr0nsur/Darner `3ff9641` (D3D12MA without the constexpr mutex constructor); the D3D12Core version check follows Darner `231e403` | trustno1-coder |
| `d6599bd0` | skuza-oss/vodka@9ac7af7 `crates/larp-gpu/src/draw.rs` `Sent::constants`: root constants sent by changed span (re-ported by hand; VODKA has a separate history) | skuza-oss (VODKA, GPL-3.0-or-later) |

LarpCity contributors whose commits the port plan names (docs/SOURCE-MAP.md) include
gamingwithhomie, Dr.Jumbled, Zeref, Thiago Diogo, eyyun, mikakod, hederbrian, Kirk Sweeney,
biega-dev, erdtreefaithful, Oztürk Yunus, ExzoTikStyle, Bruno Maeda, Bud-Open, vanya890 and
jstBRA. Each future port records its source commit and author in its commit message.
