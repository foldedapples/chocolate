# Runtimes: DLSS, FSR, Streamline, Direct3D 12, SDL3

Chocolate loads a few libraries that other companies publish. This page says which, where they
go, how to install them, and how to tell *installed* from *in use*.

The workflow is VODKA's (`scripts/get-runtimes.ps1` in skuza-oss/vodka): pinned download
addresses, a SHA-256 for every file, nothing put in place before it is checked.

## Installing

| From | How |
|---|---|
| The FULL zip | double-click `runtimes.cmd` for the status; `runtimes.cmd -Action All` installs what this PC can use |
| In the game | F11, **Runtimes**: each runtime's state; "Download all compatible" opens the installer in its own window |
| PowerShell (AmericasLauncher, a build of your own) | `powershell -ExecutionPolicy Bypass -File <folder>\runtimes.ps1 -Action All -Destination "<folder of chocolate.exe>"` |
| Read-only check | `chocolate.exe runtimes` (add `--load` to have Windows load each installed library and report its error if it cannot) |

```powershell
.\runtimes.cmd                                         # status
.\runtimes.cmd -Action All                             # everything compatible, no optional ones
.\runtimes.cmd -Action All -Optional MFG               # ... plus an optional one
.\runtimes.cmd -Action Install -Components FSR         # one runtime, if missing
.\runtimes.cmd -Action Repair  -Components DLSS,Streamline   # replace wrong or damaged files
```

For a build of your own that AmericasLauncher starts as a Custom Runner, copy
`packaging\windows\bin\runtimes.ps1` and `runtimes.json` beside your `chocolate.exe` (or name it
with `-Destination`):

```powershell
powershell -ExecutionPolicy Bypass -File C:\src\chocolate\packaging\windows\bin\runtimes.ps1 `
    -Action All -Destination "C:\src\chocolate\target\release"
