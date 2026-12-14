# Building and launching Chocolate and the reference runners (Windows)

## Requirements

- Windows 10/11 x64, Git, Visual Studio 2022 Build Tools with the C++ workload.
- Rust via rustup. Each repo pins **1.98.1** in `rust-toolchain.toml`; rustup installs it on first build.
- `dxc.exe`: the Windows 11 SDK (10.0.26100) ships it; set `DXC` to override.
- **Clone to a short path** (for example `C:\src`). The shader build step passes absolute
  paths to `dxc`, and a checkout under a deep folder fails with "The system cannot find the
  path specified" (MAX_PATH). Cargo resolves junctions and `subst`, so neither works around it.
- At run time a `D3D12\` folder with `D3D12Core.dll` and `d3d12SDKLayers.dll` from
  NuGet `Microsoft.Direct3D.D3D12` 1.620.2 (`build/native/bin/x64`) belongs beside the exe.
  AmericasLauncher installs it automatically; for a direct launch, copy it from a launcher
  install or extract the package yourself. Without it Chocolate (like LarpCity) runs on
  Windows' own D3D12 runtime and prints `D3D12 runtime: asking Windows for SDK version ...`;
  stock CNF instead gets no device at all (`0x887E0003`).

## Build them at the pinned commits

```powershell
New-Item -ItemType Directory -Force C:\src | Out-Null; Set-Location C:\src
git clone --branch v1c2a608-stock-original https://github.com/larpcity/larp.git cnf-stock
git clone --branch v1.3.1-rc.4 https://github.com/larpcity/larp.git larpcity-rc4
git clone --branch v0.5.4 https://github.com/skuza-oss/vodka.git vodka   # NVIDIA RTX only
git clone https://github.com/tyr0nsur/Darner.git darner; git -C darner checkout f8a651eb678138da0d89122c5c36a8ec99b8c9fa
git clone <your Chocolate remote> chocolate   # or copy this repo here
```

```powershell
Set-Location C:\src\cnf-stock;       cargo build --release -p larp      # target\release\larp.exe
Set-Location C:\src\larpcity-rc4;    cargo build --release -p larp      # target\release\larp.exe
Set-Location C:\src\vodka;           cargo build --release -p larp --bin vodka   # target\release\vodka.exe
Set-Location C:\src\darner;          cargo build --release -p darner    # target\release\darner.exe
Set-Location C:\src\chocolate;         cargo build --release -p chocolate   # target\release\chocolate.exe
```

Check the commits you built:

```powershell
foreach ($d in 'cnf-stock','larpcity-rc4','vodka','darner','chocolate') { "$d $(git -C C:\src\$d rev-parse HEAD)" }
```

Expected: cnf-stock `85b5b41a…`, larpcity-rc4 `68ab8ca4…`, vodka `901ec6c…`, darner `f8a651eb…`.
Chocolate itself is LarpCity `68ab8ca4` plus its own commits (NOTICE.md).

## Running a source build in place

`cargo build --release -p chocolate` makes `target\release\chocolate.exe` and compiles the replacement shaders into `target\shader-replace\`, which `target\release\chocolate.exe` finds on its own. The other runtime files are redistributable SDK files that are not in this repository. The **FULL** release package carries the D3D12 runtime; DLSS, FSR and Streamline are downloaded from NVIDIA and AMD by `runtimes.cmd` ([RUNTIMES.md](RUNTIMES.md)). To run `target\release\chocolate.exe` where it was built, give it each piece, or install them all beside it with `powershell -ExecutionPolicy Bypass -File packaging\windows\bin\runtimes.ps1 -Action All -Destination target\release`:

| Runtime piece | Where `chocolate.exe` looks | For `target\release\chocolate.exe` |
|---|---|---|
| Replacement shaders | `LARP_SHADER_REPLACE`, else `shader-replace\` beside `chocolate.exe`, else the build tree's `target\shader-replace` | Nothing to do: `target\release\chocolate.exe` finds `target\shader-replace` on its own (#1897). With a custom `CARGO_TARGET_DIR`, set `LARP_SHADER_REPLACE` to that folder's `shader-replace`. Do not point it at `shaders\replace\`: those are the HLSL sources, and every file there is refused. |
| Agility SDK (D3D12 runtime) | `D3D12\D3D12Core.dll` beside `chocolate.exe` | Copy the package's `bin\D3D12\` folder to `target\release\D3D12\`, or take `D3D12Core.dll` and `d3d12SDKLayers.dll` from `build\native\bin\x64\` of the NuGet package [`Microsoft.Direct3D.D3D12` 1.620.2](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2) (the version `apps/chocolate/src/agility.rs` asks for). Without it, Chocolate runs on Windows' own D3D12 runtime, logs `D3D12 runtime: asking Windows for SDK version ... (no D3D12\D3D12Core.dll beside chocolate.exe)`, and byte-offset buffer views are off. |
| DLSS | `LARP_DLSS_PATH`, else `dlss\` beside `chocolate.exe` | `runtimes.ps1 -Action Install -Components DLSS -Destination target\release` (above) puts it in `target\release\dlss\`; or set `LARP_DLSS_PATH` to a folder with `nvngx_dlss.dll`. |
| FSR | `LARP_FSR_PATH`, else `fsr\` beside `chocolate.exe` | `runtimes.ps1 -Action Install -Components FSR -Destination target\release` puts it in `target\release\fsr\`; or set `LARP_FSR_PATH` to it. With neither, FSR is unavailable. |
| SDL3 (pads, optional) | `LARP_SDL_PATH`'s folder, else `SDL3.dll` beside `chocolate.exe` | Not in the release package. If you want it (Switch Pro, 8BitDo and generic pads), take `SDL3.dll` from an official SDL 3.4.x or newer Windows x64 release, as in [controls-and-input.md §3](controls-and-input.md#3-other-controllers-via-sdl3-switch-pro-8bitdo-generic-bluetoothusb-pads). Put it in `target\release\`, or set `LARP_SDL_PATH` to its folder. A DualSense read through SDL gets no adaptive triggers or light bar effects. Without it, Chocolate's own backend reads XInput pads and DualSense / DualShock 4 pads over HID. By default it reads the PlayStation pads only while no XInput pad is connected. `LARP_DUALSENSE=1` reads both kinds, and `LARP_DUALSENSE=0` reads no PlayStation pad. |

`chocolate.exe` links the Visual C++ runtime dynamically (it imports `MSVCP140.dll` and `VCRUNTIME140.dll`). Copied to a PC without the [Visual C++ 2015-2022 x64 Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe), it will not start, so install that there first.

With no DLSS or FSR folder, nothing answers the title's upscaler and its own path runs; on NVIDIA with `series-s` that path can leave the 3D scene black (#81). Give Chocolate the `dlss\` folder (or `LARP_UPSCALER=dlss` with `LARP_DLSS_PATH`) before reporting a black picture from a source build.

A launch from the repository root, in PowerShell:

```powershell
$env:LARP_DLSS_PATH = 'C:\path\to\dlss'      # folder with nvngx_dlss.dll
$env:LARP_UPSCALER  = 'dlss'
& .\target\release\chocolate.exe run "C:\path\to\game_scarlett_master.exe" --execute --console series-s
```

## Launch directly

Paths with spaces must be quoted. `--console` takes `series-x` or `series-s`; without it,
Chocolate picks Series S on a card with 8.5 GB or less and Series X otherwise, and says which.

```powershell
& 'C:\src\chocolate\target\release\chocolate.exe' run 'D:\My Games\Title\title.exe' --execute --console series-s
```

Optional budgets for smaller cards, in MB:

```powershell
& 'C:\src\chocolate\target\release\chocolate.exe' run 'D:\My Games\Title\title.exe' --execute --stream-budget 3072 --card-budget 6144
```

Chocolate prints its resolved folders, budgets and every `LARP_*` variable at the top of the log.
Its cache and saves live in `%LOCALAPPDATA%\chocolate\cache` and `%LOCALAPPDATA%\chocolate\data`;
stock larp and LarpCity use `%LOCALAPPDATA%\larp\…`. Copy saves between them with
`<data>\<TITLEID>\storage`.

## The window before the game

![The window before the game](images/prelaunch/launch.png)

`chocolate.exe run ... --execute` opens a small window of its own before the game is loaded: the
console (automatic, Series X, Series S), Chocolate Menu for this start and at every start, the
frame-rate cap, the upscaler and its mode, frame generation, the window itself, and Restore
defaults. **Launch** saves your changes to the title's `settings.ini` and `menu_style.ini` (the
files F10 writes) and starts the game; **Launch without saving** uses them for this start only;
**Quit** or Esc closes it and starts nothing. Arrows choose and change, Enter selects; the
mouse works too once it moves (a right click steps a value back). An Xbox-style (XInput) controller
works: the D-pad chooses and changes, A selects, B quits. The window is closed and freed before
the game starts, so nothing of it runs during play.

On a game's first start on a graphics card, auto-optimize writes its recommended settings before
the window opens, so the window shows what the start will use; quitting the window keeps them (the
next start would have written the same).

What a command-line option or variable fixes is shown greyed with its source: the packaged
`series-x.cmd` / `series-s.cmd` pass `--console`, and `options.ini`'s `frame_rate` arrives as
`LARP_FRAME_RATE`, so those rows are fixed there (change them in `options.ini` or start the other
script). AmericasLauncher's custom runner passes no `--console`, so every row is free.

- `--no-prelaunch` starts without it, this once (scripts, benchmarks: `tools\bench\bench.ps1` and
  `tools\dev\dev.ps1` pass it).
- `--prelaunch` shows it this once even where it was turned off.
- Off for every start: its own row, or F10 -> Display -> *Starting the game* (kept as
  `prelaunch = 0` in `menu_style.ini`).
- It is not shown without `--execute`, or where the process has no desktop to show it on (a
  service).
- It is not shown again when the running game starts a new run of itself: F10's Restart, or the
  title's own relaunch. Those pass `--no-prelaunch`, and `--menu` when the window chose Chocolate
  Menu for this start. *Launch without saving*'s other choices last until the process ends: the
  new run reads the files.
- Under Wine/Proton (Linux, Steam Deck) it is off unless `prelaunch = 1` is kept or `--prelaunch`
  is given: it has not been tried there yet.

The window is English only for now (its lettering has Latin capitals only).

## Launch through AmericasLauncher

See [LAUNCHER.md](LAUNCHER.md).

## Benchmark

See [BENCHMARKING.md](BENCHMARKING.md) and `tools\bench\bench.ps1`.
