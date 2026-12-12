# Running all four runners side by side in AmericasLauncher

Source inspected: isaac-btw/AmericasLauncher `main` @ `62134d805a881de332f89cbf462cb6c9627e72e7`.

## What the launcher actually installs (from its source)

| Launcher entry | Where it downloads from | Exact pinned build? |
|---|---|---|
| Launch → CNF → **Original** | prebuilt `larp.zip`, git.gtahub.st/recklessfish/CNF-Larp releases (`MainWindow.CNF.cs:43-46`) | **No.** A binary from another host, not built from `larpcity/larp@85b5b41`. |
| Launch → CNF → **Community** (LarpCity) | git.gtahub.st/gamingwithhomie69/larpcity releases (`MainWindow.CNF.Community.cs:19-20`) | Only if that release is the one you compare with. Check its startup version line against a local build of `larpcity/larp@68ab8ca` (v1.3.1-rc.4). |
| Launch → **Darner** | `darner.exe` from git.gtahub.st/TrustNo1/Darner and fluxerusercontent links (`link-for-darner/link.txt`) | **No.** Not github.com/tyr0nsur/Darner. |
| Settings → **Custom Runners** 1–3 | `git clone --depth 1` of the URL you enter, then `cargo +stable build --release --workspace`; exe = newest/largest `.exe` in `target\release` (`Services/RunnerService.cs`) | Yes, with the patch below. |

The CNF Original/Community models start via `series-s.cmd` / `series-x.cmd` from their zips, not
through `LaunchService`. Custom Runners go through `LaunchService` with
`run "{gameExe}" --execute` plus the Series S/X option as `--console series-s|series-x`, which
matches the larp/Darner/Chocolate CLI.

Since AmericasLauncher v2.7.3 (checked at `d835199`) only its own VODKA runner gets `--console`;
Custom Runners, Chocolate included, get none, so Chocolate makes its own choice (Series S on a card
with 8.5 GB or less) under the launcher too. To force one, add `--console series-s|series-x` to the
runner's arguments. Older launcher builds always passed `--console`.

## The launcher patch (needed to pin exact builds)

Without it, a Custom Runner always follows the repository's default branch, and its update check
compares with `HEAD`, so a tag or a commit cannot be pinned. The patch
(`launcher-patch/0001-Custom-Runners-pin-a-branch-tag-or-commit-with-url-r.patch`, 3 files)
lets a Custom Runner URL end in `#<branch>`, `#<tag>` or `#<40-char commit>`. URLs without
`#` behave exactly as before.

Apply and build it (needs the .NET 8 SDK, which this machine does not have):

```powershell
git clone https://github.com/isaac-btw/AmericasLauncher.git C:\src\AmericasLauncher
Set-Location C:\src\AmericasLauncher
git checkout 62134d805a881de332f89cbf462cb6c9627e72e7
git am C:\src\chocolate\launcher-patch\0001-Custom-Runners-pin-a-branch-tag-or-commit-with-url-r.patch
dotnet build src\AmericasLauncher\AmericasLauncher.csproj -c Release
```

## Runner setup

Point Settings → Custom Runners → Custom Runners root at a **short folder** such as
`C:\AL`. The default root is deep enough to hit the MAX_PATH failure in the shader build
step (see BUILD-AND-LAUNCH.md).

| Slot | Rename to | URL to enter |
|---|---|---|
| Custom Runner 1 | CNF stock | `https://github.com/larpcity/larp#v1c2a608-stock-original` |
| Custom Runner 2 | Darner f8a651e | `https://github.com/tyr0nsur/Darner#f8a651eb678138da0d89122c5c36a8ec99b8c9fa` |
| Custom Runner 3 | Chocolate | `<your Chocolate git URL>#main` |
| CNF → Community | LarpCity | built-in; note which release is installed |

Notes:

- Custom Runners build with `cargo +stable`, not the repos' pinned 1.98.1. On this machine stable
  is 1.100.1. The build commands are not editable in the UI; to build with the pinned toolchain,
  edit `Data\runners.json` beside `AmericasLauncher.exe` and remove `+stable-x86_64-pc-windows-msvc`
  from the slot's `cargo` line (rustup then uses each repo's `rust-toolchain.toml`).
- The exe is detected from the build output: `larp.exe`, `darner.exe` and `chocolate.exe` are
  all found without a launcher change.
- A Custom Runner's build output may have no runtime folders: with AmericasLauncher 3.0.5 a
  Chocolate Custom Runner's `target\release\` had no `D3D12\`, `dlss\`, `fsr\` or `streamline\`,
  so it ran on Windows' own D3D12 runtime with no upscaler or frame generation whatever F10 said
  (`play.log`: `dlss  not used: neither DLSS, FSR nor DittoSR is there`). Install them beside
  the runner's exe once (they stay through later builds):
  `powershell -ExecutionPolicy Bypass -File <source folder>\packaging\windows\bin\runtimes.ps1 -Action All -Destination <source folder>\target\release`,
  then check with `chocolate.exe runtimes --load`. See [RUNTIMES.md](RUNTIMES.md).
