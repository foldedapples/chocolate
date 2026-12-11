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

## Launch through AmericasLauncher

See [LAUNCHER.md](LAUNCHER.md).

## Benchmark

See [BENCHMARKING.md](BENCHMARKING.md) and `tools\bench\bench.ps1`.
