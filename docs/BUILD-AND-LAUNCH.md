# Building and launching Chocolate and the three reference runners (Windows)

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
  install or extract the package yourself. Without it Chocolate (like LarpCity since
  `c3f96fc6`) runs on Windows' own D3D12 runtime and prints `D3D12 runtime: asking Windows for
  SDK version ...`; stock CNF and the published Chocolate alpha.1/alpha.2 zips instead get no
  device at all (`0x887E0003`).

## Build all four at the pinned commits

```powershell
New-Item -ItemType Directory -Force C:\src | Out-Null; Set-Location C:\src
git clone --branch v1c2a608-stock-original https://github.com/larpcity/larp.git cnf-stock
git clone --branch v1.3.0 https://github.com/larpcity/larp.git larpcity-v1.3.0
git clone https://github.com/tyr0nsur/Darner.git darner; git -C darner checkout f8a651eb678138da0d89122c5c36a8ec99b8c9fa
git clone <your Chocolate remote> chocolate   # or copy this repo here
```

```powershell
Set-Location C:\src\cnf-stock;       cargo build --release -p larp      # target\release\larp.exe
Set-Location C:\src\larpcity-v1.3.0; cargo build --release -p larp      # target\release\larp.exe
Set-Location C:\src\darner;          cargo build --release -p darner    # target\release\darner.exe
Set-Location C:\src\chocolate;         cargo build --release -p chocolate   # target\release\chocolate.exe
```

Check the commits you built:

```powershell
foreach ($d in 'cnf-stock','larpcity-v1.3.0','darner','chocolate') { "$d $(git -C C:\src\$d rev-parse HEAD)" }
```

Expected: cnf-stock `85b5b41a…`, larpcity-v1.3.0 `f2d29fea…`, darner `f8a651eb…`.

## Launch directly

Paths with spaces must be quoted. `--console` takes `series-x` (default) or `series-s`.

```powershell
& 'C:\src\chocolate\target\release\chocolate.exe' run 'D:\My Games\Title\title.exe' --execute --console series-s
```

Optional budgets for smaller cards (validated: stream 256–65536 MB, card 0 or 1024–65536 MB):

```powershell
& 'C:\src\chocolate\target\release\chocolate.exe' run 'D:\My Games\Title\title.exe' --execute --stream-budget 3072 --card-budget 6144
```

Chocolate prints its resolved folders, budgets and every `LARP_*` variable at the top of the log.
Its cache and saves live in `%LOCALAPPDATA%\chocolate\cache` and `%LOCALAPPDATA%\chocolate\data`;
stock larp and LarpCity use `%LOCALAPPDATA%\larp\…`. Copy saves between them with
`<data>\<TITLEID>\storage`.

## Launch through AmericasLauncher

See [LAUNCHER.md](LAUNCHER.md).

## Benchmark

See [BENCHMARKING.md](BENCHMARKING.md) and `tools\bench\bench.ps1`.
