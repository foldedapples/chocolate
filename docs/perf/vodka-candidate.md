# A Chocolate candidate on VODKA v0.5.5: plan

VODKA (skuza-oss/vodka) is Chocolate's main upstream reference and benchmark. This page records
how a Chocolate build on VODKA v0.5.5 (`8c65543`) would be made, why it has not been made yet,
and what is ported from VODKA in the meantime.

## Why there is no candidate branch yet

Chocolate is LarpCity plus Chocolate's own work. VODKA forked earlier and went its own way.
Between Chocolate `main` and VODKA v0.5.5 the shared crates differ by:

| Crate | Files that differ | Lines of diff |
|---|---|---|
| larp-core | 9 | 1,050 |
| larp-gpu | 142 | 67,581 |
| larp-hle | 68 | 16,948 |
| larp-shader | 45 | 31,252 |
| larp-game | 10 | 2,765 |

VODKA also has crates Chocolate lacks (larp-pipeline, larp-tracy, larp-ultrawide, larp-opus).

A candidate means taking VODKA's crates and moving onto them everything that makes Chocolate
Chocolate: the menu and trainer (which hook the renderer's overlay and the title's state), the
save folder (`%LOCALAPPDATA%\chocolate`), the controls, the runtime installer, `pc-setup`, the
packaging and release checks, plus LarpCity's AMD, portability and shader fixes that VODKA does
not have. Each of the ~120,000 differing lines needs a choice between three trees.

The rule for promotion is that the candidate beats today's Chocolate in the
[compatibility matrix](compatibility-matrix.md) on both test machines. That needs the game and
the hardware. Until someone can run those benchmarks, a candidate branch could be built but
never promoted, and it would fall further behind `main` with every change. So it is not built yet.

## How to build it, once benchmarks can run

1. Baseline first: fill the matrix for `chocolate`, `vodka-v0.5.5` and `vodka-v0.5.4`. If VODKA
   does not clearly beat Chocolate on a route, there is nothing for a candidate to win there.
2. Branch `candidate/vodka-0.5.5` from VODKA `8c65543` (the one branch this work keeps off
   `main`; delete it once it is promoted or dropped).
3. Move Chocolate onto it in this order, building after each step: `apps/chocolate` (CLI, paths,
   saves, controls); runtime installer and `pc-setup`; Chocolate Menu and trainer; packaging and
   release workflow; LarpCity's AMD and Linux fixes behind `is_amd()` / `on_wine()`; shader-replace
   folder and its per-build, per-adapter scoping.
4. Fill the `chocolate-candidate` column. Promote only if it wins on both machines with no
   behaviour row worse; merge it into `main` (no history rewrite) and release it as the next alpha.

## Ported from VODKA in the meantime

`pc-setup` (its checks follow VODKA's launcher `pcsetup.rs`; see NOTICE.md). Earlier VODKA ports
are listed in [upstream-diff.md](upstream-diff.md) and NOTICE.md.

## VODKA audio and pacing work Chocolate does not have

From a reading of the sources (VODKA v0.5.5, LarpCity `main`, Chocolate `main`). Nothing here
was measured, and AGENTS.md wants an issue with a reproduction or a profile, plus before/after
numbers, before any of it lands.

Chocolate's audio is LarpCity's, byte for byte: phone-call audio, XMA overlap carry, the mixer
split from the decoder, `LARP_AUDIO_LOCK`, the reverb bypass and AVX2 convolution are all in.
VODKA's audio is an older separate implementation that lacks the phone-call fix. LarpCity has
no audio or pacing change newer than what Chocolate has.

In the order to try, each one change with a before/after:

| # | Change in VODKA | Problem it targets | Risk |
|---|---|---|---|
| 1 | XMA decode-ahead (60 ms host-side lead) and an immediate refill when the title reads | crackle and dropouts when the decoder thread is late | medium: must keep Chocolate's carry hand-off for phone audio |
| 2 | XMA decoder at HIGHEST plus MMCSS "Pro Audio" (Chocolate: ABOVE_NORMAL, `LARP_XMA_PRIORITY` up to +2) | crackle when the decoder is preempted | low; avoid TIME_CRITICAL on 4–6 core CPUs |
| 3 | Relay and lander threads at ABOVE_NORMAL, MMCSS "Games" above 12 threads | frame-time spikes under background load | low to medium |
| 4 | Streamline swap chain of 2 buffers, not 4 (DLSS frame generation only) | uneven pacing with DLSS-G on RTX 50 | low; one line |
| 5 | Opus decode on worker threads instead of the title's mixer thread | crackle from Opus on the mixer thread | medium to high; may add a poll of delay to voices |
| 6 | Flush denormals on host audio threads only; keep Windows priority boosts | CPU spikes in XMA/Opus/DSP | low |

Not planned: VODKA's 1.5 ms spin before each frame (costs a core; Rust's sleep already uses a
high-resolution timer), asynchronous DSP convolution, libopus (a new C dependency) and the
O(1) XMA packet cursor (small gain).
