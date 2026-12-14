# Releases — which one do I download?

**Chocolate** releases are on [GitHub](https://github.com/foldedapples/chocolate/releases). The release GitHub marks **Latest** (`Chocolate vX.Y.Z`) is the newest build that has been played; prereleases (`Chocolate vX.Y.Z-alpha.N (alpha)`) are newer builds that have not, for those who want changes early. Each release's notes say how to install and update, what happens to the shader cache and what is known not to work. A running Chocolate shows `Chocolate <version>` after the game's title in the window's title bar (a build you compile yourself shows `Chocolate dev`).

Chocolate is built on [LarpCity](https://github.com/larpcity/larp). LarpCity's own builds, CNF's original `larp` and other forks (`larp-amd`, `VIda-LARP`, `larp-amd-linux`, Darner, VODKA, ...) are published by their own projects, not here.

## Files in each release

| File | Use it when |
|---|---|
| `chocolate-vX.Y.Z-windows-x64-FULL.zip` | First install, or an update extracted over an existing `Chocolate\` folder |
| `chocolate-vX.Y.Z-windows-x64-FULL.zip.sha256` | To check the zip before extracting it (see [Verifying a download](#verifying-a-download)) |

The FULL zip is the whole package (`configure.cmd`, `series-x.cmd`, `series-s.cmd`, `runtimes.cmd`, `bin\chocolate.exe`, `bin\D3D12\`, `bin\shader-replace\`, `SETUP.txt`). No CNF base package or files from another fork are needed, and no game files are included — you supply your own game folder. `options.ini`, `data\`, `mods\` and `cache\` are made on your PC and are never in the zip, so extracting a newer zip over the folder keeps them.

## Updating without recompiling shaders

Extract the new FULL zip over your existing folder, or to a *new* folder and copy `cache\`, `data\`, `options.ini` and `game-dir.txt` from the old one. Starting from an empty `cache\` forces a full shader recompile.

Since **v1.1.7 (PR #376)**, native Windows pipeline blobs are stored per adapter, driver version, and PIX mode (`cache\pipelines\blobs-windows-v1-<adapter>-<driver>-plain`), so driver updates automatically start a clean cache folder without colliding with older driver blobs. You can also relocate `cache\pipelines` to another drive with `LARP_PIPELINE_CACHE_DIR` or `pipeline_cache_dir` in `settings.ini` (**#512**).

**Release policy (from v1.3.0):** shader changes are no longer held back for "Cache: NONE" / "Cache: FULL" windows. Since v1.3.0 the shader cache key is scoped: each translated program is keyed only by the translator code it actually runs, so an update re-translates only what it changed. Shader PRs merge to `main` as they are ready, and every release's notes say roughly how many programs re-translate and how many pipelines rebuild on the first start. A minor version (`v1.X.0`) is used for changes that touch every pipeline (the root signature, static samplers) or the cache format. In Chocolate, every version goes out as a prerelease until it has been played on Windows NVIDIA; the same code is then published as a release marked Latest ([docs/agents/releasing.md](agents/releasing.md#channels)).

## Shader/pipeline cache label (in every release's notes)

Every release states, right under its title, what updating from the previous release does to your cache — so you can skip an update if you don't want to recompile:

| Label | Meaning |
|---|---|
| **NONE** | No shader/pipeline recompile. Drop-in `chocolate.exe` update; cached CPU translations (`cache\shaders\`) and driver PSO blobs (`cache\pipelines\blobs-*`) stay valid, and any warm-manifest rebuild reuses those caches without re-translating DXIL or recompiling driver PSOs. |
| **PARTIAL** | Only affected shaders and/or pipelines invalidate and rebuild (for example, per-hash rule changes, scoped subsystem edits, replacement-shader updates, or localized pipeline/descriptor changes). Unaffected shaders in `cache\shaders\` and unaffected driver PSO blobs in `cache\pipelines\blobs-*` are reused. |
| **FULL** | Core shader-translator/optimizer code, global shader-cache settings (such as descriptor view-heap limits or `shader_cache::build()`), or global pipeline state/root-signature hashing changed, causing cached CPU translations (`cache\shaders\`) and/or all driver PSO blobs (`cache\pipelines\blobs-*`) to miss on first launch. Where translated DXIL bytes do not change, existing driver PSO blobs keyed by DXIL bytes are still reused. Keep your `cache\` folder — it is invalidated automatically, deleting it changes nothing. |

The label is per file when a release ships different builds (e.g. the NVIDIA zip can be **NONE** while the Linux zip in the same release is **FULL**). Maintainers:
- Check `git diff <prev-tag>..<tag> -- crates/larp-shader crates/larp-gpu/src/shader_cache.rs crates/larp-gpu/src/shader_replace.rs crates/larp-gpu/src/pipeline crates/larp-gpu/src/descriptor shaders`:
  - **NONE**: no runtime shader/pipeline code or cache-key inputs changed — including non-translator edits, runtime-only GPU/HLE/input changes, tests, a package version bump (not in the translator key since #3099), or edits strictly inside `larp_shader::aux_sources()` (`buffer_tests.rs`, `host.rs`, `validator.rs`, and `emit/rect.rs` when `rect_list_gs`'s emitted DXIL is unchanged).
  - **PARTIAL**: changes are confined to scoped subsystems (`larp_shader::scoped_sources()`), per-hash data tables (`emit/by_hash/*.rs`, `emit/sites/table.rs`), `emit/rect.rs` when `rect_list_gs`'s emitted DXIL changes (invalidating only rectangle-list PSO blobs while `cache\shaders\` stays valid), `shaders/replace/`, `shader_replace.rs`, or localized `pipeline/` / `descriptor/` changes that do not alter `shader_cache::build()` or every pipeline's blob key.
  - **FULL**: core translator/optimizer sources in `larp_shader::sources()`, `crates/larp-gpu/src/shader_cache.rs`, descriptor view-heap limits (`view_heap_limit()` / `view_title_limit()` in `crates/larp-gpu/src/descriptor/host.rs`), or global pipeline root-signature/state hashing affecting all `blobs-*` keys changed.

Re-translating is not the same as rebuilding pipelines: a pipeline is only rebuilt when its translated DXIL or its blob name changes (root signature, static sampler places, a blob-name generation). Compare the release's DXIL with the previous tag's (`chocolate translate --jobs 1` with `LARP_EMIT_DUMP=<dir>`) and say how many pipelines rebuild; "0" when the DXIL is byte-identical and blob names are unchanged.

## Verifying a download

Release notes may list a SHA-256 for the archive, and GitHub shows a digest for each uploaded asset. Hash the downloaded archive before extracting it: the ZIP hash is not the hash of `bin\chocolate.exe` inside it.

PowerShell:

```powershell
Get-FileHash .\the-file.zip -Algorithm SHA256
```

Linux:

```bash
sha256sum the-file.zip
```

A matching hash proves the file is byte-identical to the published asset; it does not prove the build is free of bugs or malware.
