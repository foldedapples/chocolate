# Chocolate

**Chocolate runs an Xbox Series title natively on Windows**, from game files you supply, with a
built-in story-mode trainer, **Chocolate Menu**. It is built on [LarpCity](https://github.com/larpcity/larp)
(v1.3.1-rc.4 and its `main`), with speed changes re-ported from [VODKA](https://github.com/skuza-oss/vodka)
and [Darner](https://github.com/tyr0nsur/Darner).

> The newest **Release** (GitHub's "Latest") is the build that has been played; **prereleases**
> (`-alpha.N`) are newer builds not yet played. The window title shows `Chocolate` and the
> build: the version for a release zip, `dev` for a build of your own.

**This repository contains no game files, code or assets.** You need your own copy of the game.
Chocolate is not affiliated with or endorsed by the game's developer or publisher, nor by the
LarpCity, VODKA or Darner projects. Licence: GPL-3.0-or-later ([LICENSE](LICENSE)).

## Download

Get the **FULL zip** (`chocolate-v<version>-windows-x64-FULL.zip`) and its `.sha256` from the
**[latest release](https://github.com/foldedapples/chocolate/releases/latest)**, or a newer
prerelease from **[Releases](https://github.com/foldedapples/chocolate/releases)** if you want
changes that have not been played yet. What changed in each, how to update, what happens to the
shader cache and the known issues are in its notes and [CHANGELOG.md](CHANGELOG.md).

Needs Windows 10/11 x64, a Direct3D 12 graphics card, and the
[Visual C++ 2015–2022 x64 Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe).

## Quick start

1. Extract the zip to a folder of its own, for example `C:\Games\Chocolate`.
2. Run **`configure.cmd`** and point it at your game folder.
3. Start with **`series-s.cmd`** on a card with 8 GB or less, or **`series-x.cmd`** on a bigger one.
   On an 8 GB card Series X runs out of card memory (2–12 fps).
4. Before the game, a small window shows the console, Chocolate Menu, the frame-rate cap and the
   upscaler: press **Enter** to launch (or change something first; Esc quits). See
   [the window before the game](docs/BUILD-AND-LAUNCH.md#the-window-before-the-game).
5. The first start compiles the game's pipelines (the counter at the top); the frame rate is low
   and input waits until it finishes. Later starts reuse them.
6. Optional: **`runtimes.cmd -Action All`** downloads DLSS, FSR and Streamline from NVIDIA and AMD
   for your card, each file hash-checked.

More in [`packaging/windows/SETUP.txt`](packaging/windows/SETUP.txt) (it is also in the zip).
Using **AmericasLauncher** instead: [docs/LAUNCHER.md](docs/LAUNCHER.md).

| In the game | |
|---|---|
| `F11`, or `Menu` + `Y` on a pad (`Options` + `Triangle` on a DualSense) | Chocolate Menu |
| `F10` | Settings, language and controls |
| `F9` | Performance panel (frame rate, 1% low, card memory) |
| `F7` | First-person view |

## Chocolate Menu

![Chocolate Menu, Glitches & Fun page](docs/images/chocolate-menu/fun.png)

A trainer for **offline story mode only**, built in: no DLL, cheat file or address to set up.
Player and movement, money, wardrobe, vehicles, weapons, teleport, world and weather, glitches
and fun, Play As (the game's own characters and animals), favorites, and settings. Every action
says whether it was `QUEUED`, `APPLIED` or `UNAVAILABLE`, and why. Keyboard and pad (Xbox and
PlayStation names). Full guide: [docs/CHOCOLATE-MENU.md](docs/CHOCOLATE-MENU.md).

**Community character packs** (Play As > Community Packs): folders of data that give you a look
on Lucia or Jason and abilities such as flight, hover, super speed, super strength and an energy
beam, each on a key and a pad button pair. Packs hold no code. Format, schema, checker
(`chocolate.exe pack-check <folder>`) and a sample hero: [docs/packs](docs/packs/README.md).

## What Chocolate adds to LarpCity

- **Series S by default on cards with 8.5 GB or less**; `--console series-x` or F10 still picks
  Series X. AmericasLauncher passes its own choice: pick Series S there on an 8 GB card.
- **60 fps cap on cards with 12 GB or more**, and a frame-rate cap up to 1000 or unlimited
  ([docs/FRAME-CAP.md](docs/FRAME-CAP.md)).
- **Auto-optimize:** the first start on a graphics card applies LarpCity's recommended settings
  for that PC, once per card. `CHOCOLATE_AUTO_OPTIMIZE=0` turns it off.
- **Runtime installer** for DLSS, FSR, Streamline, the D3D12 runtime and SDL3, with every file's
  SHA-256 checked ([docs/RUNTIMES.md](docs/RUNTIMES.md)).
- **Save import:** put a save's `saves` and `storage` folders in
  `%LOCALAPPDATA%\chocolate\data\7952987A\import-save` with the game closed; the next start takes
  it in and backs up the current save. `chocolate.exe saves` shows the folders.
- **From VODKA:** release builds with fat LTO, faster ray-tracing structures and shaders,
  power-throttling opt-outs that also work on Windows 10. **From Darner:** the MSVCP140 crash fix.
- **AmericasLauncher's mods** (`%LOCALAPPDATA%\victory\mods`) are loaded too.

Chocolate keeps its cache and saves in `%LOCALAPPDATA%\chocolate`, apart from LarpCity's.

## Problems

- **Fixes by exit code and crash offset:** [docs/troubleshooting-and-crashes.md](docs/troubleshooting-and-crashes.md).
  Most common: `exit -2005270523` (device removed) on NVIDIA: run `bin\chocolate.exe nv-profile --mb 2048`
  (`--mb 1024` on 8–10 GB cards) from an administrator PowerShell, and use `series-s.cmd` on
  8–12 GB cards. On a laptop, set `bin\chocolate.exe` to **High Performance** in Windows'
  Graphics settings.
- **Questions:** [docs/faq.md](docs/faq.md).
- **Reporting a bug:** search the [issues](https://github.com/foldedapples/chocolate/issues)
  first, then attach `bin\chocolate.exe zip-logs`'s archive with your Chocolate version, GPU,
  driver, and `series-s` / `series-x`. Check the archive for personal information before you
  share it. Security issues: [SECURITY.md](SECURITY.md).
- A problem that also happens on LarpCity belongs at [larpcity/larp](https://github.com/larpcity/larp/issues).

## Documentation

| Guide | |
|---|---|
| [Setup & save migration](docs/setup-and-quickstart.md) | Folder layout, `nv-profile`, Series S/X, saves from other runners, frame generation setup |
| [Controls & input](docs/controls-and-input.md) | Mouse and keyboard, `controls.ini`, DualSense, other pads, `mods\` |
| [Frame generation](docs/frame-generation.md) | Which generator works on which card |
| [Recommended settings](docs/recommended-settings.md) | What auto-optimize applies, and why |
| [Commands & environment variables](docs/environment-variables.md) | Every command and `LARP_*` switch |
| [Building & launching](docs/BUILD-AND-LAUNCH.md) | Build from source, run a source build, the reference runners |
| [Benchmarking](docs/BENCHMARKING.md) | PresentMon A/B runs; [what to measure next](docs/perf/upstream-diff.md) |
| [Releasing](docs/RELEASING.md) | How a release zip is made |

The internal crate names (`larp-core`, `larp-gpu`, ...) and the `LARP_*` variables are
LarpCity's, kept on purpose so upstream changes stay easy to take and launcher settings work.

## Building from source

Windows 10/11 x64, Rust (the version pinned in `rust-toolchain.toml`), Visual Studio 2022 C++
Build Tools and the Windows SDK (`dxc.exe`). Clone to a short path such as `C:\src`.

```powershell
cargo test --workspace
cargo build --release -p chocolate   # target\release\chocolate.exe
.\target\release\chocolate.exe run "C:\path\to\game_scarlett_master.exe" --execute --console series-s
```

A source build finds its replacement shaders on its own; the D3D12 runtime comes with a FULL
zip, and DLSS, FSR and Streamline from `runtimes.cmd` (or `runtimes.ps1 -Destination target\release`). Details: [docs/BUILD-AND-LAUNCH.md](docs/BUILD-AND-LAUNCH.md#running-a-source-build-in-place).
Contributing: [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

## Credits & licence

Chocolate stands on other people's work; who wrote what, with commits and licences, is in
[NOTICE.md](NOTICE.md) and the git history.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors: the base of larp.
- **CNF** (`larp` commit `1c2a608`) and **[LarpCity](https://github.com/larpcity/larp)** and its community.
- **[VODKA](https://github.com/skuza-oss/vodka)** by skuza-oss; **[Darner](https://github.com/tyr0nsur/Darner)**
  and contributors (DualSense HID, prompts, `nv-profile`, HDR10, AMD fixes, phone audio, mouse camera).
- **[m0-mod-menu](https://github.com/AntiDajjal/m0-mod-menu)** by Moiz Chouhan: the trainer engine
  behind Chocolate Menu (`third_party/m0-trainer-engine`).
- **[XCL](https://github.com/ivall/xcl)** by ivall and contributors: behavioural reference only.

LarpCity's contributors and maintainers, whose PRs, debugging, captures and hardware testing
Chocolate inherits:

- **Core reviewers, GPU, shaders, memory & stability:** `@vanya890`, `@ZerefDragnee1l`, `@Kal0s-design`, `@weidana678-star`, `@snakeed`, `@erdtreefaithful`, `@yyc160`, `@kadiratesdev`, `@ambrosia-works`, `@Lakanya`, `@smacket-dev`, `@prikhi`, `@SteamEngineAmur`, `@ExzoTikStyle`, `@unluckiestly`, `@mikakod`, `@az1111mb`, `@HolyRoses`, `@DriifterSelf`, `@Logan1h`, `@iws322112`, `@rtho782`, `@kirksw`, `@talfour`, `@Sans0001010`, `@owsware`, `@Bud-Open`, **Mitto** (`drawn-pipelines.txt` hot-PSO residency design), and `@gamingwithhomie`.
- **AMD RDNA debugging, live-quads breakthrough & community forks:** `@Dyll-Dot`, `@Skilletz-ttv`, `@Spo7ty`, `@iceboerg00` (`larp-amd`), `@Bov3rs` (`larp-amd`), `@Zelbrad` (`VIda-LARP`), `@StormicK` (`larp-amd-linux`), `@MrStuffnStuff` ([`MrStuffnStuff/larp-amd-linux`](https://github.com/MrStuffnStuff/larp-amd-linux)).
- **Linux / SteamOS / Proton:** `@cadae`, `@r32601366`.
- **Controls, input, ultrawide, UI & localisation:** `@greedtv92`, `@IndianStalker`, `@Kassadd`, `@860776819`, `@Logard0`, `@Lynat1k`, `@Wraithstalker90`, `@H-Bole`, `@Magn-coder`, `@SheppardX`, `@Omnicrash`, `@compl3xity1337`.
- **Fluxer community moderators:** **Xinsys** and **NotPecunia**.

Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).
