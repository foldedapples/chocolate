# Pipeline compilation: where the time goes and what a release invalidates

The title creates about 84,000 pipelines: some 60,000 in its first seconds, before its menu
(`crates/larp-gpu/src/pipeline.rs`, `created.rs`), and about 23,500 more when the world loads.
Chocolate keeps three caches between runs. Each is invalidated by something different, and only
one of them involves the graphics driver's compiler, which is where almost all of the time goes.

## The layers

| Layer | Where | Keyed by | Invalidated by | Cost to rebuild |
|---|---|---|---|---|
| Translated shaders (portable: no driver, no adapter) | `%LOCALAPPDATA%\chocolate\cache\shaders` | each program's bytes, plus the translator's identity (`shader_cache.rs` `build`: every `larp_shader::sources()` file, `shader_cache.rs` itself, the loop limit, view-heap limits, wave32, float mode, NVIDIA, translation switches) | a change to any translator source; one of those settings | CPU only (our translator) |
| Pipeline blobs (driver-specific) | `cache\pipelines\blobs-windows-v1-<adapter>-<driver>-<mode>` | a hash of the host description (`blobs.rs` `name`: root signature, DXIL, state text) | a new adapter or driver (folder scope, PR #376); DXIL that changed | the driver's compiler: the expensive part |
| Warm manifest | `warm-manifest-v2-<identity>.bin` beside the blobs, the 8 configurations used last | title pipeline key → blob name | its identity (`manifest.rs` `Parts`) | CPU: translate (or read the translation) and describe every pipeline again to learn the names |

The blob layer is content-addressed. If a new translator produces the same DXIL for a program,
its blob is found and the driver is not called. The shader layer cannot do the same: until a
program is translated again, nothing can tell whether the new translator's output is identical.

## Measured costs (from the code's own records)

- Everything made anew with an empty driver cache, on 12 threads and 32 GiB: 8 workers took
  2,104 s, 9 took 1,854 s, 12 took 1,723 s (`make.rs`, `default_workers_for`).
- Offline on 32 threads: 83,579 pipelines in 253 s (`make.rs`, `worker_count`).
- Driver compiles slow each other down. With 8 in flight each took 1.24× as long; with 24 in
  flight, 2.06×. More workers than memory and cores allow do not finish sooner.

The worker count is already hardware-aware: three quarters of the logical processors, capped by
installed RAM (4 workers at 16 GiB or less, 6 at 24, 12 at 32, 16 at 64), and raised to one per
logical processor (within the RAM cap) while the title is held at its menu.

## Why updates recompiled

1. **The warm manifest was discarded by every release.** Its identity hashed the whole
   `chocolate.exe`, which embeds the version and commit. A release that touched only the menu,
   audio, locales or docs still made the first start describe all ~84,000 pipelines again, though
   every blob was on disk. Fixed by `pipelines/manifest-identity`: the identity now holds a hash
   of the crates a description follows from (larp-gpu and the workspace crates under it, found
   through their `Cargo.toml` files), `Cargo.lock`, the toolchain, target, optimization level and
   features. It no longer includes the application, larp-hle (menu, audio), larp-game,
   larp-loader, locales or the version stamp.
2. **A translator change re-translates everything.** This is correct and has to stay: any
   `larp-shader` change may change any program's DXIL. Programs whose DXIL comes out the same keep
   their blobs, so only the changed programs reach the driver.
3. **A driver update recompiles everything.** This is by design (PR #376): blobs from another
   driver are not valid for this one.

What a wrong manifest entry costs: the pipeline is passed over while warming, then made when the
title first draws with it, which is a hitch and never wrong rendering. The blob is always checked
on disk, and `LARP_WARM_MANIFEST=verify` reports any entry that names a different blob.

## Targets (to measure with `tools/bench/bench.ps1 -Route startup`, cold and warm)

| Start | Target | How to read it |
|---|---|---|
| First launch, empty cache, 12 threads / 32 GiB | ≤ 1,800 s to the menu with input free (today about 1,723 s with 12 workers) | `startup-report` and the `Compiling pipelines` bar |
| Second launch, same build | ≤ 60 s to the menu | the warm manifest passes everything over |
| First launch after a release that does not touch larp-gpu or the crates under it | same as the second launch | new with `pipelines/manifest-identity` |
| First launch after a translator change | translation only, plus the driver for programs whose DXIL changed | count of blobs written in the log |

None of these launch times has been measured on a PC yet. They are what the bench runs have to
confirm.
