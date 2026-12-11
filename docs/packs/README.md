# Community character packs

A pack is a folder of data that gives Chocolate Menu a character to play as: a look on one of
the story's leads (or a model the game already has), and abilities chosen from the powers the
menu has. **A pack brings no code, no models and no animations**: it picks, binds and tunes what
is already in Chocolate and in your own copy of the game. Offline story mode only.

> **Not run in the game yet.** The reader, the importer, the menu pages and the abilities'
> switching are tested against a stand-in for the game. Nothing here has been played. See
> "Pending" at the end.

## Where packs live

`%LOCALAPPDATA%\chocolate-next\packs\<id>\` — the same folder whether you start the game from the
zip or from AmericasLauncher, and outside the runner's own files, so updating or reinstalling
Chocolate leaves your packs alone. `chocolate-next.exe pack-check` (no folder) prints the path.

**Install a pack:** put its folder in `%LOCALAPPDATA%\chocolate-next\packs\import\`, then in the game
choose **Play As > Community Packs > Import Packs**. Each folder is checked; a good one is copied
in (over an older one of the same id) and listed, a bad one is left there with the reason shown.
Copying a folder straight into `packs\` and pressing **Reload** works too.

**In the menu:** each pack has **Play As**, **Spawn Nearby** (a separate actor of the pack's base
model, without the look or abilities), **Enabled**, its looks, its abilities with their keys, and
**Restore Original Character**. Which packs are off is kept in `packs\disabled.txt`.

## A pack's files

```
nova-flare\
  character.json        required
  outfits\*.json        optional: more looks
  README.md, *.txt, *.png, *.jpg   optional notes and a picture
```

Anything else (a `.dll`, `.asi`, `.exe`, a script, another folder) makes the whole pack refused.
JSON files are at most 256 KiB; at most 64 outfits.

`character.json` is the trainer engine's own character file (M0 Mod Menu's `schema_version` 1,
read by its loader, which Chocolate carries), plus one member of Chocolate's, `"chocolate"`.
A pack made for M0 works here as it is (it gets a note that it states no licence), and a
Chocolate pack works in M0 without its abilities. Schema:
[`character.schema.json`](character.schema.json). Sample:
[`sample/nova-flare`](sample/nova-flare/character.json).

| Member | |
|---|---|
| `schema_version` | `1` |
| `id` | 2 to 40 of `a-z 0-9 _ -`; must be the folder's name |
| `name`, `author` | one line each, at most 40 characters |
| `version` | text, `1.0.0` if left out |
| `rig` | `"lucia"` or `"jason"`: the lead the look is put on |
| `base_model` | `base_look_hash` / `base_look_name` (the outfit the look starts from), `strip_components` |
| `wardrobe_additions` | `[{ "item_hash", "var_hash", "slot" }]`: clothes put on top |
| `body_profile` | `fat` (-1.5 to 2), `muscle` (-1 to 2), `height_cm` (120 to 240), `scale` (0.35 to 3), `granular_morphs` |
| `outfits\*.json` | the files **Wardrobe > Save Current Look** writes: one more look each |
| `chocolate.format` | `1` |
| `chocolate.license` | required: the licence your pack is shared under (`"CC0-1.0"`, `"CC-BY-4.0"`, ...) |
| `chocolate.description` | one line, at most 120 characters |
| `chocolate.base_actor` | instead of `rig`: a model of the game by its own name (Play As > an actor > Model); played as with the look it has |
| `chocolate.abilities` | up to 8, below |

Hashes are numbers or text (`"0xb9553f0c"`). The easy way to get a look's hashes: dress the
character in the game, **Wardrobe > Save Current Look**, and copy the saved file into your
pack's `outfits\`.

## Abilities

```json
{ "id": "flight", "name": "Flight", "power": "flight", "mode": "toggle",
  "key": "F", "button": "LB+A", "cooldown_s": 0, "params": { "speed": 2.5 } }
```

| `power` | What it switches | `mode` | `params` |
|---|---|---|---|
| `flight` | the engine's no-clip flight: you move where the camera looks | `toggle`, `hold` | `speed` 0.2 to 6 (1.5) |
| `hover` | holds your body where it is | `toggle`, `hold` | none |
| `super_speed` | the engine's fast run | `toggle`, `hold` | `jump` 0 or 1: its super jump as well |
| `super_strength` | the engine's super punch and damage multiplier | `toggle`, `hold` | `damage` 1 to 100 (5) |
| `energy_beam` | one strike where you aim | `press` | none; `cooldown_s` at least 0.5 |

- `key`: a letter, a digit, `F1` to `F8`, `Space`, `Tab`, `CapsLock`, `Shift`, `Ctrl`, `Alt`,
  `Mouse4`, `Mouse5`, `Backquote`, `Backslash`. While you play as the pack the game does not get
  that key. `button`: one pad button or two held together (`"LB+X"`, PlayStation names work);
  the game still sees pad buttons, so pick a pair it does not use. An ability needs one of them.
- `cooldown_s` (0 to 600): how long after it ends (or, for `press`, after it fires) before it
  can start again.
- Two abilities cannot share a key or a button pair. Flight and hover end each other.
- Abilities work with the menu closed, only while you play as the pack, in a checked story-mode
  session, through the same game-thread queue as the menu's own rows.
- **Everything stops and is put back** when you choose Restore Original Character, when the
  character dies, when the player's model changes, when the game leaves the world (loading,
  another session), when the pack is disabled, and on All Toggles Off. A toggle of your own that
  was already on (Fast Run from the menu) is left on.

## Check a pack

```
chocolate-next.exe pack-check C:\path\to\nova-flare
```

prints `ok` with the pack's name, or every mistake with its place
(`chocolate.abilities[0].params.speed: a number from 0.2 to 6 expected`), and fails. It is the
same reader the menu and the importer use.

## What a pack may contain

Your own work, or work you have the right to share, under the licence you state. No game files,
no files of other games, no characters, names or logos that are someone else's. Packs are made
by players, not by Chocolate; read one before you install it (it is a few small text files).

## Custom models and animations

Not supported, and not promised. A pack cannot bring a mesh or an animation: the format has no
member for one, and Chocolate has no loader for one. That would first have to be shown to work
with one original model that loads, animates and can be controlled in the game, which needs the
game running and has not been started.

## Pending (nothing here has been run in the game)

- Play As a rig pack on Lucia and on Jason: the look applies, the footer goes `QUEUED`.
- Each power: flight (and its speed), hover, super speed, super strength, the beam.
- Stops on Restore, on death, on a save load, on a mission restart; the look is undone.
- Ability keys are kept from the game; pad pairs do not clash with the game's own.
- Import from the menu on Windows; the same folder seen from the zip and from AmericasLauncher;
  packs still there after the runner is updated.
- The cost of an active pack on frame time (one read of the game's state every 50 ms).
