# Chocolate Menu

Chocolate Menu is the trainer built into Chocolate for **single-player story mode**: a narrow,
dark, see-through panel with rounded corners in the upper right of the screen. It is closed until you open
it. There is nothing to install beside Chocolate: no trainer DLL, no cheat file, no addresses to
find.

From the top: a header (a chocolate bar on a tile, **CHOCOLATE** and `STORY MODE / TRAINER`);
the path to the page (`MAIN MENU > WARDROBE > BODY & PHYSIQUE`); one list of single-line rows,
the label at the left (rows of the main menu that open a section have the section's icon on a
small tile) and at the right its value, an on/off switch or a chevron (`>`, only on rows that
open a page), with a rounded amber-brown band on the selected row; one line of help or the last
action's result; the buttons of the device in hand as key caps (`ENTER Select`, `A Select`,
`✕ Select`); and a slim footer: `OFFLINE • STORY MODE`, the last action's state, and the
selection's count (`03/17`).

At 1920 x 1080 the panel is 440 pixels wide, 15 from the side and 115 from the top, and a row is
30 pixels high. At 1440p and 4K it keeps the same share of the screen's height; on an ultrawide
screen it is the size it is at 16:9 of the same height. A page shows up to 18 rows at once; a longer one moves a row at a time, keeping
the selected row (and two rows past it) in view. The panel never changes size for a result or a
help text: text that does not fit its line is cut with `…`.

