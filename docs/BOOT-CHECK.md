# Will the game start and keep running? (checked 2026-12-10)

No game files were on the development PC, so this was checked from source,
not by playing. Three things were compared:

1. Chocolate against stock CNF Larp (`85b5b41`), line by line, for anything
   Chocolate changes on the way to the game starting.
2. LarpCity's main branch (`c69a290`, about 1,300 commits after stock, plus
   the `v1.3.1-rc.4` release line), its crash guide
   (`docs/troubleshooting-and-crashes.md`) and FAQ, for fixes to crashes,
   hangs and device removals on Windows with NVIDIA.
3. VODKA (`v0.5.2`, `9ce1d88`) and Darner (`765078c`), their new commits
   since the versions studied before (VODKA `f57e5a4`, Darner `f8a651e`).

## Chocolate against stock

Nothing Chocolate changes stands in the way of a start. These were checked:

- **Launch command.** It is stock's: `run "<game exe>" --execute`, plus
  `--console`.
- **Direct3D 12.** `d3d12.dll` is a delay-load import (`dumpbin /imports` on
  the alpha.3 exe), so `agility::choose` sets the version before Windows reads
  it. The exe exports `D3D12SDKVersion` and `D3D12SDKPath`.
- **Root constants by changed span (VODKA port).** What the list holds is
  forgotten whenever a root signature is set (`Sent::begin`), and when heaps
  change or the list's state is set again (`host_roots` cleared). The partial
  send relies on exactly the tracking that stock's skip of an unchanged block
  already relies on.
- **DirectStorage handle per worker (LarpCity #3951).** It falls back to the
  one shared handle on drives that seek, on drives that can't tell, and when
  reopening a file fails. Three unit tests cover this.
- **Small-card headroom.** It applies only under 7.5 GB, so it does not touch
  a 12 GB card.
- **Packaged builds.** They carry no source path (`policy.rs`). An empty path
  fails `canonicalize`, so the inside-the-repo check is skipped as intended.

## Ported

| Fix | What it stops | Source |
|---|---|---|
| View finish job spins on a missing object (`cf2ef8f`) | The game hangs after the binoculars scene in chapter 1; the title's watchdog then ends it | larpcity/larp, Molier |
| Range allocator's slot ensure under its lock (`7c24b49`) | Hang (a cycle in the free lists) or a wild write when two workers race | larpcity/larp #709, deebsy; from Victory-xmem PR #466 (vMohammad24) |
| Audio mix keeps its lock (`1822959`, the patch only) | Crash at `+0x4dcbc9d` about 15 s in when the playback device setup fails (seen with spatial sound never set) | larpcity/larp, ktaylor9200 |
| Cap on ownerless placed views (`97bf394`) | The view table grows for the whole run; frame time doubled and memory reached 16.7 GB over 70 minutes | larpcity/larp, mikakod |
| Sparse unmaps after copy-queue writes (`0cf2a35`) | Unmapping tiles still being written, a possible device removal | larpcity/larp #2378, vanya890 |
| Unknown free space treated as none (`f2f86d2`) and the decoded-result store keeps 10 GB free (`0f50bf7`) | The store filling the drive (about 55 GB over 30 hours, then a device removal at 5 GB free, #5223) | larpcity/larp #5065 (vanya890), #5356 (Jeff Mitchell) |
| `chocolate nv-profile` and the check before a run | NVIDIA's 512 MiB default shader heap fills after the loading screen and the card is lost (`0x887A0005`). LarpCity's crash guide names this the usual cause on NVIDIA | larpcity/larp `nvprofile.rs` (gamingwithhomie, Kal0s-design, xinxin, Logan), from Darner (tyr0nsur) |
| D3D12MA without the constexpr mutex constructor | Crash at the first lock (`MSVCP140+0x12f70`) with a Visual C++ runtime older than 14.40 | Darner `3ff9641`, trustno1-coder |

`configure.cmd` also gained four checks:

- **NVIDIA shader heap.** It reads the heap and offers to set 2048 MiB (Y/n,
  administrator prompt).
- **`bin\D3D12\D3D12Core.dll`.** It warns if the file is not version 1.620.
  Darner `231e403` saw Windows refuse Direct3D 12 with an older file.
- **Game executable.** It warns if the executable is not the one build the
  fixes are made for.
- **Run warning.** `run` now prints a WARNING for an unknown build.

## Not ported, and why

These were left out because they don't apply to this PC or setup, carry
higher risk, or have no real-world report:

- **Alias pool raised to 0xFFFF pages (`b9dc437`).** This is only on
  LarpCity's release line; main keeps 0x8000. It was seen only on Series X at
  3840x2160 native with every option at ultra.
- **UI pool for a custom resolution (`5a6b1df`).** Chocolate has no
  resolution setting to trigger it.
- **Series S FidelityFX fallback (`fbd0f96`).** It only matters when no PC
  upscaler answers.
- **Barrier scopes for copies of GPU-owned buffers (`c2821e4`).** This is a
  correctness fix with no reported crash.
- **Low 4 GiB cushion (`151d91f`).** The evidence is for AMD only.
- **Stale per-heap caches after a heap is destroyed (`3b064aeb`).** It
  conflicts in `draw.rs`, and no report shows it reached by a real game.
- **Fence lifetime in held queue waits (`6e1c82a`), the blocking fence wait
  (`1a28577`), and the xasync races.** No real-world hit has been reported.
  Watch the log for `fence: a blocking wait (no event) is not implemented`.
- **VODKA's COM use-after-free fix.** It is for VODKA's own deferred lists,
  which stock does not have.
- **VODKA's shader-replace safeguard.** It only helps when foreign `.dxil`
  files are copied into `bin\shader-replace`.
- **Darner's spatial-audio fallback (`fd0e1aa`).** It brings sound back after
  the stall above; the ported patch already stops the crash.

## What still needs the game

None of this can be confirmed without your copy of the game.

- **Matching build.** The fixes apply only when your executable is the build
  in the tables: BLAKE3 `b99f876b74d4a77f…`, "Xbox Series master".
  `configure.cmd` and the run say so when it is not.
- **Hook placement.** Each hook checks the game's bytes before patching. On
  the matching build, a `hook: ... not patched` line in the log means a byte
  check failed.
- **Untested end to end.** The game starting, playing past chapter 1, long
  sessions, sound, and frame rate are all untested.
