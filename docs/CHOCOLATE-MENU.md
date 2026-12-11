# Chocolate Menu

Chocolate Menu is the trainer built into Chocolate for **single-player story mode**: a narrow,
square, see-through cocoa panel in the upper right of the screen. It is closed until you open
it. There is nothing to install beside Chocolate: no trainer DLL, no cheat file, no addresses to
find.

From the top: a short flat header (**CHOCOLATE MENU** and a small chocolate bar) over a thin
amber rule; the page's name, with the buttons of the device in hand at its right; one list of
single-line rows, the label at the left and its value, on/off dot or submenu chevron (`>`, only
on rows that open a page) in one column at the right, with one full-width cyan bar and dark text
on the selected row; one line of help or the last action's result; and a slim footer:
`OFFLINE • STORY MODE`, the last action's state, and the selection's count (`03/17`).

At 1920 x 1080 the panel is 425 pixels wide, 15 from the side and 115 from the top, and a row is
24 pixels high. A page shows up to 18 rows at once; a longer one moves a row at a time, keeping
the selected row (and two rows past it) in view. The panel never changes size for a result or a
help text: text that does not fit its line is cut with `…`.

**Your own header:** save a PNG as `chocolate-menu-banner.png` beside `settings.ini` (the
`data\7952987A\` folder; `%LOCALAPPDATA%\chocolate\data\7952987A\` when started from
AmericasLauncher) and start the game. It takes the header's place and is stretched to it, so draw
it at the header's shape: 425 x 62 pixels, or a multiple (850 x 124). 8 bits a channel (what image editors write), not
interlaced; transparency is kept. The log says if it could not be read, and Chocolate's header
is shown instead.

![Chocolate Menu's first page](images/chocolate-menu/home.png)

**Offline only.** The menu has nothing for online play: no online money, RP or unlocks, and
nothing that talks to a network or reaches other players. Chocolate answers the game as a console
that is offline, always.

## Opening it

| | Keyboard | Xbox pad | PlayStation pad |
|---|---|---|---|
| Open / close | **F11** | **View + RS** (pressed together) | **Create + R3** |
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
menu. The default is **View + RS** (Create + R3). It is not the two stick clicks: the game has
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
engine's switch or the clock and does not read the game to see that it took. Rows the menu
cannot read back at all (Heal, Repair, weapons, weather and the like) stay at
`queued for the game`, never "done": look at the game. Each outcome is written once to
`play.log`, as a `menu` line: `<WORD> <row>: <what was said>`. Menu rows, favorites and the first page all
go through this one checked path; there are no other shortcuts.

Rows whose binding was not found in the running game build (Play As, Remove All Clothing, Slow
Motion) are left out of the menu, not shown greyed.

## Pages

| Page | What is on it |
|---|---|
| **Player & Movement** | God Mode, Unlimited Stamina, Clear Wanted Level, Never Wanted, Wanted Level, Heal, Refill Stamina & Cores, Clear Bounty & Heat, Max All Stats, Clean Player, Super Jump, Fast Run, Fast Swim, No Ragdoll, Seatbelt, Invisible, Ignored by Everyone, Never Drown |
| **Money & Banking** | the BuckMe bank and pocket cash balances, the amount (presets, or Custom Amount typed in), Deposit to BuckMe Bank, Add to Pocket Cash, Unlock Cash Caps |
| **Wardrobe** | Next Outfit, Browse Outfits (those of the playing character's rig; Outfits Of shows another's), **Restore Original Outfit** (the outfit worn before this menu first changed anything), Save Current Look and Saved Looks (kept on disk), Random Outfit, the clothing slots, **Remove Item** (hat, glasses, mask, jacket, top, bottoms, footwear, bag, watch, gloves, dress), **Remove All Clothing** (outer clothing off; the model's base body layers stay), Clean Clothes |
| **Vehicles** | Spawn Vehicle (Search by name or model, classes, every vehicle the game lists), Spawn & Enter, Duplicate & Enter, **Save This Build** and **Saved Builds** (model, with the paint and Max Upgrades set from this menu; Left twice deletes one), Repair, Paint, Max Upgrades, Vehicle God Mode, Auto Repair, Infinite Fuel, Refill Fuel, Wash, Flip Upright, Rainbow Paint, Into Nearest Vehicle, Delete This Vehicle |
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
mode, in the world, title line showing a green `LIVE`):

1. **Dog and back.** Play As > Play as a Dog. The footer should go `QUEUED` then `APPLIED`, and
   you are a dog: walk, sprint, jump, turn the camera. Weapons, Wardrobe and Vehicles rows say
   they wait. Restore Original Character: you are yourself again, with your outfit, weapons and
   money as before.
2. **A named character.** Play As > Search, type `cal`, Enter on the result, Play As Cal:
   `APPLIED`, and you control Cal. Swap to another, then Restore: the first character is back.
3. **Weapon and ammo.** Weapons & Ammo > Search, give a pistol; Ammo Amount 250, Add Ammo: the
   weapon is in the wheel with the ammo added.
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
    - View alone opens the map and R3 alone looks behind, as before.
    - View + RS opens the menu on foot and while driving; no map, no look behind.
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
17. **A community pack** (`docs/packs/sample/nova-flare`, imported from the menu): the checks
    listed at the end of `docs/packs/README.md`.

Also unknown until then: the panel's look in the game (it is blended over the picture where the
overlay's blend pass is available, and drawn opaque where it is not), and the open key and pad
shortcut against the game's own bindings: View + RS was chosen from the controls table in
`docs/controls-and-input.md` (View is the map, R3 looks behind, LS + RS is Focus), not from a
run of the game's on-foot and vehicle layouts.