```

### What the installer does

1. Reads `runtimes.json`: for each runtime, its publisher's address and the SHA-256 of the
   archive and of every file.
2. Downloads into `.runtime-staging\` inside the destination (https only).
3. Checks the archive's SHA-256, extracts only the listed files, checks each file's SHA-256, and
   on Windows checks the publisher's signature on the DLLs (Microsoft, NVIDIA, AMD, Intel).
4. Only then moves the files into place. The files that were there are kept until every new one
   is in; if anything fails they are put back, and the staging folder is removed.
5. Shows the status again. A failure names the file and what to do (connection, a file in use:
   close the game).

Nothing outside the destination folder is read or written, so LarpCity, VODKA and other runners
keep their own files.

### States

| State | Meaning |
|---|---|
| **Installed** | every library of the runtime is in place and is the pinned file |
| **Missing** | none of its files is there |
| **Version mismatch** | files are there that are not the pinned ones (another version, or damaged). `Repair` replaces them; `Install` leaves them alone |
| **Unsupported** | Chocolate has no backend for it, or it is for another vendor's card. Skipped by `-Action All` |

**Installed is not active.** A runtime is in use only when the game loads it: the F11 Runtimes
page puts a dot after the state of a runtime whose library this run has loaded, and the log has
a line for each (DLSS, FSR, Streamline, frame generation). Frame generation is off by default
and one provider is used at a time (F10's frame generator chooses); installing or switching one
does not change the frame-rate cap.

## Paths

Everything is beside `chocolate.exe`, whichever way the game is started (the zip's scripts,
AmericasLauncher, `chocolate.exe run` directly):

| Runtime | Place | Other place Chocolate accepts |
|---|---|---|
| Direct3D 12 Agility SDK | `D3D12\D3D12Core.dll` | none (the loader asks Windows for the version of the file that is there; without it, Windows' own runtime) |
| SDL3 | `SDL3.dll` | `LARP_SDL_PATH` |
| DLSS | `dlss\nvngx_dlss.dll` | `LARP_DLSS_PATH` |
| Streamline | `streamline\sl.*.dll`, `nvngx_dlssg.dll` | `LARP_STREAMLINE_DIR` |
| FSR | `fsr\amd_fidelityfx_*.dll` | `LARP_FSR_PATH` |
| MFG Unlocker | `mfg\MFGUnlocker.dll` | `%LOCALAPPDATA%\chocolate\mfg` |

## The pins

From VODKA's manifest at `8c65543` (v0.5.5). Every archive and file was downloaded from its
publisher and its SHA-256 matched (2026-12-11). The version column is what the files
themselves report.

| Runtime | Pinned as | Source | Files report | In Chocolate |
|---|---|---|---|---|
| Direct3D 12 Agility SDK | 1.620.2 | nuget.org `Microsoft.Direct3D.D3D12` | D3D12Core 1.620.2.0 | used; bundled in the FULL zip; the loader asks for 620 |
| SDL3 | 3.4.20 | github.com/libsdl-org/SDL release | 3.4.20.0 | used; bundled in the FULL zip |
| NVIDIA DLSS | 310.9.16 | github.com/NVIDIA/DLSS at `9981c63` | 310.9.16.0 | used (upscaler `dlss`); NVIDIA cards |
| NVIDIA DLSS Ray Reconstruction | 310.9.16 | same | 310.9.16.0 | **unsupported**: no Ray Reconstruction backend in Chocolate's renderer |
| DLSS INT8 Accelerator | 0.4.3-bugfix2 | github.com/sdli1995/dlssg_for_sm86 release | its DLSS files 310.9.16.0 | **unsupported**: no loader for it in Chocolate; third-party, unsigned |
| NVIDIA Streamline | 2.14.16 | github.com/NVIDIA-RTX/Streamline release | sl.interposer 2.14.16.0 (Chocolate's Streamline ABI is 2.14.16) | used when chosen (`LARP_FG_BACKEND=streamline`); NVIDIA cards |
| Universal MFG-Unlocker | 1.7.3 | github.com/dashdogy/MFG-Unlocker release | 1.7.3.5 | optional; loaded only with `LARP_MFG_UNLOCKER=1`; third-party, unsigned |
| AMD FidelityFX SDK | 2.4.0 | github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK at `7539ae8` | loader 2.3.0, upscaler 4.1.2, frame generation 4.0.2 | used (upscaler `fsr`, FSR frame generation); any card |
| Intel XeSS SDK | 3.0.2 | github.com/intel/xess release | libxess 2.0.2, libxess_fg 1.3.1 | **unsupported**: no XeSS backend in Chocolate's renderer |

Notes on the pins:

- The hashes are all confirmed. Two labels do not match what the files say about themselves:
  the FidelityFX commit's loader reports 2.3.0 (the "2.4.0" is the SDK's name for the commit),
  and the "XeSS SDK 3.0.2" archive's `libxess.dll` reports 2.0.2. The files are the publishers'
  own either way.
- The three unsupported ones are listed so the status is honest about them. They are not
  installed unless named with `-AllowUnsupported`, and installing them changes nothing in the
  game: the existing upscalers stay as they are.

## What was tested, and what was not

| | |
|---|---|
| Every pin downloaded and its SHA-256 matched | done |
| Clean install into a path with spaces; status; JSON status | done (PowerShell 7 on Linux, real downloads) |
| A damaged file shows as Version mismatch; Install leaves it; Repair replaces it | done |
| A wrong SHA-256 (archive, and a single file): nothing changed, old file kept, staging removed | done |
| Another vendor's card (`-Gpu amd`): DLSS and Streamline skipped, the rest installed | done |
| The table in `chocolate.exe` equals the manifest; its SHA-256 against the standard's vectors and the real files | done |
| On Windows: signature checks, card detection, `runtimes.cmd`, the F11 page's installer window, `chocolate.exe runtimes --load` | **pending: not run on Windows yet** |
| Rolling back after a file was in use (game open) | **pending** |
| Each runtime initializing in the game on an RTX 5070 Ti | **pending: needs a run of the game** |