- Each Custom Runner gets its own source folder (`<root>\sources\custom`, `custom2`,
  `custom3`).
- Runtime folders:
  - Chocolate uses `%LOCALAPPDATA%\chocolate`.
  - Stock and LarpCity use `%LOCALAPPDATA%\larp`, unless their scripts or the launcher set
    `LARP_CACHE_DIR` / `LARP_DATA_DIR`. Stock and a Custom-Runner LarpCity would share that cache.
  - Use the launcher's environment-variable rows to give each one its own `LARP_CACHE_DIR`
    when benchmarking.

## Launcher ↔ runner mismatches found in source

1. **Ultrawide resolutions.** The launcher offers `5120x1440` and `3440x1440`
   (`Models/CnfSettings.cs:18`). Stock larp accepts only 3840x2160, 2560x1440, 1920x1080,
   1664x936 and 1280x720. It warns and falls back to the title's own resolution while the UI
   shows the ultrawide value.
2. **Settings file location.** The launcher edits `<CnfFolder>\data\<TITLE>\settings.ini`. A
   runner only reads that file if `LARP_DATA_DIR` points there.
3. **Edits while the game runs are lost.** The runner rewrites the whole `settings.ini` from
   memory on every F10 change.
4. **Ini sections.** The launcher edits keys inside a section. The runner ignores sections and
   takes the last occurrence of a key, so a duplicate key elsewhere in the file overrides the
   launcher's edit.
5. **Ignored variables.** `VICTORY_CACHE_DIR`, `VICTORY_NO_WATCHDOG` and `XCL_DEVICE_TYPE`,
   which the launcher sets for Custom Runners, are ignored by larp, Darner and Chocolate.
6. **Missing subcommand.** `nv-profile --mb N` (the shader-heap tool) exists in LarpCity and
   Chocolate but not in stock larp; it fails there with exit code 2.
7. **Cache clearing.** The launcher's "pipeline cache" cleanup targets `%LOCALAPPDATA%\victory\cache`,
   which none of these four runners use.

Chocolate logs every `LARP_*` variable it receives at startup, so the effective
settings of a launcher-started run can be compared with a direct launch line for line.

## Community CNF-Larp and FULL ZIPs (how the CNF tabs install)

Community CNF-Larp is the launcher's profile that installs LarpCity. It is its own launch and
packaging path, separate from Custom Runners:

- **Release pick** (`MainWindow.CNF.Community.cs` `CommunityFullUrl`):
  - the first asset ending in `-windows-nvidia-FULL.zip`;
  - else one ending in `-windows-FULL.zip`;
  - `-windows-amd-FULL.zip` when the platform is Windows-AMD.
- **Updates** (`CommunityUpdateUrl`, `CommunityCanUpdate`): an update is the same name with
  `-UPDATE.zip`. It is allowed only when the folder has `bin\larp.exe`, the DLL folders
  `bin\dlss`, `bin\fsr` and `bin\D3D12`, and a `BUILD.txt` whose first line names a Windows
  NVIDIA build.
- **Install** (`CnfInstallAsync`):
  - extracts into `%LOCALAPPDATA%\CNF-Larp-Community`, never overwriting `data\` or `mods\`;
  - then runs `bin\configure.ps1 -GameDir <Game Folder>`, with `Read-Host` redirected to the
    launcher's log box.
- **Play** (`CnfRunAsync`): runs `cmd /d /c .\series-s.cmd` or `.\series-x.cmd` in the folder.
  - It first writes the console choice into `data\7952987A\menu_style.ini`.
  - It stops the window when a line reads `exit N`, or "Press any key".
- **Options**: the frame-rate cap and streaming budget come from `options.ini` in the folder.
  `data\<title>\settings.ini` holds the title settings.

**What this means for Chocolate's FULL zip.** The zip follows the same contract: `configure.cmd`,
`bin\configure.ps1 -GameDir`, `series-s.cmd` and `series-x.cmd` print `exit N`, and `data\`,
`mods\` and `options.ini` are kept. That contract is tested from a clean extraction, including
the launcher's own `Read-Host` wrapper. But none of the three CNF tabs can install it:

- each downloads only from its own fixed source;
- each requires `bin\larp.exe`.

**Confirming that the launcher picks our FULL asset for a fresh install needs a launcher
change.** That change is a fourth CNF runner, "Chocolate":
- its own folder, `%LOCALAPPDATA%\CNF-Larp-Chocolate`;
- releases from this repository's GitHub API, choosing the asset that ends in
  `-windows-x64-FULL.zip`;
- the exe name as a property, instead of the literal `larp.exe` used in 12 places.

`CnfRunner` is used in about 50 places, plus the XAML and the localised strings. That patch is
not written yet: without the .NET 8 SDK here it could not be compiled or tested, and it also
needs this repository's final GitHub owner/name for the release URL.
