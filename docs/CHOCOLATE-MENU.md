# Chocolate Menu

Chocolate Menu is the trainer built into Chocolate for **single-player story mode**: a compact,
see-through panel at the side of the screen, under a banner picture (Chocolate's own melting
chocolate bar, or yours). It is closed until you open it. There is nothing to install beside
Chocolate: no trainer DLL, no cheat file, no addresses to find.

**Your own banner:** save a PNG as `chocolate-menu-banner.png` beside `settings.ini` (the
`data\7952987A\` folder; `%LOCALAPPDATA%\chocolate\data\7952987A\` when started from
AmericasLauncher) and start the game. It is drawn across the menu's width at its own shape,
between one and six rows high: about 552 x 120 pixels fits best. 8 bits a channel (what image
editors write), not interlaced; transparency is kept. Your picture is shown alone, so put the
name you want on it. The log says if it could not be read, and Chocolate's is shown instead.

![Chocolate Menu's first page](images/chocolate-menu/home.png)

**Offline only.** The menu has nothing for online play: no online money, RP or unlocks, and
nothing that talks to a network or reaches other players. Chocolate answers the game as a console
that is offline, always.

## Opening it

| | Keyboard | Pad |
|---|---|---|
| Open / close | **F11** | **RB + d-pad left** (held together) |
| Move | Up / Down, or number pad 8 / 2 | d-pad or left stick |
| Change a value | Left / Right, or number pad 4 / 6 | d-pad left / right |
| Select | Enter, or number pad 5 | A |
| Back (closes on the first page) | Esc, Backspace, or number pad 0 | B |
| Page up / down a list | Page Up / Page Down | LB / RB |
| Mark or unmark a favorite | Tab | Y |
| Type an amount or a search | letters and digits, Backspace erases, Enter sets, Esc cancels | |

The key and the pad combination can be changed on the **Settings** page: F11, F12, F6 to F1,
Insert, Home, End or Delete, and RB + Left, LB + RB + Down, View + RS, View + LB, or none.
F7 to F10 are never offered: the layer uses them (F9 the performance panel, F10 the settings
menu, F7/F8 in diagnostics builds). The menu's key is never passed to the game. The pad
combination is: the game sees those buttons pressed for the moment it takes to open.

While the menu is open the game gets no keyboard or pad input. F10's settings menu can be opened
over it and takes the input while it is open.

The panel is drawn at a size that follows the picture's height (and the display's scaling where
that asks for more), so its rows take the same share of the screen at 1080p, 1440p, 4K and on an
ultrawide display. It stands at the right or the left side (Settings > Menu Side).

| 1080p | 4K | Ultrawide |
|---|---|---|
| ![1080p](images/chocolate-menu/home-1080p.png) | ![4K](images/chocolate-menu/home-4k.png) | ![Ultrawide](images/chocolate-menu/home-ultrawide.png) |

## The first page

Five actions, each done with one press of Enter (or A), then the pages.

| Row | Enter | Left / Right | What the menu reads back before it says "confirmed" |
|---|---|---|---|
| **Add to BuckMe Bank** | credits the amount to the playing character's story-mode BuckMe bank balance | the amount: $1,000 to $10,000,000 (Money & Banking has a custom amount) | the bank balance before and after: `BuckMe +$100,000 confirmed: $248,500 to $348,500; pocket cash unchanged.` Pocket cash is a separate row on Money & Banking. |
| **Change Outfit** | wears the next outfit of the playing character | the outfit before / after | the outfit the game says is worn. An outfit the game will not put on is reported, and the one worn is named. |
| **Spawn Vehicle** | spawns the chosen vehicle on clear ground beside you and, with Enter After Spawning on, seats you in it | the vehicle, among your favorites (or all of them) | that the game made the vehicle (a new vehicle it reports); you are seated only after that. |
| **Duplicate Current Vehicle** | spawns a second vehicle of the model you are in, clear of the first | | that the game made it. Paint and Max Upgrades are put on the copy **when they were set from this menu**; the menu has no verified way to read paint or upgrades put on elsewhere, and says so. On foot it says there is no vehicle. |
| **Clear Wanted Level** | sets the wanted level to zero | | the wanted level itself, read after the change. |

**Never Wanted** is a separate switch (Player page): it keeps the level at zero until you turn it
off. **All Toggles Off** on the first page turns every switch off at once and puts the game
speed back to 1x.

| | |
|---|---|
| ![A deposit confirmed](images/chocolate-menu/deposit.png) | ![Before the game is ready](images/chocolate-menu/standby.png) |

### When an action is refused

Every change goes to the game's own thread through the engine's queue, and only in a session the
menu has checked:

- the engine found **verified bindings for this game build** (1.0.2.1). On another build nothing
  is guessed: rows are grey and say `Unavailable: no verified bindings for this game build`;
- the player is **in the world and the game is running**: while it loads, or is paused, a row
  says `Not now: the game is loading or paused`;
- the thing acted on is there: no vehicle, no outfit list, or a vehicle that never appeared, is
  said in words.

Green text is a change the game's own state confirmed. Gold is an action still waiting for the
game. Red is one the game did not carry out. Amber is one that was not tried. Rows that the menu
cannot read back (Heal, Repair, weapons, weather and the like) say `sent to the game`, not
"done": look at the game.

## Pages

| Page | What is on it |
|---|---|
| **Player** | God Mode, Infinite Stamina, Clear Wanted Level, Never Wanted, Wanted Level, Heal, Refill Stamina & Cores, Clear Bounty & Heat, Max All Stats, Clean Up, Super Jump / Run / Swim, No Ragdoll, Seatbelt, Invisible, Ignored by Everyone, Never Drown, and Character (swap between the leads and other characters) |
| **Money & Banking** | the BuckMe bank and pocket cash balances, the amount (presets, or Custom Amount typed in), Deposit to BuckMe Bank, Add to Pocket Cash, Unlock Cash Caps |
| **Wardrobe** | Next Outfit, Browse Outfits (those of the playing character; Outfits Of shows another's), Restore Original, Save Current Look and Saved Looks (kept on disk), Random Outfit, the six clothing slots, Clean Clothes |
| **Vehicles** | Spawn Vehicle (Search by name or model, classes, every vehicle the game lists), Duplicate Current Vehicle, Enter After Spawning, Repair, Paint, Max Upgrades, Vehicle God Mode, Auto Repair, Infinite Fuel, Refill Fuel, Wash, Flip Upright, Rainbow Paint, Into Nearest Vehicle, Delete This Vehicle |
| **Weapons** | Give Weapon (by kind), Refill Ammo, Infinite Ammo, No Reload, One-Hit Kill, Explosive and Fire Ammo, Explosive Melee, No Weapon Wear, Remove All Weapons |
| **Teleport** | To Map Waypoint, named places by area, Save This Place |
| **World & Weather** | Hour, Freeze Clock, Weather, Next Weather, Lock Weather, Gravity, Traffic, Pedestrians |
| **Favorites** | the vehicles, outfits, weapons, places and switches you marked with Tab or Y, each used with Enter |
| **Settings** | Open Key, Pad Combination, Menu Side, Frame-rate cap, Upscaler, Performance Panel, Game Speed, Keep Game Speed at Start, Mods, Runtimes, Engine Status |

| | |
|---|---|
| ![Player](images/chocolate-menu/player.png) | ![Money & Banking](images/chocolate-menu/money.png) |
| ![Wardrobe](images/chocolate-menu/wardrobe.png) | ![Vehicles](images/chocolate-menu/vehicles.png) |
| ![Spawn Vehicle](images/chocolate-menu/spawn.png) | |

The pictures are drawn by the menu's own code over an abstract background (no game picture),
with example values: `tools/menu-preview`.

**Engine Status** (Settings) lists what the engine found in the game and each first-page
action's binding, for a report when something says unavailable.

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
pad_combo = "RB + Left"   # RB + Left, LB + RB + Down, View + RS, View + LB, none
side = "right"            # or "left"
keep_game_speed = false
game_speed = 1
deposit = 100000          # what Add to BuckMe Bank credits
enter_after_spawn = true
spawn_vehicle = "vehicle:1A2B3C4D5E6F7A8B:Name"   # the first page's vehicle
favorites = ["vehicle:1A2B3C4D5E6F7A8B:Name"]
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
and the drawing at each scale. **Nothing on this page has been run in GTA VI yet**; every live
action is unverified until this checklist is done on a PC with the game (build 1.0.2.1, story
mode, in the world, title line showing a green `LIVE`):

1. **BuckMe deposit.** Note the bank balance in the game's bank screen. F11, Enter on Add to
   BuckMe Bank. The menu should say `confirmed` with before and after; the bank screen should
   show the same new balance, and pocket cash unchanged.
2. **Outfit.** Enter on Change Outfit: the character changes at once and the menu names the
   outfit. Wardrobe > Restore Original: the first outfit is back.
3. **Spawn & enter.** Enter on Spawn Vehicle: the vehicle appears beside you on clear ground and
   you are in the driver's seat, with `confirmed` in the menu.
4. **Duplicate.** In a car, Vehicles > Paint (pick one) and Max Upgrades, then Duplicate Current
   Vehicle: a second car of the same model, paint and upgrades appears clear of the first.
5. **Wanted.** Get two stars, Enter on Clear Wanted Level: the stars go and the menu says
   `confirmed`. Never Wanted on: no stars return; off: they can again.
6. **Save and reload.** Save the game, load that save: the deposit is still in the bank, and
   nothing else about the save is changed.
7. **Refusals.** Open the menu during a loading screen: rows are grey and say `Not now`.

Also unknown until then: the panel's look in the game (it is blended over the picture where the
overlay's blend pass is available, and drawn opaque where it is not), and the open key and pad
combination against the game's own bindings.
