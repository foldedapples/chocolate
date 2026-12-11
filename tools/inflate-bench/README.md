# inflate-bench

Compares zlib-rs 0.6.8, the inflate Chocolate's DirectStorage path uses
(`crates/larp-hle`, `dstorage.rs`, a reused per-thread `Inflate` state), with
libdeflate (`libdeflater` 1). Both decode whole buffers of known output size.
The data is synthetic and shaped like streamed assets: BC1-like blocks,
mesh-like f32 vertex runs, and sparse buffers, from 64 KiB to 4 MiB. No game
data is used.

```powershell
# libdeflate's C11 atomics need /std:c11 under MSVC 14.4x
$env:CFLAGS_x86_64_pc_windows_msvc = '/std:c11'
cargo run --release --manifest-path tools/inflate-bench/Cargo.toml
```

## Preliminary result (not conclusive)

The run was on a Ryzen 5 5600X with Windows 11, on 2026-12-11. **Four other
builds were running at the same time, so the numbers are noisy.** Rerun on an
idle machine before drawing any conclusion.

Speed-up of libdeflate over zlib-rs, by buffer size:

| Data | 64 KiB | 256 KiB | 1 MiB | 4 MiB |
|---|---|---|---|---|
| BC-like | 1.34× | 1.18× | 1.36× | 1.31× |
| mesh-like | 1.38× | 1.27× | 1.06× | 1.85× |
| sparse | 0.89× | 1.65× | 1.30× | 1.41× |

Absolute throughput was about 0.3–2.1 GB/s.

## Whether it matters

Switching would only help if inflate is a real share of streaming time in game.
The dstorage stats (`Phase::Inflate`) from a play session have to show that
first. Switching would also add a C dependency with an MSVC build flag.
Without that evidence, it does not meet AGENTS.md's bar for perf PRs.
