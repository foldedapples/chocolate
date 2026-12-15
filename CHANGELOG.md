# Changelog

What changed for players, newest first. Each published version is a tag with a Windows FULL zip
on the [Releases page](https://github.com/foldedapples/chocolate/releases): `vX.Y.Z` is a release
that has been played (GitHub's "Latest"), `vX.Y.Z-alpha.N` a prerelease that has not yet. The
section for a version is that release's notes; `docs/agents/releasing.md` says how one is made.
Chocolate Menu's own number (0.6) is the menu's revision, not the release's.

## v0.1.0-alpha.13

**Experimental (prerelease).** Chocolate Menu gets three new pages (Customize for vehicle parts, Health & Consumables, Body & Physique) and a new look. Its pad shortcut is now Menu + Y, the engine reads the pad while the menu is closed, and spawned vehicles no longer bounce. `runtimes.cmd` works again on a stock Windows 11, the warm pipeline list is now tied to the graphics code instead of the exact `chocolate.exe`, and `chocolate.exe cache` checks and clears the caches. The translated-shader cache is kept. Everything here passed unit tests only; nothing was played, and no FPS, RAM or VRAM change was measured. See *Not verified yet*.

### Installing and updating

- **Extract the zip to a new folder or over the old one.** Extracting over the old folder never overwrites `options.ini`, `data\`, `mods\` or `cache\`. If you extract to a new folder beside the old one (what Windows' "Extract All" does), run the new folder's `configure.cmd`. It finds the earlier Chocolate beside it and offers to copy `options.ini`, `data\` and `mods\` (the old version keeps working) and to move `cache\`, so the first start does not build every pipeline again. Delete the old folder when you no longer need it. See SETUP.txt, *Updating*.

### Chocolate Menu

- **Vehicles > Customize** lists the parts of the vehicle you are in, one row per category the game offers (hood, bumpers, spoiler, skirts, rims, tyres, engine, brakes, suspension and the rest), with the fitted part on the right. Left and Right fit the part before or after it, and None removes an optional part. A part says `APPLIED` only when the game's own list of fitted parts shows it.
- **Health & Consumables**, a page after Player & Movement. It shows your health and its maximum as the game reports them, and has Heal, Refill Stamina & Cores, and rows for the game's medical items and food, given in amounts of 1, 5, 10 or 25 through the game's own inventory. A gift says `APPLIED` when the game's inventory takes it. How many you then hold is not read, so there is no "unlimited" or "maximum" for items. Items cannot be given while you play as an animal; Heal and Refill still work.
- **Wardrobe > Body & Physique** changes the body through the game's own body system, kept separately for each of the two leads: body fat, muscle and the game's 27 body morphs, each within the game's own range. It also has presets (Slim, Fit, Athletic, Curvy, Muscular, Max Lower Body and others), Copy From the other lead, Save and Load Physique (kept in `chocolate-menu.toml`) and Restore Default. When the game switches leads, that lead's own shape is applied. Changes say `SENT` because the game gives no way to read a shape back. The save's stats and the profile's Muscle and Body Fat figures are not written.
- **A new look:** a darker panel with rounded corners, a header, the path to the current page (`MAIN MENU > WARDROBE`), section icons on the main menu, an amber band on the selected row, on/off switches and the pad's buttons shown as key caps. Every row, page and action works as before. The panel is still drawn only when something changes and costs nothing while the menu is closed. One redraw now takes 1.2 ms at 1080p and 3.6 ms at 4K, up from 0.66 and 2.26 ms (the CPU time of one paint, release build, timed outside the game on a Ryzen 9 9950X3D), and it runs only in the frame after a change. A header picture of your own (`chocolate-menu-banner.png`) is now stretched to 440 x 74.
- **The pad shortcut is Menu + Y** (Options + Triangle on a DualSense) instead of View + RS, which players did not find. A settings file that already names two buttons keeps them. `chocolate-menu.toml` also accepts Cross, Circle, Square and Triangle as button names.
- **Pad-driven effects work on a controller.** The menu's engine was never given the pad, so Car Jump (RB), Horn Boost (L3), Fast Run (stick forward + A) and an animal's sprint, jump and steering did nothing on a pad; the keyboard worked. Now the engine reads the pad while the menu is closed. While the menu is open it sees a pad at rest, so paging with RB does not make the car jump.
- **`SENT` instead of `APPLIED`** for actions whose effect the menu cannot read back from the game: the 26 effect switches, All Toggles Off, Reset All Effects, Game Speed and pack abilities. `APPLIED` now means the game's own state confirmed the change. An action the game does not answer within 60 seconds (for example while paused or loading) ends as `FAILED: timed out`, so the row can be pressed again. One the game never answers before the session ends is dropped as `UNAVAILABLE`. Each outcome is written once to `play.log`.
- **Spawned vehicles no longer bounce.** They were placed about 0.8 m in the air (or into the road on higher ground) and fell. Now the menu finds the ground under the vehicle's front, middle and rear and places the vehicle on the highest point, at rest, at its own model's height, so bikes, cars and trucks each sit right and slopes and curbs are followed. This applies to Spawn, Spawn & Enter, Duplicate & Enter and Saved Builds.

### Runtimes (DLSS, FSR, Streamline)

- **`runtimes.cmd` and the menu's Settings > Runtimes work under Windows PowerShell 5.1**, the one Windows 11 comes with. Before, the script stopped before it ran ("Cannot bind argument to parameter 'Path' because it is an empty string"), so neither installed DLSS, FSR, Streamline or the Agility SDK.
- **The log's hint when no `dlss\` or `fsr\` folder is found** no longer says the FULL zip carries them; it does not. The FULL zip has the D3D12 runtime only. The hint now names `runtimes.cmd -Action All` and the menu's Runtimes page.

### Shader cache

- **Translated shaders are kept.** Nothing in the translator or the shaders changed (one line of text in `shaders\replace\README.md`, which is not part of the cache key). Pipeline blobs are kept too: no driver compiling is needed.
- **The warm pipeline list (`warm-manifest-v1.bin`) is rebuilt once.** It was tied to the exact `chocolate.exe`, so every release threw it away, even one that changed only the menu or audio. It is now tied to the code that describes pipelines (the graphics crates and the crates under them, `Cargo.lock`, the toolchain and the build settings). This release changes that code, so the list is rebuilt once. The first start takes longer than usual to prepare pipelines: Chocolate goes through every pipeline again, reads its cached translation and finds its blob on disk. The driver does not compile them again, so this is not a full rebuild. Later starts are as before. Chocolate's own version number is left out of it, so from this release on a release that changes nothing in the graphics code keeps the list. A change to Chocolate Menu's look counts as graphics code, since the panel is drawn there. The time this costs at the first start has not been measured.
- **`chocolate.exe cache`** shows each cache (shaders, pipelines per graphics card and driver, the warm list, images, DirectStorage) with its file count and size. `cache validate` reads every translated shader and pipeline blob and lists damaged ones and leftovers of interrupted writes. `cache clear <part>|all` moves a part aside (the next start rebuilds it) and deletes nothing, and `cache purge` deletes only what a clear moved aside. Saves, settings and mods cannot be named. Use this instead of deleting the cache folder by hand.

### Chocolate's name

- `zip-logs` writes `chocolate-logs-<time>.zip`, and F10's settings export writes `chocolate-settings-export.ini` (exports from LarpCity still import). The unsupported-graphics-card message points to Chocolate's troubleshooting page, and console text, `play.log` warnings and the bug report form name `chocolate.exe`. The sample launchers in `docs\launchers\` start `bin\chocolate.exe`: they ran `bin\larp.exe`, which a Chocolate package does not have, so they could not start the game.

### Logs

- **The game's large memory requests are logged** (from LarpCity, its author credited). Every request of 256 MiB or more is named in `play.log`, and a running total of memory requested is kept. Nothing is refused or changed.

### Linux

- On AMD with FSR frame generation, `run.sh` looked for a Windows 11 setting under the old exe name, never found it, and wrote it again (an extra `umu-run`) at every start. It now finds it.

### For contributors

- Contribution standards, a PR template, and a CI job that blocks clippy and rustfmt findings on changed lines only. `main` requires a pull request and the five CI checks.
- `tools\dev\dev.ps1` and `devreport.py` for local profiling and before/after comparisons (`docs/perf/local-profiling.md`). `tools/pace-bench` measures how late frames are released by the frame limiter under load: idle results are recorded, and the load results are incomplete.
- A Chocolate Menu feature audit (`docs/CHOCOLATE-MENU-AUDIT.md`) and a per-page runtime checklist in `docs/CHOCOLATE-MENU.md`.
- With `LARP_CARD_TIMES=1`, the GPU-time report splits the time a queue waits for the copy queue by the kind of copy still unfinished (from LarpCity, its author credited).
- No build warnings with Rust 1.100 stable (an unused workspace dependency removed; the atomics' deprecated `fetch_update` replaced by a shared helper). Broken doc links and old command names fixed. Security reports go through GitHub's private vulnerability reporting.

### Known issues

- Chocolate Menu's newer pages (Customize, Health & Consumables, Body & Physique) and its new look have unit tests only and have not been played. The same applies to the pad changes, `SENT` and the timeout, and vehicle placement.
- Customize, Health & Consumables and Body & Physique depend on the game's own part, inventory and body systems as the engine reads them. A part, item or shape may not show up in the game even when the menu sends it, so check what the game shows.
- Vehicle placement reads each vehicle model's size from an offset not yet checked for vehicles. If that reading is wrong, the menu falls back to 0.85 m above the ground found, which is still lower than before.
- Body & Physique: when the leads switch, the other lead may briefly show the first one's shape before its own is applied. Whether the game later restores its own fat and muscle after Restore Default has not been checked.
- With the pad shortcut, Menu (Pause) or Y (Enter or Exit Vehicle) pressed on its own reaches the game 0.06 s late.
- Engine effects bound to pad buttons now fire along with the game's own action for that button. For example, Car Jump on RB also triggers the game's RB action, just as Space does on the keyboard.
- A model swap or spawn that takes more than 60 s with the game frozen now ends as `FAILED: timed out`, even if the game completes it afterwards.
- Windows AMD and Linux/Proton were not run for this build.

### Not verified yet

- **Customize:** in a car, a bike, a boat and a plane, fit hood, tyres, rims, front bumper and spoiler with Left and Right, and remove a part with None. Each part should appear on the vehicle and say `APPLIED` in the log.
- **Health & Consumables:** Heal after taking damage. Give 5 of a medical item and a food item, then open the game's inventory and check that the count went up by 5. Items should be refused while playing as an animal.
- **Body & Physique:** Max Lower Body on one lead, then single morphs stepping to the end of their range, body fat and muscle, separation across a story lead switch, Save, Restore Default and Load, and how the shape holds with outfits, in cutscenes and after a save and load.
- **The new look over a real frame:** text, icons and switches at 1080p, 1440p, 4K and ultrawide, in HDR, and with a custom header.
- **Pads** (Xbox and DualSense, USB and Bluetooth): Menu + Y opens the menu on foot and while driving, with no pause and no vehicle entry. Car Jump on RB, Horn Boost on L3, Fast Run with the stick and A, and an animal's sprint, jump and steering all work on the pad. Paging with RB while the menu is open does not make the car jump.
- **`SENT`, the timeout and the log:** the footer words for switches and confirmed actions, and a deposit or spawn just before a loading screen.
- **Spawned vehicles:** a car, a truck and a motorbike on flat ground, on a slope and next to a curb, with no bounce.
- **`runtimes.cmd` and Settings > Runtimes** installing DLSS, FSR and Streamline on a stock Windows 11 (tested only up to the status check, without downloading).
- **The warm list:** first-start time after this update.
- **`chocolate.exe cache`** against a cache from a real game (tested on temporary caches only).
- **The memory log lines** in a real session.
- **The fix in `run.sh`** on Linux with an AMD card (tested with fixture files under Git Bash only).
- Everything still listed under v0.1.0-alpha.12.

### Download

`chocolate-v0.1.0-alpha.13-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.12

**Experimental.** Updates keep your shader cache and saves, and the audio decoder stops waiting on locks. The audio changes were measured with synthetic tests (no game); nothing was played yet; see *Not verified yet*.

### Updating

- **An update no longer starts from an empty shader cache or without your saves.** Windows' "Extract All" puts each release's zip in a new folder named after it, and Chocolate keeps `cache\` and `data\` inside its own folder, so a new version extracted that way built every pipeline again and did not see your saves. On its first setup, `configure.cmd` now finds the earlier Chocolate beside it and offers to copy `options.ini`, `data\` and `mods\` (the old version keeps working, so you can go back) and to move `cache\` (instant on the same drive). Extracting over the old folder works as before. See SETUP.txt, *Updating*.

### Audio

- **The XMA decoder no longer waits while a sound bank is allocated.** The audio heap's lock was held while the memory was allocated, zeroed and (with `LARP_AUDIO_LOCK=1`) locked in memory, and the decoder takes that lock for every block. In a synthetic test (8 MiB banks allocated while a decoder takes the lock, Ryzen 5 5600X) the decoder's 99th-percentile wait went from 13-19 µs to 0.2 µs, and with `LARP_AUDIO_LOCK=1` from about 2 ms to 0.1 µs (its longest wait from 3.4-8.1 ms, longer than one 2.7 ms block, to under 0.02 ms).
- **Opus is decoded with only its own stream locked**, so the game's result polling no longer waits for each decode. In a synthetic test (real 20 ms stereo Opus packets on 8 streams) the polling's 99th-percentile wait went from 143 µs to 0.1 µs, its longest from 1-2.3 ms to under 0.2 ms, and 6-13 % more packets were decoded in the same time.
- **The decoder sleeps while no voice is playing** instead of waking 500 times a second.
- **F9 panel:** XMA underruns and slow decoding passes, for the last 10 s and since the start.

### Settings

- 45 and 90 FPS caps in F10's frame-rate setting (with 30, 40, 60, 120 and unlimited). `settings.ini` stores the text, so an earlier file reads the same.

### Chocolate's name

- The F10 settings menu is titled *Chocolate settings* (it said *LarpCity settings*), and its advice names `chocolate.exe`: it told you to run `larp.exe nv-profile` and to set `larp.exe` to High performance, which do not exist in Chocolate. In all eleven languages. Credits to LarpCity are unchanged.

### Tools

- Nightly builds of `main` as a CI artifact with a build provenance attestation, and a weekly RustSec dependency audit ([releasing](docs/agents/releasing.md#channels)).
- `tools/bench/report.py`: an opt-in community benchmark report from a `bench.ps1` run, with metrics recomputed from the PresentMon captures (rendered and generated frames apart), and a checker that verifies a report against its captures. Never sent anywhere; no names, paths or game files.
- Synthetic audio contention benchmarks (`heap_lock_wait`, `opus_poll_wait`) that run without the game.

### Not verified yet

- The audio changes in play: the XMA underrun count (F9) and what is heard, while a sound bank loads and during phone calls, against v0.1.0-alpha.11.
- Carrying an install over on a real update (tested on temporary installs only).
- The 45 and 90 FPS caps in play.
- Everything still listed under v0.1.0-alpha.11.

### Download

`chocolate-v0.1.0-alpha.12-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.11

**Experimental.** Stability fixes from LarpCity and Darner, Chocolate Menu fixes, and settings profiles. Nothing here was played or benchmarked yet; see *Not verified yet*.

### Stability

- **Heap corruption from the title's record sets** (from Darner): a set whose records pass 0xFFE0 bytes got a 16-bit capacity of a few bytes, and the next pushes wrote about 64 KiB below its buffer. A guard drops the set's oldest live records with the title's own kill and compacts it before that push. On by default on build 1.0.2.1, every place it relies on compared first; `LARP_RECORD_GUARD=0` turns it off.
- **20 crash and correctness fixes from LarpCity**, each with its tests and its author kept: title memory (block headers checked before freeing, overflowing map sizes refused), ray tracing (meshlet indices bounds-checked, NaN vertices cleaned before BLAS builds; a guarded BVH prebuild), card memory (pooled heap growth retried after a transient out-of-memory), the crash handler's instruction decoding, a missing copy barrier (black phone photos on AMD), descriptor rings (a free run across the search start; pending work recorded while tables are rebuilt), DirectStorage (a read's range checked before its memory is allocated), storage and saves (space queries, oversized save blobs), stale cached texture layouts, 3D texture mips, the PE loader, a null tiling pointer, a temp-file race and a leaked relaunch handle.

### Audio

- **Crackle can now be measured.** The XMA decoder counts the times the game's mixer read blocks the decoder had not filled while the voice still had input (heard as crackle or a dropout), and decoding passes of 4 ms or more. `play.log` gets an `XMA audio:` line when they move, at most every 30 s. Nothing in the audio path changed; this is the number the audio fixes will be measured against.

### Chocolate Menu

- A settings file nested too deep no longer crashes the game at every start.
- A settings file that does not read is kept as `chocolate-menu.toml.bad` instead of being overwritten, so your favorites can be recovered; saves are flushed to disk first.
- The Pack page reads a pack's files again only when one changes (it read every outfit file four times a second).

### Settings

- `chocolate.exe recommend --profile low-end|balanced|console|quality` turns the recommended settings toward what you put first, within the same limits ([docs](docs/recommended-settings.md#profiles)).
- The compatibility matrix has a playability ladder, from "does not boot" to "story completed", rated only from recorded runs.

### Not verified yet

- The record set guard in play: whether it fires, and that the game runs on after it (its log line counts each prevented overflow).
- The LarpCity fixes on this build in play; they passed their own tests in LarpCity and build here.
- The menu changes and profiles on a real PC.
- The underrun count against what is heard: it should rise with audible crackle and stay at 0 without it.
- Everything still listed under v0.1.0-alpha.10.

### Download

`chocolate-v0.1.0-alpha.11-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.10

**Experimental.** Adds a PC check and a safer path for shader replacements. Chocolate Menu is the same as in v0.1.0-alpha.9.

### What's new

- **`chocolate.exe pc-setup`** checks this PC and splits the answer into what needs fixing and what is in force: the game's files (including a cut-short texture database), the card and driver (NVIDIA 572.16 or newer), memory for Series S or X, free space for the caches, the required and optional runtimes, the shader replacements in force (an override folder, or files that are not this build's), DLSS frame generation (RTX 40/50, Streamline, hardware scheduling; off unless you turn it on), NVIDIA's shader heap, the card Windows runs the game on, and remappers or overlays that are running. `--json` gives the same for a launcher. Checks follow VODKA's launcher.
- **A shader replacement the driver refuses no longer costs a draw for good.** When the driver refuses a pipeline that runs a shader replacement, the log names the program (`<hash>.<stage>`) and the driver's reason, and the replacement is listed in `shader-replace-refused.txt` in the pipeline cache folder of this graphics card and driver. From the next start Chocolate uses its own translation for it there and says so. The replacement files are never touched; a new driver or card starts with an empty list, and deleting the file tries them all again.
- **Benchmarks against VODKA.** VODKA v0.5.5 (`8c65543`) and v0.5.4 (`901ec6c`) are the reference runners in `tools\bench\bench.ps1` and [docs/BENCHMARKING.md](docs/BENCHMARKING.md). Results go into a new [compatibility matrix](docs/perf/compatibility-matrix.md), hardware and route by route, with no playability score. [docs/perf/vodka-candidate.md](docs/perf/vodka-candidate.md) gives the plan for a Chocolate build on VODKA v0.5.5 and the VODKA audio and pacing changes worth measuring.
- **Fixes only with your yes:** `pc-setup --apply nvprofile|gpupref|hags` shows the exact Windows or driver change and makes it after you type `yes`. Nothing is ever deleted: a shader pack that is not this build's is reported, not removed.

### Not verified yet

- `pc-setup` on a real PC: every check's reading (driver number, shader heap, scheduling, GPU preference, free space, running programs) and each `--apply` change, on the RTX 5070 Ti PC and on a 6-8 GB card. Tested here against made-up PCs only.
- The shader fallback with a driver that really refuses a replacement: the pipeline is missing for the rest of that run, and the next start should use the translation. Tested here only as far as the list file.
- Every cell of the compatibility matrix: no runner has been benchmarked yet, on either PC.
- Audio (crackle, dropouts, missing voices, drift) and sustained FPS: nothing changed or measured in this alpha.
- Everything listed under v0.1.0-alpha.9 and earlier below.

### Download

`chocolate-v0.1.0-alpha.10-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.9

**Experimental.** A tidy-up of the repository. v0.1.0-alpha.7 and v0.1.0-alpha.8 were never published (their builds stopped at the zip's file check), so this is the first release since v0.1.0-alpha.4 and carries everything listed under alpha.6, alpha.7 and alpha.8 below.

### What's new

- **A new README** about Chocolate itself: download, quick start, the menu and community packs, what Chocolate adds to LarpCity, where to get help, and credits. Building a source build in place moved to `docs/BUILD-AND-LAUNCH.md`.
- **LarpCity's own repository automation removed** (its reviewer list, issue bots, mirrors to Codeberg and Radicle, PR grouping and guardrails); none of it worked for this repository. Bug-report links now point here.

### Not verified yet

Everything listed under v0.1.0-alpha.7 and v0.1.0-alpha.6 below: nothing has been run in the game, on Windows hardware or with a real pad, and no benchmark has been run.

### Download

`chocolate-v0.1.0-alpha.9-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.8

**Experimental.** A housekeeping release: the game runner and Chocolate Menu are the same as in v0.1.0-alpha.7. It carries the project's new working rules.

### What's new

- **Nothing changes in the game.** The files in the zip differ from alpha.7 only in the version they report.
- **About the numbers:** v0.1.0-alpha.5 and v0.1.0-alpha.6 were never published (their builds stopped at a packaging check), so v0.1.0-alpha.7 was the first release after alpha.4 and carries everything listed under all three.
- **Project rules:** the Release job is the only workflow job that may write to the repository.
- **Commit hygiene:** commits carry the maintainer's identity only, with no assistant co-author or session lines; `docs/agents/committing.md` has the checklist. A leftover co-author line was removed from the AmericasLauncher patch file.

### Not verified yet

Everything listed under v0.1.0-alpha.7 and v0.1.0-alpha.6 below: nothing has been run in the game, on Windows hardware or with a real pad, and no benchmark has been run.

### Download

`chocolate-v0.1.0-alpha.8-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.7

**Experimental.** Chocolate Menu gets more sandbox effects and community character packs. **None of this has been run in the game**: the build machine has no game files and no Windows PC, so everything below is tested against a stand-in for the game only. No speed change is in this release.

### What's new

**Chocolate Menu: Glitches & Fun**
- **Super Speed**, **Car Jump** (Space, or RB on a pad, while driving), **Spawn Random Actor** and **Clean Up Spawned** (removes only what this menu spawned, and shows how many there are) join Low Gravity, Moon Jump, Bounce Cars and Traffic Randomizer. **Reset All Effects** turns the new ones off too.
- **Engine Status says why.** Settings > Engine Status has a row for Remove All Clothing and one for Restore Outfit: `ready`, or the exact reason the Wardrobe row is missing or grey (engine off, engine not attached to this game build, not in the world, not story mode, playing as an animal, or the build's table lacks the one binding the action needs).

**Community character packs** (Play As > Community Packs)
- **Packs are folders of data** in `%LOCALAPPDATA%\chocolate\packs`, the same folder for the zip and for AmericasLauncher, and outside the runner's files, so an update keeps them. Put a pack in `packs\import` and choose **Import Packs**; each pack has Play As, Spawn Nearby, Enabled, its looks, its abilities and Restore Original Character.
- **A pack is a look and abilities:** a look on Lucia or Jason (or one of the game's own models), and up to eight abilities from **flight, hover, super speed, super strength and an energy beam**, each with a key, a pad button pair, a cooldown and tunable numbers. No code, no models, no animations: a pack with anything that could run is refused.
- **Abilities work with the menu closed** and stop, with the game put back as it was, when you restore the character, die, change session, or press All Toggles Off.
- **For authors:** `docs/packs/README.md` (guide), `docs/packs/character.schema.json` (schema), `chocolate.exe pack-check <folder>` (the checker the menu itself uses), and a sample original hero, **Nova Flare** (`docs/packs/sample/nova-flare`, CC0).
- Custom meshes and animations are **not** supported and not promised; that needs a working prototype in the game first.

**Performance: research only**
- `docs/perf/upstream-diff.md` pins Chocolate, VODKA v0.5.5 and a LarpCity checkpoint, and lists what Chocolate has and lacks of VODKA's deferred lists, descriptor reuse and residency and LarpCity's BCPack decoder and pipeline-wait fix, with a measuring plan. **Nothing was ported**, because nothing could be measured here.

### Not verified yet

- **Everything in the game.** Remove All Clothing and Restore Original Outfit on Lucia and on Jason; the audit of each menu action against the live game; Super Speed, Car Jump, Spawn Random Actor, Clean Up Spawned, Reset All Effects.
- **Packs in the game:** the look applying and being undone; each of the five powers; stopping on death, load and mission restart; ability keys being kept from the game; pad pairs against the game's own controls; import on Windows; the folder as seen from AmericasLauncher; packs surviving a real update.
- **Every benchmark:** city driving, repeated aiming, a GPU-heavy scene, the 30-minute low-VRAM soak, startup time, frame generation, and an active power pack, on the RTX 5070 Ti / 9950X3D.
- Everything listed under v0.1.0-alpha.6 below is still unverified.

### Download

`chocolate-v0.1.0-alpha.7-windows-x64-FULL.zip`; its SHA-256 is in the `.sha256` file beside it and at the end of the release's notes.

## v0.1.0-alpha.6

**Experimental.** Chocolate is now built on **LarpCity** (v1.3.1-rc.4 plus its `main` up to `c3a4c820`), with speed changes re-ported from **VODKA v0.5.4** and **Darner**. v0.1.0-alpha.5 was never published as a release, so these notes cover everything since v0.1.0-alpha.4. Alpha.4 and earlier were built on stock CNF with about 50 changes and ran at 1–8 fps on 8 GB cards.

### What's new

**Base and speed**
- **New base: LarpCity.** About 800 community fixes, the F10 settings menu, saved pipelines between starts, recommended settings per PC, the NVIDIA shader-heap tool, and the replacement-shader folder fix (the "no replacement shaders" error). LarpCity's `main` (`c3a4c820`) is merged in too.
- **60 fps cap on cards with 12 GB or more.** The game's console cap of 30 is raised to 60 by the recommended settings on those cards, unless you set the frame-rate cap yourself. A card that was set up by an earlier build gets this once. With frame generation on, the window title also shows how many frames are shown each second.
- **Series S by default on cards with 8.5 GB or less.** Series X on 8 GB cards runs out of card memory (2–12 fps). `--console series-x` or F10 still picks Series X. AmericasLauncher sends its own choice, so pick Series S there on an 8 GB card.
- **Auto-optimize.** The first start on a graphics card applies the recommended settings for that PC and lists them in the log. It runs once per card, so your own F10 changes stay. `CHOCOLATE_AUTO_OPTIMIZE=0` turns it off.
- **Fewer stalls while shaders compile.** Compile workers beyond the first two wait while free memory is under 2 GiB (`LARP_COMPILE_HEADROOM_MB` changes that), and saved pipelines get up to 10 seconds to be written when the game closes.
- **From VODKA:** release builds with full link-time optimization; ray-traced shaders without debug counters and skipping procedural primitives; top-level ray-tracing structures built for fast trace (`LARP_RT_FAST_TRACE=0` turns it off); power-throttling opt-outs that also work on Windows 10.
- **From Darner:** the MSVCP140 crash fix (D3D12MA without the constexpr mutex constructor).

**Frame rate and runtimes**
- **Unlimited frame rate.** The frame-rate cap takes `120` and `unlimited` beside 30, 40 and 60 (F10, `settings.ini`, `options.ini`, `LARP_FRAME_RATE=unlimited`). The default stays 60, which is what held a fast card at 60: there is no VSync in the way. The log's `frame cap` line says the cap in force and where it came from. See `docs/FRAME-CAP.md`.
- **Runtime installer.** `runtimes.cmd` (and F11, Runtimes; `chocolate.exe runtimes`) shows DLSS, FSR, Streamline, the Direct3D 12 runtime and SDL3 as installed, missing, version mismatch or unsupported, and downloads them from their publishers with every file's SHA-256 checked before it is put in place. See `docs/RUNTIMES.md`.

**Chocolate Menu 0.6** (F11, or View + RS on a pad: Create + R3 on a DualSense)
- **A new built-in menu** for offline story mode, in the style of the classic console mod menus: a narrow, square, see-through cocoa panel in the upper right (425 pixels wide at 1080p, 15 from the side, 115 from the top). A short flat header with **CHOCOLATE MENU** and a small chocolate bar, an amber rule, the page's name, then one list of single-line rows 24 pixels high: label at the left; value, on/off dot or submenu chevron in one column at the right; one full-width cyan bar with dark text on the selected row. Up to 18 rows show at once; the list moves a row at a time and keeps the selected row in view. One line of help under the list, and a footer with `OFFLINE • STORY MODE`, the last action's `QUEUED`, `APPLIED` or `UNAVAILABLE`, and the selection count (`03/17`). Sized by the picture's height, so it takes the same share of the screen at 1080p, 1440p, 4K and ultrawide. Holding a direction scrolls; each page remembers its row.
- **Pads:** a two-button shortcut (View + RS by default, rebindable, or off) opens and closes the menu; the game sees neither button when they are pressed together, and either one alone keeps its use, 0.06 s late. While the menu is open the game reads every pad at rest (buttons, sticks, triggers, touchpad); after it closes, what is still held stays at rest until let go. Prompts name the pad in hand: A / B / LB / RB, or ✕ / ○ / L1 / R1.
- **One press on the first page:** Add to BuckMe Bank (preset or custom amount; the balance is read back), Change Outfit, Play As, Spawn & Enter, Duplicate & Enter, Clear Wanted Level.
- **Play As:** a searchable browser of the running game's own actors (Story Characters, Civilians, Law Enforcement, Animals, Favorites, Recently Used), by display or model name. Play As changes your model; Spawn Nearby makes a separate actor. Play as a Dog, Random Civilian, Random Animal, and Restore Original Character, which is kept through any number of swaps. Swaps last for the session.
- **Pages:** Player & Movement, Money & Banking, Wardrobe (Remove Item, Remove All Clothing, Restore Original Outfit), Vehicles (Saved Builds), Weapons & Ammo (search, saved loadout, ammo amount, separate Unlimited Ammo and No Reload), Teleport, World & Weather (spawn actors and props, Clean Up of only what the menu spawned), Glitches & Fun (Reset All Effects), Favorites, Settings.
- **Checked actions.** Changes run on the game's own thread, only in a story-mode session the menu has checked (verified bindings for build 1.0.2.1, player in the world, game not loading). Otherwise a row says `unavailable` and nothing is changed; rows whose binding is not in the running build are left out. `APPLIED` is shown only when the game's state says so.
- Runs on M0 Mod Menu's trainer engine (Moiz Chouhan, GPL-3.0-or-later), built in. `LARP_NO_MENU_ENGINE=1` turns it off.
- **Removed:** the `cheats.toml` placeholder pages, the memory tools and the cash finder. There is no cheat file to fill in any more.
- Your own header picture: `chocolate-menu-banner.png` beside `settings.ini` (425×62 or a multiple, 8-bit PNG, not interlaced) takes the place of the built-in header.
- **Mods page:** each `.dll`/`.asi` mod, marked as loaded, failed (with the Windows error number) or left to its plugin host, and the folder to put mods in.

**Saves**
- **Import a save:** put it in `%LOCALAPPDATA%\chocolate\data\7952987A\import-save` and start the game. The save currently in use is backed up to `save-backups` first.
- `chocolate.exe saves` shows these folders; `chocolate.exe saves --backup` makes a backup now.

**Controls**
- PS5 DualSense and PS4 DualShock 4 pads work natively over USB and Bluetooth; DS4Windows is not needed. Notes on DS4Windows and HidHide are in `docs/controls-and-input.md`.
- The vehicle camera now centers itself behind the car by default (`auto`).

**Other**
- **AmericasLauncher mods.** Mods its Mods page installs for Custom Runners (in `%LOCALAPPDATA%\victory\mods`) now load.
- The window title shows `Chocolate <version>` (`Chocolate dev` for a build of your own, including AmericasLauncher's).

### Tested
- On GitHub, on the tagged commit: the workspace's tests on Windows (Chocolate Menu's included) before the zip is built, and the Linux, Wine and hygiene checks.
- Chocolate Menu's pictures in `docs/images/chocolate-menu/` are drawn by the game's own menu renderer from the menu's own pages, without the game running.
- Windows type-check of the whole workspace and its tests, and the menu's navigation, actions (against a stand-in for the game), settings file, picture reader and saves tested on their own.
- Played by the maintainer through AmericasLauncher on an RTX 3060 8 GB, on an earlier commit (before auto-optimize): 16–19 fps (up from 7), card at 98%, so the graphics card is the limit there.

### Not verified yet
- **Nothing in this release has been run in the game or with a real pad yet.** The 60 fps cap, the save import and the unlimited frame rate, the runtime installer on Windows and Chocolate Menu 0.6 (every one of its actions, Play As, the animal swap and the pad shortcut included) are waiting for that: `docs/CHOCOLATE-MENU.md` has the in-game checklist.
- Whether the game holds 60 fps on a given card is not known. Report with the F9 performance panel's numbers and the `build` line from the start of the log.

### Install
- **AmericasLauncher:** Custom Runner URL `https://github.com/foldedapples/chocolate`, then **Install / Update** (not Launch) to build this version.
- **From source:** `cargo build --release -p chocolate` → `target\release\chocolate.exe run "<game exe>" --execute`.
- **Zip:** download `chocolate-v0.1.0-alpha.6-windows-x64-FULL.zip` from this release, extract it, run `configure.cmd`.

GPL-3.0-or-later. Credits and sources: NOTICE.md. Contains no game files.

## v0.1.0-alpha.5

Never published: no tag, no zip. Its changes are in v0.1.0-alpha.6.

## v0.1.0-alpha.4

Crash and hang fixes from LarpCity and Darner; setup checks the NVIDIA shader heap and the game's
build; the first Chocolate Menu. Built on stock CNF.
[Notes](https://github.com/foldedapples/chocolate/releases/tag/v0.1.0-alpha.4)

## v0.1.0-alpha.3

The first zip that can create a Direct3D 12 device (carries the Agility runtime 1.620.2).
[Notes](https://github.com/foldedapples/chocolate/releases/tag/v0.1.0-alpha.3)

## v0.1.0-alpha.2

Cannot start the game (no `bin\D3D12\`); use a later one.
[Notes](https://github.com/foldedapples/chocolate/releases/tag/v0.1.0-alpha.2)

## v0.1.0-alpha.1

Tag only; no release was published.