**Your own header:** save a PNG as `chocolate-menu-banner.png` beside `settings.ini` (the
`data\7952987A\` folder; `%LOCALAPPDATA%\chocolate\data\7952987A\` when started from
AmericasLauncher) and start the game. It takes the header's place and is stretched to it, so draw
it at the header's shape: 440 x 74 pixels, or a multiple (880 x 148). 8 bits a channel (what image editors write), not
interlaced; transparency is kept. The log says if it could not be read, and Chocolate's header
is shown instead.

![Chocolate Menu's first page](images/chocolate-menu/home.png)

**Offline only.** The menu has nothing for online play: no online money, RP or unlocks, and
nothing that talks to a network or reaches other players. Chocolate answers the game as a console
that is offline, always.

## Opening it

| | Keyboard | Xbox pad | PlayStation pad |
|---|---|---|---|
| Open / close | **F11** | **Menu + Y** (pressed together) | **Options + △** |
| Move | Up / Down, or number pad 8 / 2 | d-pad or left stick | d-pad or left stick |
| Change a value | Left / Right, or number pad 4 / 6 | d-pad left / right | d-pad left / right |
| Select | Enter, or number pad 5 | A | ✕ |
| Back (closes on the first page) | Esc, Backspace, or number pad 0 | B | ○ |
| Page up / down a list | Page Up / Page Down | LB / RB | L1 / R1 |
| Mark or unmark a favorite | Tab | Y | △ |
| Type an amount or a search | letters and digits, Backspace erases, Enter sets, Esc cancels | | |

Holding a direction scrolls: it moves again after a third of a second, then twelve times a
second, until you let go. Each page remembers the row you left it on, for as long as the game
runs. The page's line names the buttons of the device used last: a keyboard's, an Xbox
pad's, or a PlayStation pad's.

The key can be changed on the **Settings** page: F11, F12, F6 to F1, Insert, Home, End or
Delete. F7 to F10 are never offered: the layer uses them (F9 the performance panel, F10 the
settings menu, F7/F8 in diagnostics builds). The menu's key is never passed to the game.

### The pad shortcut

Two buttons pressed together, in either order, within 0.06 s of each other, open and close the
menu. The default is **Menu + Y** (Options + Triangle). It is not the two stick clicks: the game has
Focus / Special on LS + RS. Settings has **Pad Shortcut** (on or off) and **Shortcut Button 1**
and **2**: View, RS, LS, LB, RB, Menu, the d-pad's four, A, B, X, Y; any two different ones but
View with Menu, which is the F10 settings menu's. F11 always works.

- **When the two are pressed together the game sees neither**, not the press and not the hold,
  until both are let go. It fires once: holding does not toggle again, and both must be let go
  before it can fire again.
- **One of the two alone keeps its use in the game**, 0.06 s late (plus up to 8 ms, one poll of
  the pad): that is how long the menu waits for the other. A tap shorter than that is given to
  the game as a 0.08 s press from the moment it is let go. A button held past 0.06 s and then
  joined by the other is the game's, both of them. **No other button, stick or trigger is ever
  delayed.**
- A pad that Windows lists twice (its own interface and a virtual XInput copy) opens the menu
  once and moves one row per press.

| | |
|---|---|
| ![Xbox prompts](images/chocolate-menu/pad-xbox.png) | ![PlayStation prompts](images/chocolate-menu/pad-playstation.png) |

### While it is open, and after

While the menu is open the game gets no keyboard, mouse or pad input: each pad stays connected
and reads at rest (no buttons, sticks centred, triggers up), and a DualSense's touchpad is not
passed on. Opening it with the throttle, aim or a stick held lets that go in the game at once.

When it closes, whatever is still held stays at rest for the game, each control on its own: a
button until it is let go, a trigger or a stick until it is back at rest, a key until it is up.
So the B or ○ that closed it is never a crouch, and a trigger held through the close does not
fire. Anything pressed fresh after the close is the game's at once.

F10's settings menu is asked first on every poll: while it is open, or still holding back the
press that closed it, Chocolate Menu gets no input at all, so one press never works both.

The panel is drawn at a size that follows the picture's height (and the display's scaling where
that asks for more), so its rows take the same share of the screen at 1080p, 1440p, 4K and on an
ultrawide display. It stands at the right or the left side (Settings > Menu Side).

On a picture too narrow for that (less than about 1000 pixels wide at 1080 high) the panel takes
at most 42% of the width.

| 1440p | 4K | Ultrawide (3440 x 1440) |
|---|---|---|
| ![1440p](images/chocolate-menu/home-1440p.png) | ![4K](images/chocolate-menu/home-4k.png) | ![Ultrawide](images/chocolate-menu/home-ultrawide.png) |
| ![1440p](images/chocolate-menu/weapons-1440p.png) | ![4K](images/chocolate-menu/weapons-4k.png) | ![Ultrawide](images/chocolate-menu/weapons-ultrawide.png) |

## The first page

Six actions, each done with one press of Enter (or A), then the pages.

| Row | Enter | Left / Right | What the menu reads back before it says "applied" |
|---|---|---|---|
| **Add to BuckMe Bank** | credits the amount to the playing character's story-mode BuckMe bank balance | the amount: $1,000 to $10,000,000 (Money & Banking has a custom amount) | the bank balance before and after: `BuckMe +$100,000 confirmed: $248,500 to $348,500; pocket cash unchanged.` Pocket cash is a separate row on Money & Banking. |
| **Change Outfit** | wears the next outfit of the playing character | the outfit before / after | the outfit the game says is worn. An outfit the game will not put on is reported, and the one worn is named. |
| **Play As** | opens the Play As browser (below) | | |
| **Spawn & Enter** | spawns the chosen vehicle on clear ground beside you and seats you in it | the vehicle, among your favorites (or all of them) | that the game made the vehicle (a new vehicle it reports); you are seated only after that. |
| **Duplicate & Enter** | spawns a second vehicle of the model you are in, clear of the first, and seats you in the copy; the first is left as it was | | that the game made it. Paint and Max Upgrades are put on the copy **when they were set from this menu**; the menu has no verified way to read paint or upgrades put on elsewhere, and says so. On foot it says there is no vehicle. |
| **Clear Wanted Level** | sets the wanted level to zero | | the wanted level itself, read after the change. |

**Never Wanted** is a separate switch (Player & Movement): it keeps the level at zero until you
turn it off. **All Toggles Off** on the first page turns every switch off at once, undoes the
Glitches & Fun effects and puts the game speed back to 1x.

| | |
|---|---|
| ![A deposit applied](images/chocolate-menu/deposit.png) | ![Before the game is ready](images/chocolate-menu/standby.png) |

## Play As

**Play As** changes the model of the character you control. **Spawn Nearby** makes a separate
actor beside you and leaves you as you are. They are separate rows on each actor's page.

| | |
|---|---|
| ![Play As](images/chocolate-menu/play-as.png) | ![Animals](images/chocolate-menu/animals.png) |
| ![An actor's page](images/chocolate-menu/actor.png) | |

- **The list is the running game's own.** Story Characters, Civilians, Law Enforcement and
  Animals are read from the game's model registry by the engine, so only models this game build
  has are listed, each by display name with its internal model name on its page. **Search**
  finds either (`dog`, `cal`, `crm_dog`; spaces, `-` and `_` do not matter). The engine's name
  table for build 1.0.2.1 has Cal, two Brians and many dogs; it has **no entry named Mandie**,
  so that character is listed only if the game's registry gives it under a name you can search.
- **Favorites** (Tab or Y on an actor) and **Recently Used** (the last twelve) are kept on disk.
- **Quick rows:** Play as a Dog, Random Civilian, Random Animal, Restore Original Character.
- **The way back is kept.** The engine notes the original character once, before the first
  swap, and keeps it through any number of swaps; the menu also notes the outfit worn then.
  Restore Original Character puts that character back; when it is already the one played, the
  row says so and sends nothing.
- **`applied` is said only after a check:** the game's player model must read as the one asked
  for, in a session that is still in the world and running. A model that does not load in a few
  seconds is reported as not applied, and you stay as you were.
- **As an animal** the engine gives the animal its movement (run, sprint, jump; birds and fish
  have their own). The menu's weapon, wardrobe and vehicle rows wait: they say
  `Not while you play as an animal. Play As, Restore Original Character first.`
- **Session-local.** Nothing about a swap is written to the menu's file or sent to the save by
  the menu, and a swap is refused while you are in a vehicle. If the game itself puts the
  original back (a death, a cutscene, a mission change), the menu says so once and forgets the
  swap.

The Play As row and page are shown only when the engine's bindings for creating and swapping
actors were found in this game build.

### When an action is refused

Every change goes to the game's own thread through the engine's queue, and only in a session the
menu has checked:

- the engine found **verified bindings for this game build** (1.0.2.1). On another build nothing
  is guessed: rows are grey and say `Unavailable: no verified bindings for this game build`;
- the player is **in the world and the game is running**: while it loads, or is paused, a row
  says `Not now: the game is loading or paused`;
- the thing acted on is there: no vehicle, no outfit list, or a vehicle that never appeared, is
  said in words.

The footer says where the last action stands, from what really happened: `QUEUED` (gold) it was
handed to the game's thread and the menu is waiting to read the answer; `APPLIED` (green) the
menu read the game's state back and saw the change (the bank balance, the outfit worn, the
wanted level, the player's model, the vehicle spawned and sat in, the actors spawned), or wrote
its own file or list (a saved look, place, build or loadout, a favorite, a pack enabled);
`SENT` (gold) it was sent and its effect is **unverified**: nothing in the game is read back for
it; `UNAVAILABLE` (amber) it was not tried; `FAILED` (red) the game did not carry it out, or
gave no answer in 60 seconds (`timed out`, for example while the game is paused). A queued
action whose session ends (the engine detaches or is switched off) is dropped as `UNAVAILABLE`.
Every switch (God Mode, Unlimited Ammo, Never Wanted and the rest), All Toggles Off, Reset All
Effects, Game Speed and a pack's abilities say `SENT` and `sent, unverified`: the menu sets the
engine's switch or the clock and does not read the game to see that it took. So do the rows the
menu cannot read back at all (Heal, Repair, weather and the like): `SENT`, never "done": look at
the game. `QUEUED` is only for an action whose answer the menu waits for, and the row pressed
shows `QUEUED` itself at once, until the answer comes. Pressing it again meanwhile sends
nothing twice (`still being given`, `still fitting`, `still putting it on`); a part stepped
twice before the game answers fits the one after the one being fitted. Weapons given are
confirmed by the game's own check that the character has them, and their ammo refilled only
then; one the check does not find is given up on after about 2 seconds of game ticks (120),
and until then another weapon press says `A weapon is still being given.` Add Ammo is confirmed
when the inventory takes the ammo. With the menu open the game is asked once a second to read
what the pages show (outfit, wanted level, cash); closed, it is asked only for an action under
way: once as it settles, then every 30 ticks while it is not read back. An action is looked for
at every poll of the input for its first half second, then ten times a second. A layer option
(Settings) says `SENT` when it is written to the settings file and `UNAVAILABLE` when it is not
there in this run or a variable of the environment fixes it. Each outcome is written once to
`play.log`, as a `menu` line: `<WORD> <row>: <what was said>`. Menu rows, favorites and the first page all
go through this one checked path; there are no other shortcuts.

Rows whose binding was not found in the running game build (Play As, Remove All Clothing, Slow
Motion) are left out of the menu, not shown greyed.

## Pages

| Page | What is on it |
|---|---|
| **Player & Movement** | God Mode, Unlimited Stamina, Clear Wanted Level, Never Wanted, Wanted Level, Heal, Refill Stamina & Cores, Clear Bounty & Heat, Refill & Clean (No Penalties), Clean Player, Super Jump, Fast Run, Fast Swim, No Ragdoll, Seatbelt, Invisible, Ignored by Everyone, Never Drown |
| **Health & Consumables** | your health and its most (read from the game), Heal, Refill Stamina & Cores, and items given through the game's own inventory: what the game files under Medical & Buffs (Adrenaline, First Aid Kit, Trauma Kit, the Manifesticks, and also its Ammo Pack and Explosives Pack) and food (Zombix and the rest), asked by an Amount of 1, 5, 10 or 25 (Left and Right on an item change it). A gift is `APPLIED` when the game's inventory takes it (a transaction it issues; it may be a carried sub-inventory, and on the engine's fallback path only one may be added). Heal and Refill work as an animal; items do not. How many you then hold is not read (there is no verified count), so there is no "unlimited" or "maximum" for items |
| **Body & Physique** (from Wardrobe) | for Lucia and Jason apart: the game's body fat (-1 to 1) and muscle (-0.5 to 1), and its 27 body morphs in their own ranges, the lower body first (Buttocks Size, Weight and Muscle; Hips Width and Muscle; Waist; Thighs; Calves), then torso, bust, back and shoulders, arms, neck. Presets: Default, Slim, Fit, Athletic, Curvy, Muscular, Max Muscle, Heavy, Max Fat, Max Lower Body, Random. Copy From the other lead, Save Physique and Load Saved Physique (kept in `chocolate-menu.toml`), Restore Default. Changes say `SENT`: the game gives no read-back of a shape. The body only: the profile's Muscle and Body Fat figures and the save's stats are not written. When the lead played changes, that lead's physique is given to the body |
| **Money & Banking** | the BuckMe bank and pocket cash balances, the amount (presets, or Custom Amount typed in), Deposit to BuckMe Bank, Add to Pocket Cash, Unlock Cash Caps |
| **Wardrobe** | Next Outfit, Browse Outfits (those of the playing character's rig; Outfits Of shows another's), **Restore Original Outfit** (the outfit worn before this menu first changed anything), Save Current Look and Saved Looks (kept on disk), Random Outfit, the clothing slots, **Remove Item** (hat, glasses, mask, jacket, top, bottoms, footwear, bag, watch, gloves, dress), **Remove All Clothing** (outer clothing off; the model's base body layers stay), Clean Clothes |
| **Vehicles** | Spawn Vehicle (Search by name or model, classes, every vehicle the game lists), Spawn & Enter, Duplicate & Enter, **Save This Build** and **Saved Builds** (model, with the paint and Max Upgrades set from this menu; Left twice deletes one), Repair, Paint, Max Upgrades, **Customize** (the parts of the vehicle you are in, a row a category as the game offers them: hood, bumpers, spoiler, skirts, rims, tyres, engine, brakes, suspension and the rest; Left and Right fit the part before or after, and the game's own read of the part fitted confirms it), Vehicle God Mode, Auto Repair, Infinite Fuel, Refill Fuel, Wash, Flip Upright, Rainbow Paint, Into Nearest Vehicle, Delete This Vehicle |
| **Weapons & Ammo** | Give Weapon (Search by name or model, or by kind), **Save Loadout** and **Give Saved Loadout** (the weapons this menu gave), Ammo Amount (30 to 999) and Add Ammo, Refill Equipped Weapon, Refill All Weapons, **Unlimited Ammo** and **No Reload** (two separate switches), One-Hit Kill, Explosive and Fire Ammo, Explosive Melee, No Weapon Wear, Remove All Weapons (asked twice) |
| **Teleport** | To Map Waypoint, named places by area, Save This Place |
| **World & Weather** | Hour, Freeze Clock, Weather, Next Weather, Lock Weather, Gravity, Traffic, Pedestrians, Spawn Actor, Spawn Prop, **Clean Up** (removes only the actors and props this menu spawned) |
| **Glitches & Fun** | Low Gravity, Moon Jump, **Super Speed**, Ragdoll Now, Slow Motion, Rainbow Cars, Rainbow Paint, Horn Boost, Bounce Cars, **Car Jump** (Space or RB while driving), Traffic Randomizer, **Spawn Random Actor**, **Clean Up Spawned** (only what this menu spawned, with the count), and **Reset All Effects**, which turns each effect off and puts gravity and time back |
| **Favorites** | the vehicles, outfits, weapons, places, actors and switches you marked with Tab or Y, each used with Enter |
| **Settings** | Open Key, Pad Shortcut, Shortcut Button 1 and 2, Menu Side, Frame-rate cap, Upscaler, Performance Panel, Game Speed, Keep Game Speed at Start, Mods, Runtimes, Engine Status |

Not in the menu, because the engine gives no verified way to do them: weapon attachments,
previewing a clothing piece before wearing it (a slot is worn at once; Restore Original Outfit
undoes it), and reading paint or upgrades that were not set from this menu.

| | |
|---|---|
| ![Player](images/chocolate-menu/player.png) | ![Money & Banking](images/chocolate-menu/money.png) |
| ![Wardrobe](images/chocolate-menu/wardrobe.png) | ![Vehicles](images/chocolate-menu/vehicles.png) |
| ![Spawn Vehicle](images/chocolate-menu/spawn.png) | ![Weapons & Ammo](images/chocolate-menu/weapons.png) |
| ![Glitches & Fun](images/chocolate-menu/fun.png) | ![A community pack](images/chocolate-menu/pack.png) |

The pictures are the game's own menu renderer (`larp_gpu::overlay::side`) drawing the menu's own
pages, placed where the game would place them over an abstract background, with a stand-in for
the game supplying example values. The game was not running: `tools/menu-preview`.

**Engine Status** (Settings) lists what the engine found in the game and each first-page
action's binding, for a report when something says unavailable. Its **Remove All Clothing** and
**Restore Outfit** rows say `ready`, or the one reason the Wardrobe row is missing or grey, in
this order: the engine is switched off; the engine did not attach to this build of the game
(with the engine's own message); the game is not in the world yet; the session is not offline
story mode; you play as an animal; or the build's address table has no `strip_base_outfit_hash`,
which is the only binding Remove All Clothing needs (the row is then left out of Wardrobe).

## Community packs

**Play As > Community Packs** lists the character packs in `%LOCALAPPDATA%\chocolate\packs`:
Import Packs, Reload, Restore Original Character, and a page for each pack with Play As, Spawn
Nearby, Enabled, its looks and its abilities with their keys. A pack is data only: a look on
Lucia or Jason (or a model of the game's) and abilities picked from flight, hover, super speed,
super strength and an energy beam, each with a key, a pad pair, a cooldown and its numbers.
Abilities work with the menu closed and stop, with everything put back, on Restore, death, a
change of session or of model, and All Toggles Off. The format, its schema, the checker
(`chocolate.exe pack-check <folder>`) and a sample hero, Nova Flare, are in
[`docs/packs`](packs/README.md). The engine's own built-in sample characters are not shown.

### Game speed

Settings > Game Speed makes the game's clocks run faster or slower (0.1x to 4x). Chocolate answers
the game's clock imports (`QueryPerformanceCounter`, `GetTickCount(64)`, the interrupt-time
queries, `timeGetTime`); after the first change each clock runs at the chosen rate from the time
it had, so no clock goes back. Waits (`Sleep`) stay in real time, and a game that reads the
processor's time-stamp counter directly is not slowed. Whether GTA VI's simulation follows these
clocks is **not known yet** (no game run). Keep Game Speed at Start starts the next run at the
saved speed.

### Settings

Frame-rate cap and Upscaler are the same options as F10's menu: a change is saved to
`settings.ini` and takes effect as F10 says. An option fixed by a `LARP_*` variable shows in
orange and cannot be changed. Performance Panel is F9's panel.

## Files

`chocolate-menu.toml`, beside the layer's `settings.ini` in the game's data folder under `data\`
(the console window prints the full path at start), holds the menu's settings and favorites. It
is written when a page or the menu closes after a change; there is nothing to save by hand.

```toml
open_key = "F11"          # F11 F12 F6 F5 F4 F3 F2 F1 Insert Home End Delete
pad_shortcut = true       # the two buttons below, pressed together, open and close it
pad_button_1 = "View"     # View RS LS LB RB Menu, D-pad Up/Down/Left/Right, A B X Y
pad_button_2 = "RS"       # (L3, R1, Create and the like are read too)
side = "right"            # or "left"
keep_game_speed = false
game_speed = 1
deposit = 100000          # what Add to BuckMe Bank credits
enter_after_spawn = true
spawn_vehicle = "vehicle:1A2B3C4D5E6F7A8B:Name"   # the first page's vehicle
favorites = ["vehicle:1A2B3C4D5E6F7A8B:Name", "actor:1A2B3C4D5E6F7A8B:Name"]
recent_actors = ["actor:1A2B3C4D5E6F7A8B:Name"]          # Play As, Recently Used
vehicle_builds = ["1A2B3C4D5E6F7A8B:FF8000:1:Name"]      # model : paint or - : maxed : name
loadout = ["weapon:1A2B3C4D:Name"]                       # Give Saved Loadout
```

Saved looks and saved places are the engine's files, in the same folder.

`LARP_NO_MENU_ENGINE=1` starts Chocolate without the engine: the settings pages work, the
actions say unavailable.

An older Chocolate's `cheats.toml` (address entries you filled in yourself) is no longer read:
the menu has no placeholder rows, memory search or cash finder any more.

## Where it comes from

- The panel, its pages, the checks around each action and the theme are Chocolate's own.
- The actions run on the trainer engine of M0 Mod Menu (Moiz Chouhan, GPL-3.0-or-later), built
  into Chocolate unchanged: `third_party/m0-trainer-engine`, with its verified addresses for
  build 1.0.2.1.
- How the menu is used follows Menyoo DX12's public documentation (MIT): Search and Favorites at
  the top of a list, Tab or Y to mark a favorite, number-pad navigation, Backspace to go back,
  search by display or model name. None of its code, proprietary or otherwise, is in Chocolate.

## Tested, and not

Tested without the game (it is not on the build machine): navigation by keyboard and pad, every
action's dispatch, refusal and confirmation against a stand-in for the game, the settings file,
hold-to-scroll, the pad shortcut (one button alone, both orders, held, a pad listed twice), the
menu's hold on the whole pad while open, what stays at rest after the close, Play As (swap, failure to load, the game putting the original back, restore),
loadouts, builds, the effects and their reset, and the drawing at each scale. **Nothing on this page has been run in GTA VI yet**; every live
action is unverified until this checklist is done on a PC with the game (build 1.0.2.1, story
mode, in the world, title line showing a green `LIVE`).

[`CHOCOLATE-MENU-AUDIT.md`](CHOCOLATE-MENU-AUDIT.md) lists every row with its code, its unit
tests and the defects found by reading the code (`D1`..`D25`); the rows below name them where
a check is expected to fail. Report each result (pass, fail, or not tried) with the row's name,
the footer word, the menu's message and the `menu` lines of `play.log`.

### Before you test

- **Back up the saves, by copying.** Close the game. Copy (never move) the whole data folder:
  `Chocolate\data\7952987A\` with the bundled launchers, `%LOCALAPPDATA%\chocolate\data\7952987A\`
  otherwise (`chocolate.exe config` prints the `data_dir` in use). It holds the saves, the
  layer's settings, `chocolate-menu.toml` and the engine's folder `menu-engine\` (saved looks,
  saved places, `protagonist-swap.ini`). Better still, test on a copy: copy the whole `data`
  folder elsewhere and start with `LARP_DATA_DIR` pointing at the copy, so nothing the menu
  does reaches your own saves. Deposits and weapons given are written into the
  save when the game saves; there is no undo for them. (Refill & Clean writes no stat: see its
row.)
- **Story Lead Swap is kept across runs** (`menu-engine\protagonist-swap.ini`); turn it off
  with Back to the Story's Characters before ending a test, or delete that file from the copy.
- **Write down** the Chocolate version (window title, or `chocolate.exe --version`), the commit
  (`BUILD.txt`, or `git rev-parse HEAD` for a build of your own), the game's build (1.0.2.1 is
  the only one the engine's tables are for), the GPU and driver, and the profile
  (`series-s` / `series-x`). Start with no other mods and no `LARP_*` variables beyond the
  launcher's.
- Keep `Chocolate\logs\play.log` of each session (`chocolate.exe zip-logs` bundles it); the
  menu's lines start with `menu ` and the engine's with `menu engine`.

### Engine start

1. Start the game and load a story save. Before opening the menu, `play.log` has
   `menu           Chocolate Menu 0.6: …` and `menu           community packs: …`, and no
   `menu engine` line: the engine starts only at the first opening.
2. Open the menu (F11). Expect `menu           live engine started (files in …\menu-engine)`,
   then within a few seconds `menu engine    [M0 Mod Menu] [Trainer] Attached @ 0x…`
   (with `(chained)` or `(fallback tick)` when another mod holds the game's tick). Note how long
   the first opening takes; a short stall of input there is expected (D20), report its length.
3. Settings > Engine Status: Session `live`, Game Image a hex base, Ticks rising, Vehicles,
   Weapons and Actors above 0, Play As `bound`, Remove All Clothing `ready`.
4. If not: a `Build mismatch …` or `Hook pending …` line in the log and the Session row's text
   say why; report them. `Ready (N RVAs) — scanning game` that never changes means the game's
   image was not found. `standby` in the world (not paused, not loading) for more than a few
   seconds is a failure: report the Ticks row (rising or not).
5. Actors at 0 while Vehicles and Weapons are filled stays so for the run (D6): note it, and
   whether opening the menu only once in the world (after a fresh start) changes it.
6. `LARP_NO_MENU_ENGINE=1`: no `live engine started` line; the pages are listed, every game
   row says `Unavailable: the menu's engine is switched off`, the footer says `ENGINE OFF`.

### Key scenarios

1. **Dog and back.** Play As > Play as a Dog. The footer should go `QUEUED` then `APPLIED`, and
   you are a dog: walk, sprint, jump, turn the camera. Weapons, Wardrobe and Vehicles rows say
   they wait. Restore Original Character: you are yourself again, with your outfit, weapons and
   money as before.
2. **A named character.** Play As > Search, type `cal`, Enter on the result, Play As Cal:
   `APPLIED`, and you control Cal. Swap to another, then Restore: the first character is back.
3. **Weapon and ammo.** Weapons & Ammo > Search, give a pistol: `QUEUED` then `APPLIED` ("given
   (the game reads it in your inventory)"); it is in the wheel with full ammo. Ammo Amount 250,
   Add Ammo: `APPLIED` when the inventory takes it, and the reserve is 250 more.
4. **Unlimited Ammo.** On (the footer says `SENT`, not `APPLIED`: check it in the game): fire a
   full magazine and reload; the reserve does not fall. No Reload
   on: the magazine does not empty. Each off: ammo falls again.
5. **Unlimited Stamina.** On: sprint for a minute without slowing. Off: stamina drains again.
6. **Remove and restore an outfit.** Wardrobe > Remove Item (top), then Remove All Clothing,
   then Restore Original Outfit: the outfit worn at the start is back, `APPLIED`.
7. **BuckMe deposit.** Note the bank balance in the game's bank screen. Enter on Add to BuckMe
   Bank. The menu should say `confirmed` with before and after; the bank screen should show the
   same new balance, and pocket cash unchanged.
8. **Spawn & Enter, Duplicate & Enter.** The vehicle appears on clear ground and you are in the
   driver's seat. Paint it and Max Upgrades, Duplicate & Enter: a second car with the same
   model, paint and upgrades, you in it, the first untouched. Save This Build, then spawn it
   from Saved Builds.
9. **Wanted.** Get two stars, Enter on Clear Wanted Level: the stars go. Never Wanted on: no
   stars return; off: they can again.
10. **Spawn Nearby and Clean Up.** Spawn two actors and a prop, then World & Weather > Clean Up:
    those go, and nothing else in the world does.
11. **Glitches & Fun.** Each effect on, then Reset All Effects: gravity, time and traffic are
    as before.
12. **Swaps and the save.** While playing as another character: die, start a mission, watch a
    cutscene. Then save, load that save: you are the story's character, with the same
    inventory, money and story progress as before the swap.
13. **Pads**, each with an Xbox pad and a DualSense, over USB and Bluetooth:
    - Menu alone pauses and Y alone enters a vehicle, as before (0.06 s late).
    - Menu + Y opens the menu on foot and while driving; no pause, no vehicle entry.
    - With the menu open: the d-pad and left stick move it; both sticks and both triggers do
      nothing in the game. The page's line names the pad's own buttons.
    - Close with B / ○ while holding a trigger or a stick: no crouch, no shot, no movement until
      each is let go; then they work.
    - F10 over the menu takes the input; closing F10 does not act on Chocolate Menu.
    - Alt-tab away and back, unplug and plug the pad while the menu is open: it stays open and
      the game stays at rest.
    - With DS4Windows or Steam Input showing a virtual Xbox pad beside the DualSense: one
      opening per press, one row per press, and nothing in the game while the menu is open.
14. **Refusals.** Open the menu during a loading screen: rows are grey and say `Not now`.
15. **Clothing on both leads.** As Lucia, then as Jason: Wardrobe > Remove All Clothing; note
    exactly which pieces come off and which stay (the row promises only that the model's own
    body layers stay). Restore Original Outfit: the outfit worn before is back, piece for piece.
    If the row is missing, read Settings > Engine Status > Remove All Clothing and report it.
16. **New effects.** Super Speed, Car Jump (Space, and RB on a pad, while driving), Spawn Random
    Actor three times, Clean Up Spawned: the count goes to 0 and only those three are gone.
    From reading the code, the pad half is expected to fail (D1): the engine is never given the
    pad, so RB, L3 and stick + A do nothing; report it either way.
17. **A community pack** (`docs/packs/sample/nova-flare`, imported from the menu): the checks
    listed at the end of `docs/packs/README.md`.

### Every row

How to confirm, for every row: the footer word (`QUEUED`, `APPLIED`, `UNAVAILABLE`, `FAILED`),
the message under it, and the game. Only answers that settle later are written to `play.log`
(`menu           <message>`: deposits, wanted, outfits, spawns, Play As, Restore), plus game
speed, pack abilities and pack imports. A row that answers at once (toggles, `QUEUED` rows,
refusals) writes nothing (D22): confirm it on screen. `APPLIED` on a toggle means the engine's
switch was set, not that the game was read (D3); judge by the game.

"Off" is what to check after turning the row off, or after All Toggles Off / Reset All Effects
/ Restore. Do each row once with the keyboard and once with a pad.

**Main Menu** (rows also reached from other pages are checked there)

| Row | Steps | Expected | Log | Off, restore |
|---|---|---|---|---|
| Add to BuckMe Bank | Note the bank balance on the game's bank screen; Left/Right to $10,000; Enter | `APPLIED`, "BuckMe +$10,000 confirmed: … to …"; bank screen agrees; pocket unchanged | `menu           BuckMe +…` | None. Then Money > Unlock Cash Caps: expected to show off although the deposit raised the caps (D5) |
| Change Outfit | Enter twice | `APPLIED` "…: worn (the game reads it back)"; outfit changes | yes | Wardrobe > Restore Original Outfit |
| Spawn & Enter | Enter on foot, in the street | a vehicle on clear ground, you in the driver's seat, `APPLIED` | yes | Delete This Vehicle |
| Duplicate & Enter | In a vehicle you painted, Enter | a second one with the same paint; the first stays | yes | |
| Clear Wanted Level | Get 2 stars; Enter | stars gone, `APPLIED` "Wanted level cleared …" | yes | |
| All Toggles Off | Turn on five toggles from different pages, Lock Weather, Slow Motion, Game Speed 2x; Enter | all off, gravity and time normal, speed 1x | game speed line only | Lock Weather is expected to stay on (D11) |

**Player & Movement**: for each toggle, turn it on, check, turn it off, check again.

| Row | Expected on | Expected off |
|---|---|---|
| Heal | health full (`SENT`) | |
| Refill Stamina & Cores | stamina and cores full | |
| God Mode | no damage from falls, fire, gunfire | damage again |
| Unlimited Stamina | sprint a minute without slowing | stamina drains |
| Clear Wanted Level, Never Wanted | as Main Menu; Never Wanted on: no stars return after a crime | stars return |
| Wanted Level | Left/Right to 3: three stars; 0: none | |
| Clear Bounty & Heat | bounty and heat gone | |
| Super Jump | high jumps on foot | normal; also check that Fun > Moon Jump off leaves it on (D13: expected off) |
| Fast Run | keyboard: W + Shift runs fast; pad: stick forward + A (D1: expected nothing) | normal |
| Fast Swim | fast swimming | normal |
| No Ragdoll | a car hit does not knock you down | knocked down again |
| Seatbelt | a crash does not throw you out | thrown again |
| Invisible | your character is not drawn; people do not react | drawn |
| Ignored by Everyone | police and people ignore a crime | they react |
| Never Drown | stay under water two minutes | drowns |
| Refill & Clean (No Penalties) | health, cores and armour full, blood gone, reloads at full speed (the engine's `MaxAllPlayerStats`: it raises no stat; Strength, Cardio and Focus are not in the menu, there being no verified stat identifiers for them) | none |
| Clean Player | blood and dirt gone | |

**Health & Consumables**

| Row | Steps | Expected |
|---|---|---|
| Health | take damage, look | the figure falls; Heal: back to its most |
| Adrenaline, Zombix, First Aid Kit | Amount 5, Enter on each; open the game's own inventory | `APPLIED`, and 5 more of each in the inventory (fewer, or none in the visible inventory, is a finding: note which) |
| Any item, as an animal (Play As) | Enter | `UNAVAILABLE`, nothing given |

**Body & Physique** (Wardrobe > Body & Physique)

| Row | Steps | Expected |
|---|---|---|
| Preset Max Lower Body, as Lucia | Enter; look from behind | fuller glutes, hips and thighs at once; `SENT` |
| Buttocks Size, Hips Width, Thighs Weight | Left / Right | the shape changes a step each press; stops at the range's end |
| Body Fat, Muscle | Left / Right | heavier / leaner, more / less muscle |
| Lucia and Jason apart | shape Lucia; switch to Jason (story switch) | Jason has his own (unchanged) body; back to Lucia: hers returns |
| Lucia and Jason apart, the moment of the switch | watch the other lead as the switch ends | note whether the other lead shows the first one's shape for a moment before their own is given |
| Save Physique, Restore Default, Load Saved Physique | in that order | saved; back to normal; the saved shape again |
| Restore Default, after the game changed fat or muscle itself (eating, training) | Restore Default; play on | morphs off, fat and muscle neutral; note whether the game's own fat and muscle come back, and when |
| Outfits, cutscenes, a save and load | after a change | clothes fit the shape; note any clipping or a cutscene that resets it |

**Money & Banking**

| Row | Steps | Expected | Log | Off |
|---|---|---|---|---|
| BuckMe Bank, Pocket Cash | open the page | the same figures as the game's screens | | |
| Amount, Custom Amount | Left/Right; Enter on Custom, type `250000`, Enter; type `0`, then `3000000000` | the amount changes; 0 and over 2,000,000,000 are refused | | Esc keeps the old one |
| Deposit to BuckMe Bank | Enter with $250,000; then with $600,000,000 | first `APPLIED`; the second "took $… of $…" (the engine stops an account at $500,000,000, D24) | yes | |
| Add to Pocket Cash | Enter twice | pocket rises twice (each press adds) | no | |
| Unlock Cash Caps | on; deposit past the game's cap; off | on: the deposit is not cut at the game's cap; off: caps back | no | after off, a deposit is cut again |

**Wardrobe** (on Lucia and on Jason)

| Row | Steps | Expected | Log | Off, restore |
|---|---|---|---|---|
| Next Outfit, Browse Outfits, Outfits Of | step Outfits Of to the other lead; browse; Enter | `APPLIED` and worn | yes | Restore Original Outfit |
| Restore Original Outfit | after any of the rows above | `APPLIED` "Original outfit restored" | yes | Fails expected after a change on one lead, a switch to the other, then Restore (D7); and "nothing to compare with" after Random Outfit alone (D7) |
| Save Current Look, Saved Looks | save a look; change outfit; Saved Looks > the look | outfit back, at the character's own height (180 cm, scale 1), with the fat and muscle this menu set (neutral if none). A look saved while playing a pack character also keeps 180 cm and scale 1: wearing it resets the pack's own height | no | Restore Original Character |
| Random Outfit, Slot 1..6 | Enter; Left/Right on each slot | pieces change at once (`SENT`) | no | Restore |
| Remove Item, Remove All Clothing | each piece in turn; then all | those pieces come off; the model's own body layers stay | no | Restore Original Outfit |
| Clean Clothes | after a fight | clean | no | |

**Vehicles**

| Row | Steps | Expected | Off, restore |
|---|---|---|---|
| Spawn Vehicle (a class, Search, Results) | spawn one of each class; Enter After Spawning off, then on | spawned; seated only when on | Delete This Vehicle |
| Save This Build, Saved Builds | paint, Max Upgrades, save; spawn it (Enter); Left twice deletes | the build comes back painted and upgraded | |
| Repair, Refill Fuel, Wash, Flip Upright | damage, drain, dirty, roll the car; press each | repaired, full, clean, upright | |
| Paint, Max Upgrades | Left/Right on Paint; Enter on Max Upgrades | colour changes at once; upgrades visible in a garage | none (no undo) |
| Customize | in a car, open it: the categories are listed (a bike, a boat, a plane too); Left/Right on Hood / Bonnet, Tyres, Rims, Front Bumper, Spoiler; Read Parts Again; get out, open it | each part seen on the car as it is fitted, APPLIED in the log; a category with one part, or none fitted, offers None; on foot it says so | None takes an optional part off; the parts stay as fitted |
| Vehicle God Mode, Auto Repair, Infinite Fuel, Rainbow Paint | on, drive into a wall / for minutes | no damage; repairs itself; fuel stays; colours cycle | off: normal; Rainbow leaves the last colour |
| Into Nearest Vehicle | on foot near a parked car | you are in it | |
| Delete This Vehicle | in a car you spawned | the first Enter asks; the second removes it | |

**Weapons & Ammo**

| Row | Steps | Expected | Off |
|---|---|---|---|
| Give Weapon (a kind, Search) | give one of each kind | `APPLIED` once the game reads it in the inventory; in the wheel, equipped, with ammo | |
| Save Loadout, Give Saved Loadout | give three, save; Remove All Weapons; Give Saved Loadout | the three are back | |
| Ammo Amount, Add Ammo | 250, Add Ammo | `APPLIED` when the inventory takes it; reserve +250 | |
| Refill Equipped Weapon, Refill All Weapons | after firing | full | |
| Unlimited Ammo, No Reload | as scenario 4 | | as scenario 4 |
| One-Hit Kill, Explosive Ammo, Fire Ammo, Explosive Melee | shoot or hit a target | one hit; explosions; fire; explosions | normal |
| No Weapon Wear | fire a long time | no wear | wear again |
| Remove All Weapons | Enter once, then Enter again | nothing at the first press; all gone at the second | none (only the menu's loadout gives back) |

**Teleport**

| Row | Steps | Expected |
|---|---|---|
| To Map Waypoint | set a waypoint on the map; Enter | you land on the ground there, not under it |
| An area's place | one in each area | there, on the ground |
| Save This Place | Enter | "saved"; the place is not listed anywhere to go back to (D8) |

**World & Weather**

| Row | Steps | Expected | Off |
|---|---|---|---|
| Hour | Left/Right | the time changes (it steps from the menu's 12:00, not the game's time) | |
| Freeze Clock | on, wait two minutes | the clock stands | runs; All Toggles Off unfreezes |
| Weather, Next Weather | step through all | each a different weather; none invalid (D12 when the list is short) | |
| Lock Weather | on, wait ten minutes | the weather stays | off: changes again; All Toggles Off leaves it on (D11) |
| Gravity | each value | jumps and falling objects follow | Reset All Effects: normal |
| Traffic, Pedestrians | 0 and the highest | empty and crowded streets | not reset by the menu: set back by hand |
| Spawn Prop, Clean Up | two props, then Clean Up | the props go, nothing else | |

**Glitches & Fun**

| Row | Steps | Expected | Off |
|---|---|---|---|
| Low Gravity, Moon Jump | each on, jump | floaty jumps; very high jumps | off: normal; Super Jump from Player is expected to go off too (D13) |
| Super Speed | keyboard W + Shift; pad stick + A | fast; pad expected nothing (D1) | normal |
| Ragdoll Now | Enter | you fall | |
| Slow Motion | on | everything slows | normal |
| Rainbow Cars, Rainbow Paint | on | traffic colours cycle; your car's colour cycles | stops |
| Horn Boost | in a car, E; on a pad L3 (D1: expected nothing) | the car leaps forward | |
| Bounce Cars | near traffic | nearby cars jump | |
| Car Jump | in a car, Space; on a pad RB (D1: expected nothing) | the car jumps | |
| Traffic Randomizer | on | traffic models vary | off |
| Spawn Random Actor, Clean Up Spawned | three, then Clean Up | `APPLIED` each; all three go | |
| Reset All Effects | after all of the above | all normal | |

**Play As, Story Lead Swap**

| Row | Steps | Expected | Log | Restore |
|---|---|---|---|---|
| Play as a Dog, Random Animal | as scenario 1; with keyboard and pad (D1: pad movement expected nothing) | `APPLIED`; you are the animal | yes | Restore Original Character, `APPLIED` |
| Random Civilian, Story Characters, Civilians, Law Enforcement, Search, Favorites, Recently Used | one from each | `APPLIED`; you control them; Recently Used lists them | yes | Restore |
| Spawn Nearby | from an actor's page | the actor beside you, `APPLIED` | yes | Clean Up |
| Story Lead Swap: Character Swap, Change, Plays As, Look, Lucia and Jason Trade Places | each in turn, then switch leads in the game | the lead plays as the chosen character with the chosen look | no | Back to the Story's Characters; restart Chocolate and check it stays off |

**Community packs**: the checks at the end of `docs/packs/README.md`, plus: Import Packs and
Reload on a loading screen (expected `Not now`, D15); hold Right on Enabled (expected to flip
repeatedly, D14); pause the game for three seconds with a pack's ability on (expected to stop
it, D10).

**Favorites**: mark a vehicle, a weapon, an outfit, a place and an actor with Tab / Y; each runs
from Favorites as from its page; close and restart Chocolate: they are still listed.

**Settings**: Open Key (each key opens it; F7-F10 are not offered), Pad Shortcut off and on,
Shortcut Button 1/2, Menu Side, Frame-rate cap and Upscaler (the same effect as from F10),
Performance Panel, Game Speed 0.5x and 2x (cutscenes, driving, the in-game clock; the log line
`menu           game speed …`), Keep Game Speed at Start (restart), Mods, Runtimes, Engine
Status.

### Edge cases

For each, with God Mode, Unlimited Ammo and Super Jump on, one pack ability on, and as Play As
a civilian unless the line says otherwise. After each: the session word, the toggles' switches,
what the game does, and whether an action pressed right after works.

| Case | Check |
|---|---|
| Death | You respawn as yourself or as the character played; pack abilities stop ("the character died"); the toggles' switches stay on: do the effects? Restore Original Character works |
| Cutscene | Open the menu during one: rows refused or accepted? The game afterwards as before |
| Mission start and fail | A mission with a forced outfit or vehicle: Restore Original Outfit after it; no menu effect breaks the mission's start |
| Loading screen | Footer `STANDBY`, rows `Not now`; after the load, `LIVE` again within seconds |
| Pause menu, map | Pausing over two seconds: footer `STANDBY` while paused; pack abilities stop (D10); after resuming the toggles still act |
| Vehicle enter/exit | Car Jump, Horn Boost, Vehicle God Mode only in a vehicle; Fast Run only on foot; Play As on foot only (refused in a vehicle) |
| Save and load | Save as a swapped character, load: you are the story's character with the inventory, money and progress of before; Restore Original Outfit after a load (D7) |
| Character (lead) swap | Switch Lucia to Jason in the game: the toggles' effects follow? Restore Original Outfit on the other lead (D7) |
| Pending action and a load | Deposit or spawn, then at once a loading screen: the action ends (`APPLIED` or `FAILED`), and a second deposit is not refused for ever (D18) |
| Menu open across a load | Keep the menu open through a loading screen and through death |
| Restart of Chocolate | Story Lead Swap stays as it was set (kept on disk); the toggles start off |

### Overhead

Measure what the menu costs, with `tools\dev\dev.ps1` as in
[local profiling](perf/local-profiling.md): the same build, save, place and route for every
state, base and head alternated, medians of at least 3 runs. Use `-Route` names of your own and
press Enter in the script's window once the state is set (no `-NoPrompt`, which would start the
capture before you open the menu or turn effects on).

| State | How | Label |
|---|---|---|
| A. Engine off | `-Env @{ LARP_NO_MENU_ENGINE = '1' }`, open and close the menu once (the switch for the engine; the menu's input reading has no switch) | `menu-off` |
| B. Engine never started | no variable, never open the menu | `menu-unopened` |
| C. Engine on, menu closed | open the menu once (engine started, `Attached` in the log), close it | `menu-closed` |
| D. Menu open | the menu open on the Main Menu for the whole capture | `menu-open` |
| E. Effects on, menu closed | God Mode, Unlimited Ammo, Rainbow Cars, Traffic Randomizer, Freeze Clock on, menu closed | `menu-effects` |
| F. Played as another, menu closed | Play As a civilian (the menu reads the game 10 times a second while swapped, D9) | `menu-swapped` |

```powershell
.\tools\dev\dev.ps1 run -Exe $Exe -GameExe $Game -Console series-x -Label menu-off -Env @{ LARP_NO_MENU_ENGINE = '1' } -Route menu-walk -Seconds 90 -PresentMon C:\Tools\PresentMon-2.3.0-x64.exe
.\tools\dev\dev.ps1 run -Exe $Exe -GameExe $Game -Console series-x -Label menu-closed -Route menu-walk -Seconds 90 -PresentMon C:\Tools\PresentMon-2.3.0-x64.exe
# ... one run per state, three rounds each, alternating the states ...
.\tools\dev\dev.ps1 compare -RunDirs .\tools\dev\results\runs\*-menu-off-*, .\tools\dev\results\runs\*-menu-closed-*, .\tools\dev\results\runs\*-menu-open-*, .\tools\dev\results\runs\*-menu-effects-*, .\tools\dev\results\runs\*-menu-swapped-*
```

Report from `compare.md`: frame time median and p99, CPU %, working set and private bytes, per
state against A. Also report the first opening's stall (D20): time from the key press to the
panel shown, from a capture or by eye. A Tracy build (`dev.ps1 build -Tracy`) shows the
`gameinput: poll` thread, where the menu runs.

Also unknown until then: the panel's look in the game (it is blended over the picture where the
overlay's blend pass is available, and drawn opaque where it is not), and the open key and pad
shortcut against the game's own bindings: Menu + Y (Options + Triangle) replaced View + RS at a
player's request, View + RS being hard to find on a DualSense. Neither was run against the game's
on-foot and vehicle layouts; `docs/controls-and-input.md` has Menu as Pause and Y as Interact /
Enter or Exit Vehicle, each of which reaches the game 0.06 s late when pressed alone.
