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
- Changed: `src/hook.rs` `drop_vehicle_in_front_of_player` sets a spawned vehicle down on the
  highest ground found under its front, middle and rear (`probe_ground_z_raycast`), its lowest
  point (its model's bounding box) 5 cm above it, at rest; upstream placed it at the ped's origin
  (its pelvis) + 0.55 m with a -1.5 m/s push, so it fell and bounced (still so in upstream
  v1.7.9). New: `vehicle_model_box`, `vehicle_half_length`, `highest_ground`, `vehicle_drop_z`
  and their tests. Each change is marked `Chocolate:` in the source.
- Changed: `src/hook.rs` `enqueue` returns `false` when the command queue is full (512
  waiting), as it does when the hook is not installed; upstream dropped the command and still
  returned `true`, so Chocolate Menu said a command was sent that never ran. New:
  `CMD_QUEUE_CAP`, `push_bounded` and its test.
- Changed: `src/hook.rs` keeps `DIAG_PROBE_WEP_HITS`, the weapon checks asked by
  `ProbeRefreshDiag` that found the weapon, alone, as `LiveDiagSnapshot::probe_wep_hits`;
  upstream's `has_wep_hits` also counts the hand-equip and its deferred retries after a give,
  so Chocolate Menu could take an equip's hit for a check it asked. New: `WeaponCheck`,
  `count_weapon_found` and its test; `has_wep_hits` is unchanged.
  Nothing else in the engine is changed.
- Not copied: M0's own menu, renderer, performance suite, installer and proxy.

Chocolate uses the engine through its public interface only (`init`, `status`, the
catalogs, `enqueue`, `set_loop`, `protag_swap`); the glue is
`crates/larp-hle/src/trainer/engine.rs`. The address tables are for game build 1.0.2.1;
the engine checks the loaded game against them and attaches only when they match.

To update: copy the same paths from a newer upstream commit, change the commit above,
and run the Windows type-check and tests.
