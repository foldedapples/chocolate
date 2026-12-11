# Chocolate Menu

Chocolate Menu is an in-game trainer for **single-player story mode**, drawn by Chocolate's own
overlay at the side of the screen, under a banner picture: Chocolate's own (a melting chocolate
bar), or yours. It is closed until you open it.

**Your own banner:** save a PNG as `chocolate-menu-banner.png` beside `settings.ini` (the
`data\7952987A\` folder; `%LOCALAPPDATA%\chocolate\data\7952987A\` when started from
AmericasLauncher) and start the game. It is drawn across the menu's width at its own shape,
between one and six rows high: about 552 x 120 pixels fits best. 8 bits a channel (what image
editors write), not interlaced; transparency is kept. Your picture is shown alone, so put the
name you want on it. The log says if it could not be read, and Chocolate's is shown instead.

![Chocolate Menu's main page](images/chocolate-menu/main.png)

**Offline only.** The menu has nothing for online play: no online money, RP or unlocks, and
nothing that talks to a network or reaches other players. Do not add such entries to its cheat
file.

## Opening it

| | Keyboard | Pad |
|---|---|---|
| Open / close | **F11** | **RB + d-pad left** (held together) |
| Move | Up / Down | d-pad or left stick |
| Change a value | Left / Right | d-pad left / right |
| Select | Enter | A |
| Back (closes on the first page) | Esc | B |
| Page up / down a list | Page Up / Page Down | LB / RB |
| Type a number | digits, `-`, `.`, Backspace | Left / Right step it |

The key and the pad combination can be changed on the **Settings** page: F11, F12, F6 to F1,
Insert, Home, End or Delete, and RB + Left, LB + RB + Down, View + RS, View + LB, or none.
F7 to F10 are never offered: the layer uses them (F9 the performance panel, F10 the settings
menu, F7/F8 in diagnostics builds). The menu's key is never passed to the game. The pad
combination is: the game sees those buttons pressed for the moment it takes to open.

While the menu is open the game gets no keyboard or pad input. F10's settings menu can be opened
over it and takes the input while it is open.

## Pages

From 0.4 the menu's main pages are **live**: they are driven by the trainer engine of
[M0 Mod Menu](https://github.com/AntiDajjal/m0-mod-menu) (by Moiz Chouhan, GPL-3.0-or-later),
built into Chocolate from `third_party/m0-trainer-engine`. The engine carries the addresses of
game build **1.0.2.1**, checks the loaded game against them, and runs each action on the game's
own main thread. Nothing needs filling in.

The engine starts the first time you open the menu. The title line shows a green `● LIVE` once
it is attached; before that (still loading, or another game build) the live rows say so and do
nothing. **Settings, Engine status** says which.

| Page | What is on it |
|---|---|
| Player & powers | god mode, heal, refill cores, never wanted, wanted level 0 to 6, clear bounty, infinite stamina, super jump / run / swim, no ragdoll, seatbelt, invisible, ignored by everyone, never drown, max stats, clean up |
| Money & cash | add $1,000 to $10,000,000 of story-mode cash to your pocket, wallet or safe; unlock the cash caps |
| Vehicles | spawn any vehicle by class; repair, god mode, auto repair, infinite fuel, max upgrades, wash, flip, rainbow paint, delete |
| Weapons | give any weapon by kind; infinite ammo, no reload, one-hit kill, explosive / fire ammo, explosive melee, no wear, refill, remove all |
| World, time & weather | hour, freeze the clock, weather and its lock, gravity, traffic, pedestrians |
| Teleport | to the map waypoint, or to a named place by group |
| Character swap | play Lucia or Jason as another story character, step looks, trade places |
| Clothing | random outfit, step each of six wardrobe slots, clean clothes |
| Game speed & clock | **game speed** (0.1x to 4x), and the clock found by a memory search ([below](#money-and-time)) |
| Custom cheats | the cash finder, and your own entries from `cheats.toml` by page (Player, Clothing, Character, Teleport, Vehicles, World & weather, Weapons, Fun & glitches). As shipped these entries are placeholders. |
| Mods | every `.dll` / `.asi` mod the `mods` folders loaded (or that failed, with Windows' error), and the folders to put mods in |
| Runtimes | DLSS, FSR, Streamline, the Direct3D 12 runtime, SDL3: installed, missing, version mismatch or unsupported; a dot marks what this run loaded; install or repair opens the installer ([RUNTIMES.md](RUNTIMES.md)) |
| Memory tools | search, narrow, write, freeze, view the game's memory |
| Settings | open key, pad combination, side, frame-rate cap, upscaler, performance panel, save / load, reload the cheat file, turn everything off, **Engine status** (attached or not, the game image, ticks, catalog sizes) |

**Not run in the game yet.** The live pages are type-checked and their menu logic is tested, but
nobody has yet opened them in GTA VI under Chocolate. If the engine does not attach, Engine
status (on Settings) shows its reason; `LARP_NO_MENU_ENGINE=1` keeps it from starting at all. The engine's
files are written to a `menu-engine` folder beside `settings.ini`. The pictures on this page
are of menu 0.3 and show the older layout.

Each row shows its state on the right: a green dot is on, a red dot off, a grey one not set up;
`< value >` changes with Left / Right; `[value]` is typed after Enter; `▸` opens a page. The
line under the list says what the row does, or what the last action did. The footer shows the
version, the open key and the row number (`3/9`).

| | |
|---|---|
| ![Player](images/chocolate-menu/player.png) | ![Vehicle](images/chocolate-menu/vehicle.png) |
| ![World & Time](images/chocolate-menu/world-time.png) | ![Weapons](images/chocolate-menu/weapons.png) |
| ![Settings](images/chocolate-menu/settings.png) | ![Memory tools](images/chocolate-menu/memory.png) |

The Player, Vehicle, World and Weapons pictures show entries as if `cheats.toml` had been filled
in, to show what that looks like. As shipped, every entry is a placeholder, shown like this:

![Placeholders](images/chocolate-menu/placeholders.png)

The pictures are drawn by the overlay's own code over an abstract background (no game
picture): `tools/menu-preview/compose.py` says how to make them again.

### Money and Time

These two pages need nothing in `cheats.toml`: they find the number in the game's memory with
your help, the same way the memory tools do, in a few steps.

**Money**

1. Type your cash exactly as the game shows it in **Cash the game shows** (Enter, digits, Enter).
2. Select **Find my cash**. Many places will hold that number at first.
3. Spend or pick up some money in the game. Type the new amount, and select **Narrow to the new
   number**. Repeat until at most 8 places are left (usually two or three rounds).
4. The page then shows **Cash** (type any amount), **+ $10,000** up to **+ $10,000,000**,
   **Max cash** ($2,147,483,647) and **Lock cash** (spend all you like, it does not go down).

**Time** works the same way with the hour of the in-game clock (0 to 23): search, wait for the
next in-game hour, type it and narrow. Then **Hour** turns the clock with Left / Right, the
presets jump to sunrise, noon, sunset or midnight, and **Freeze time** holds the hour.

What is found is kept until the game ends; the game places these numbers somewhere new each
start, so each run needs a new search. Locks show on the Frozen addresses page as "Cash lock" and
"Clock lock" and go with "Turn everything off". If a search finds nothing, the game keeps the
number in a form a plain search cannot see (scrambled, or as a float); that is not known until it
has been tried with the game.

### Game speed

Time > Game speed (and the Fun & glitches page's speeds) makes the game's clocks run faster or slower. Chocolate answers the
game's clock imports (`QueryPerformanceCounter`, `GetTickCount(64)`, the interrupt-time queries,
`timeGetTime`); after the first change each clock runs at the chosen rate from the time it had,
so no clock goes back. Waits (`Sleep`) stay in real time, and a game that reads the processor's
time-stamp counter directly is not slowed. Whether GTA VI's simulation follows these clocks is
**not known yet** (no game run); the row's description says whether the game has read them at
all. Until the speed is first changed, each clock is the host's own function.

"Keep game speed at start" (Settings) starts the next run at the saved speed. "Turn everything
off" puts it back to 1x.

### Memory tools

1. Pick the **value type** (u8 to f64; i32 for most counters, f32 for health-like values).
2. Type the **value** you see in the game and choose **New search**. The search reads every
   writable region of the process (the host's own program images left out) on a thread of its
   own; the page shows its progress.
3. Change the value in the game, then **Narrow search** with: exact value, changed, unchanged,
   increased or decreased. Repeat until few results remain.
4. Open **Results**, select an address: type a new value (written at once), **freeze** it
   (written again 100 times a second), or **view** the memory there.

Reads and writes go through `ReadProcessMemory` / `WriteProcessMemory` on Chocolate's own
process, so an address that is freed meanwhile is an error on the menu's line, not a crash.
A search keeps at most 2,000,000 results. **Frozen addresses** lists everything frozen (by the
memory tools and by cheats) and unfreezes them. The **memory viewer** shows 104 bytes from an
address (Enter to type one in hex; Up / Down a row, LB / RB a page).

### Settings

- Frame-rate cap and Upscaler are the same options as F10's menu: a change is saved to
  `settings.ini` and takes effect as F10 says (the cap at once, the upscaler at the game's next
  frame reset). An option fixed by a `LARP_*` variable shows in orange and cannot be changed.
- Performance panel is F9's panel.
- **Save menu settings** writes `chocolate-menu.toml`; **Load saved settings** reads it back
  (the Save row says "unsaved" while there are changes). It holds:

```toml
open_key = "F11"          # F11 F12 F6 F5 F4 F3 F2 F1 Insert Home End Delete
pad_combo = "RB + Left"   # RB + Left, LB + RB + Down, View + RS, View + LB, none
side = "right"            # or "left"
keep_game_speed = false
game_speed = 1
```

## Files

Both live beside the layer's `settings.ini`, in the game's data folder under `data\` (the
console window prints the full path at start):

- `chocolate-menu.toml`: the menu's settings (above).
- `cheats.toml`: the cheat definitions. Written with placeholder entries the first time the menu
  runs; yours to edit after that. Settings > **Reload cheat file** reads it again (every cheat
  that is on is switched off first). A mistake in an entry leaves that entry out and is listed
  on Settings > Cheat file and in the log; the rest still load.

## The cheat file format

A `cheats.toml` written by an older Chocolate keeps working: entries of the newer template it
lacks (by `id`) are listed too, as placeholders, without the file being changed. To fill one in,
copy it from `crates/larp-hle/src/trainer/cheats.template.toml` into your file.

```toml
[meta]
format = 1            # required: the format this menu reads
game = "GTA VI"       # shown on Settings > Cheat file
build = "1.0.123"     # what the addresses were found in (shown, not checked)

[[cheat]]
id = "player.god_mode"        # unique: lower-case letters, digits, _ . -
name = "God mode"
about = "Health stays full."  # optional: the line under the list
page = "player"               # player | vehicle | world | weapons | misc
kind = "toggle"               # toggle | button | value
enabled = true                # false: listed dimmed, nothing done (placeholders)

# Where (one of pattern, rva, native):
pattern = "48 8B 05 ?? ?? ?? ?? 48 85 C0"   # bytes in the image; ?? any byte; must match once
offset = 3                                  # added to the match (pattern only)
rip_relative = true                         # follow the 32-bit displacement there (pattern only)
# rva = 0x1234567                           # offset from the image's start
# native = 0x0123456789ABCDEF               # a function of the [natives] table
module = "main"                             # the game's exe (default) or a DLL's file name
pointers = [0x8, 0x280]                     # then: read a pointer, add 0x8, read, add 0x280

# What:
type = "f32"         # u8 i8 u16 i16 u32 i32 u64 i64 f32 f64 bytes
on = 1000.0          # written when switched on
off = 200.0          # written when switched off (optional: else the old bytes come back)
freeze = true        # written again 100 times a second while on
```

By kind:

| kind | keys | does |
|---|---|---|
| `toggle` | `type`, `on`, optional `off`, `freeze` | switches on and off |
| `button` | `type` + `on`, **or** `call = { args = [1, 2] }` | writes once, or calls a function at the address with up to 4 integer arguments |
| `value` | `type`, `min`, `max`, optional `step` (1), `default` (`min`), `freeze` | Left / Right step it and write it |

`type = "bytes"` takes `on = "90 90 EB"` or `on = [0x90, 0x90, 0xEB]` (1 to 256 bytes); `off`
must be as long. Integers may be written in hex (`0x...`), binary (`0b...`) or with `_`;
a u64 above i64's range is written as its bits (`0xFFFF_FFFF_FFFF_FFFF`).

The address is worked out when the entry is first used: the pattern is searched in the image
once and kept; pointers are followed at every use (the game may move what they point at). An
address that cannot be found, read or written gives a message on the menu's line, never a
crash. The menu cannot tell game builds apart: a file made for another build usually fails at
its patterns ("not in the image", "more than one place").

A table of the game's functions by hash, for `native =` entries:

```toml
[natives]
pattern = "..."      # or rva; how to find the table's start (pointers allowed)
offset = 3
rip_relative = true
stride = 16          # bytes per entry
hash_at = 0          # where in an entry its 8-byte hash is
function_at = 8      # and its 8-byte function address
count = 6000         # entries
```

**Calls** run on the menu's thread (the input poll's) the moment the button is selected. Many
game functions expect to be called from the game's own threads; calling one from elsewhere may
crash the game. This has not been tried on GTA VI. Prefer memory writes where possible.

## What needs the game files

Everything here was built and tested without GTA VI on the PC. Still to do with the game:

1. **Every cheat address.** Each placeholder in `cheats.toml` (god mode, never wanted, wanted
   level, stamina, super jump, fast run, no ragdoll, refill health, story-mode cash, vehicle god
   mode, repair, speed boost, stay on bikes, spawn vehicle, hour of day, freeze clock, weather,
   infinite ammo, no reload, give all weapons) needs its pattern or offset, pointer chain, type
   and values found in the game. None was invented.
2. **The natives table**: whether GTA VI has one the `[natives]` description can find, and its
   layout. Until then `native =` entries are refused.
3. **Calls**: whether a function can be called from the menu's thread, or needs a hook on a game
   thread.
4. **Game speed**: which clocks the game reads (the World & Time row says whether it called
   ours at all), whether its simulation and animation follow them, and what audio does at
   other speeds.
5. **The menu in the game**: its size and place on screen at 1080p / 1440p / 4K, the open key
   and pad combination against the game's own bindings, and that the game gets no input while
   it is open.
6. **Memory search**: how long a full search of the game's memory takes (the game uses many
   gigabytes), and whether the 2,000,000-result cap needs raising.

## Not done

- The panel is opaque: the overlay copies its picture over the frame, it does not blend. A
  see-through panel needs a drawing pass of its own.
- No AmericasLauncher setting: the menu needs none (it has its own settings file).
