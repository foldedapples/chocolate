# Chocolate

Chocolate is an experimental, open-source Windows compatibility layer for an Xbox Series title.
It is a fork of [CNF Larp](https://github.com/larpcity/larp/tree/v1c2a608-stock-original),
which is itself based on [VIctory](https://github.com/Marvisak/VIctory). It is written in
Rust, with replacement shaders in HLSL.

Chocolate was first published as "Kestrel", then "Harrier"; the old repository URLs redirect here.

**This repository contains no game files, keys or assets.** You need your own copy of the
game. Chocolate is not affiliated with or endorsed by the game's developer or publisher.

> Status: **experimental prerelease**. It builds and its automated checks pass. Booting the
> game, gameplay and frame rate are **not verified yet**; see the release notes.

## Download

Get `chocolate-v<version>-windows-x64-FULL.zip` from [Releases](../../releases). Each zip has a
`.sha256` file beside it. To check the download:

```powershell
(Get-FileHash .\chocolate-v0.1.0-alpha.3-windows-x64-FULL.zip -Algorithm SHA256).Hash
```

## Windows setup

1. Extract the zip to a folder of its own, for example `C:\Games\Chocolate`. Spaces in the path
   are fine.
2. Run `configure.cmd` and give it the folder of your copy of the game. If that folder holds
   more than one `.exe`, it asks which one is the game.
3. Start the game with `series-x.cmd`, or `series-s.cmd` (lighter; try it on 8 GB cards).

`options.ini` holds the frame-rate cap (30/40/60) and the memory budgets. Your saves and
settings (`data\`), mods (`mods\`) and caches (`cache\`) stay inside this folder, apart from
CNF Larp, LarpCity and Darner. Re-running `configure.cmd`, or extracting a newer zip over the
folder, never overwrites `options.ini`, `data\`, `mods\` or `cache\`.

Requirements: Windows 10/11 x64, a Direct3D 12 GPU with Shader Model 6.6, and Microsoft's
[Visual C++ 2015-2022 x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe)
(`configure.cmd` checks for it). Keyboard, mouse and Xbox (XInput) controllers work out of the
box; `bin\SDL3.dll` (optional) adds other pads, and `bin\dlss\` / `bin\fsr\` (optional) hold
NVIDIA's or AMD's upscaler files. See `SETUP.txt` in the zip.

> **Use v0.1.0-alpha.3 or later.** The alpha.1 and alpha.2 zips lack `bin\D3D12\` (Microsoft's
> D3D12 Agility runtime 1.620), and their exe then cannot create a Direct3D 12 device, so the
> game cannot start. alpha.3 includes the runtime, and falls back to Windows' own runtime if it
> is missing, and says so.

## Chocolate Menu

An in-game trainer for story mode, off until you press **F11** (or RB + d-pad left on a pad):
game speed, a memory search / freeze / viewer, the frame-rate cap and upscaler, and cheats
defined in a `cheats.toml` file. The cheats need addresses from your copy of the game and ship
as placeholders. Nothing for online play. See [docs/CHOCOLATE-MENU.md](docs/CHOCOLATE-MENU.md).

<img src="docs/images/chocolate-menu/player.png" alt="Chocolate Menu, Player page" width="640">

## AmericasLauncher

AmericasLauncher has two ways in. Only the first works today; see
[docs/LAUNCHER.md](docs/LAUNCHER.md) for the details.

- **Custom Runner (builds from source):**
  1. Under Custom Runners, add this repository's URL. AmericasLauncher builds it with Cargo
     and finds `chocolate.exe` itself.
  2. Play passes `run "<game exe>" --execute --console series-s|series-x`.
  3. To pin a release, add `#v0.1.0-alpha.3` to the URL. This needs the patch in
     `launcher-patch/`, which has not been compiled yet. Without it, the launcher builds the
     default branch.
- **FULL ZIP:** the launcher's CNF tabs (Original, Community, Larp-AMD) only install from their
  own fixed download sources, and they require `bin\larp.exe`. They cannot install this zip.
  Use the zip on its own, as above. A Chocolate tab in the launcher is planned (docs/LAUNCHER.md).

## Build from source

You need Windows 10 or 11 x64, Rust (the version pinned in `rust-toolchain.toml`; rustup
installs it), Visual Studio 2022 Build Tools (C++), and `dxc` from the Windows SDK.

```powershell
git clone https://github.com/foldedapples/chocolate.git C:\src\chocolate
Set-Location C:\src\chocolate
cargo build --release -p chocolate
target\release\chocolate.exe run "D:\Games\<game>\<game>.exe" --execute --console series-x
```

Keep the checkout at a short path such as `C:\src`. The shader build fails on paths longer than
260 characters.

To build the FULL zip and its checksum into `dist\` (this builds, stages, checks and zips):

```powershell
powershell -ExecutionPolicy Bypass -File tools\package\package.ps1
```

Other builds:
- `--features dstorage-stats`: DirectStorage timers in a release build.
- `--profile diag --features diagnostics`: every diagnostic.
- `--profile tracy --features tracy`: Tracy zones.

Benchmarks: [docs/BENCHMARKING.md](docs/BENCHMARKING.md) and `tools\bench\bench.ps1`.
Source map and port plan: [docs/SOURCE-MAP.md](docs/SOURCE-MAP.md).
VODKA v0.5.1 study and comparison: [docs/VODKA.md](docs/VODKA.md).

## Licence and credits

GPL-3.0-or-later; see [LICENSE](LICENSE). Chocolate builds on code by the contributors of
VIctory, CNF Larp, LarpCity and Darner. [NOTICE.md](NOTICE.md) lists each upstream and the
commit each ported change comes from. Internal crate names (`larp-*`) and `LARP_*` variables
are kept, so upstream ports stay small and readable.
