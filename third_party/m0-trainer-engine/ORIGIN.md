# m0-trainer-engine (vendored)

The trainer engine of **M0 Mod Menu** by Moiz Chouhan and contributors,
<https://github.com/AntiDajjal/m0-mod-menu>, GPL-3.0-or-later (see `LICENSE`, which also
lists the engine's own third-party attributions: menyoo-dx12, Protagonist Swap Mod,
leonida-formats, zlib-rs).

- Upstream commit: `de9cd0e727aee8f5b57c807b7709e7d2f504ad01` (v1.7.5)
- Copied unchanged: `trainer-engine/src/` → `src/`, `trainer-engine/Cargo.toml`,
  `assets/trainer/rvas.json` and `assets/trainer/names.json` → `assets/`, `LICENSE`.
- Changed: the `description` line of `Cargo.toml` names Chocolate Menu instead of the game's
  title (Chocolate does not ship trademarked titles).
- Changed: `custom_chars::CustomCharApplySpec` has an `apply_body` field (`true` wherever the
  engine builds a spec, as upstream behaves); `hook.rs`'s custom-character applier skips the
  physique step (granular-morph reset, fat/muscle, height, scale, morphs) when it is `false`.
  Chocolate's Saved Looks set it `false`: the engine cannot read the player's body, so a look
  carries none (`crates/larp-hle/src/trainer/engine.rs`, `look_spec`). Nothing else is changed.
- Not copied: M0's own menu, renderer, performance suite, installer and proxy.

Chocolate uses the engine through its public interface only (`init`, `status`, the
catalogs, `enqueue`, `set_loop`, `protag_swap`); the glue is
`crates/larp-hle/src/trainer/engine.rs`. The address tables are for game build 1.0.2.1;
the engine checks the loaded game against them and attaches only when they match.

To update: copy the same paths from a newer upstream commit, change the commit above,
and run the Windows type-check and tests.
