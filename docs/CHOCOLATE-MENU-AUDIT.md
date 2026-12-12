# Chocolate Menu audit: engine start, features, defects

An audit of Chocolate Menu (`crates/larp-hle/src/trainer.rs`, `crates/larp-hle/src/trainer/`)
and the parts of the vendored trainer engine it drives (`third_party/m0-trainer-engine`), read
on `main` at `6417f7b1`. It is a reading of the code, with no game: **nothing here was run in
the game**, and every "Runtime" cell says `not run`. No log or issue in the repository records a
run of the menu in the game (`CHANGELOG.md` says so for each release; `docs/CHOCOLATE-MENU.md`
"Tested, and not"). The runtime checklist is in `docs/CHOCOLATE-MENU.md`.

Line numbers are of `main` at `6417f7b1`. Paths without a folder are under
`crates/larp-hle/src/trainer/`; `hook.rs`, `lib.rs`, `protag_swap.rs` are under
`third_party/m0-trainer-engine/src/`. Fixes are not part of this audit: each defect below is
meant for its own focused PR.

## 1. From process start to "Engine Status"

### 1.1 The order of events

| # | When | Where (thread) | What happens | What can stop it |
|---|---|---|---|---|
| 1 | Start, before the title runs | `apps/chocolate/src/run.rs:275-277` → `trainer.rs:113-139` (main thread) | `trainer::load(dir)`: reads `chocolate-menu.toml` (a file that does not parse is moved to `.bad`), sets the saved game speed if *Keep Game Speed at Start*, reads the banner PNG, lists the packs folder. Prints `menu           Chocolate Menu 0.6: F11 opens it …` and `menu           community packs: …`. **The engine is not started.** | No folder for the menu's files: the menu works, nothing is saved. |
| 2 | Every 8 ms, for the whole run | `modules/gameinput.rs:1056-1063, 1090-1121` (`gameinput: poll` thread) → `trainer::input` (`menu.rs:271-406`) under the menu's one lock (`trainer.rs:64-68`) | The open key and pad shortcut are read; while closed, pending actions are polled (every 100 ms when there are any) and a pack's abilities read their keys. | The settings menu (F10) is asked first and takes every input while it is open (`gameinput.rs:1115-1117`). |
| 3 | The menu's **first** opening | `menu.rs:336-345` → `engine::start` (`engine.rs:549-570`), on the input thread, under the lock | Unless `LARP_NO_MENU_ENGINE` is on (`engine.rs:536-539`, `larp_core::switch::on`): makes `<data>\menu-engine\`, writes `rvas.json` (51 KB) and `names.json` (2 MB) when they differ, registers the log callback (`menu engine    [M0 Mod Menu] [Trainer] …`), calls `eng::init` and prints `menu           live engine started (files in …)`. The result is kept in a `OnceLock` for the run. | A missing folder or a failed write: `Session::NotStarted(why)` for the rest of the run (no retry, D21). |
| 4 | Inside `eng::init` | `lib.rs:557-580` (input thread) | Sets the engine's folder, `protag_swap::init` (reads `protagonist-swap.ini`, which persists Story Lead Swap choices), loads the trainer preset slot, parses `names.json` and `rvas.json`, sets the note `Ready (N RVAs) — scanning game`, starts the thread `m0-trainer-attach`. | `rvas.json` not loaded: note `rvas.json not found …`, never attaches. Thread spawn failure is ignored (`let _ =`): never attaches, note unchanged (silent). |
| 5 | Every 1.2 s until attached | `lib.rs:639-680` → `try_attach_once` `lib.rs:582-637` (`m0-trainer-attach` thread) | **Build identification**: `auto_detect_title_image_base` (`lib.rs:1135-1245`) tries the exe, then every module (names with `-image-`, Chocolate's `larp-image-<hash>.dll` first), then `0x140000000`, then a walk of the whole address space (up to 524 288 regions). A base matches when `verify_title_image_base` (`lib.rs:1026-1035`) finds the 5-byte `CALL rel32` at `main_tick_callsite` pointing at `main_tick_orig_target`, or, when another mod patched that call, at least 2 of 5 secondary call signatures. **There is no version string or file hash check: "build 1.0.2.1" means "these call bytes are where the table says".** | No match: a module that looks like the title but fails gives the note `Build mismatch: <module> @ 0x… (k/5 sigs, +0x…=[bytes]) — needs <title> 1.0.2.1` (`lib.rs:1248-1281`); none at all leaves `Ready (N RVAs) — scanning game`. The scan repeats every 1.2 s for the rest of the run (D25). |
| 6 | Once a base matches | `hook::install` `hook.rs:5703-5780` (attach thread) | **Game-thread hook**: the `CALL` at `main_tick_callsite` is rewritten to `menyoo_main_tick_trampoline` (`hook.rs:7520`). Mode `direct`; `chained` when another mod already redirected the call; `fallback tick` when the call was inline-detoured and the pause-safe tick's call is used instead. A second hook on `pause_safe_tick_callsite` is installed unless that is the host. The note becomes `Attached @ 0x…` (with the mode). | `Offline preview mode …`, `main_tick_callsite / main_tick_orig_target missing …`, `Callsite page unreadable`, `Callsite byte is not CALL rel32 (0xE8) — build mismatch`, `Callsite target does not match rvas.json — aborted for safety`: note `Hook pending @ 0x…: <reason>`, retried every 1.2 s. |
| 7 | 1.5 s after attaching | `lib.rs:665-673`, `refresh_catalogs_internal` `lib.rs:682-722` (attach thread) | `protag_swap::try_install`; **catalogs** scanned from the game's memory: vehicles, weapons, weathers, peds (actors). Named places come from `names.json`, not the game. | A list that comes back empty is not stored; vehicles/weapons are scanned again every 4 s while either is empty; **peds are never scanned again** (D6). Outfits are not a stored catalog: they are recomputed on every call (`lib.rs:345-387`). |
| 8 | Every game frame that is not paused | `menyoo_main_tick_trampoline` `hook.rs:7520-7810` (**the game's main thread**) | Counts ticks; after tick 90, every 30 ticks, checks the local player's ped is live in the ped pool and sets `LIVE_PLAYER_READY` (`hook.rs:9446-9451`; it is reset only by `uninstall`, `hook.rs:7251`). Takes the **whole command queue** each tick (`hook.rs:7564-7574`), coalescing repeated outfit, clock, weather, density, time-scale, gravity, paint and staged-character commands to the newest (`hook.rs:2203-2224`), runs them (`hook.rs:7804`), then the loop flags (`PER_TICK_MASK`, `PERIODIC_MASK` every 15 ticks, `hook.rs:7576-7704`). | The main tick does not run while the game is paused; the pause-safe tick drains only four mission/map commands (`hook.rs:6116-6131`); the rest wait in the queue. |
| 9 | Whenever the menu reads the game | `engine::Real::facts` `engine.rs:613-688` (input thread) | Builds `Facts` (1.4). When the session is ready it **asks the game thread** for `ProbeRefreshDiag` and `RefreshCashBalances` once a second (`engine.rs:646-652`). | |
| 10 | Settings > Engine Status | `engine.rs:1570-1595`, `menu.rs:605` | Rows from `eng::status()` and the `Facts` (1.5). | |

**Command queue** (`hook.rs:3418, 5375-5385`): a `Mutex<VecDeque<MainThreadCmd>>`. `enqueue`
returns `false` only when the hook is not installed. **At 512 queued commands it drops the new
one and still returns `true`** (D4): Chocolate's "the game's queue is full" messages
(`engine.rs:1662`, `actions.rs:261, 530, 637`) can never appear, and the tests' `full` stand-in
(`actions.rs:700, 766, 841`) models a case the engine does not have. Nothing in Chocolate runs
on the game thread itself: every change is a queued command or a flag the engine's tick reads.

### 1.2 Bindings

The menu reads the address table itself, by key (`offset`, `engine.rs:580-585`): a row is left
out when a key it needs is `0` or absent (`bound`, `engine.rs:790-792`).

| Row(s) | Keys | In the 1.0.2.1 table |
|---|---|---|
| Play As row and page, Spawn Nearby | `create_ped_direct`, `ped_params_ctor`, `add_ped_to_world`, `request_model_by_id` (`engine.rs:795-800`) | yes (the Home row is listed in `the_first_page_has_the_six_actions_then_the_pages`, which reads the real table) |
| Remove All Clothing | `strip_base_outfit_hash` (`engine.rs:1104`) | yes (`engine_status_says_exactly_why_a_wardrobe_row_is_or_is_not_there`) |
| Slow Motion | `fw_timer_time_scale` (`engine.rs:1403`) | yes (`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it`) |
| The menu's own reads: model, wanted level, cash slots | `entity_model_info_off`, `model_info_hash64_off`, `wanted_level_off`, `cash_*` | yes (`the_tables_the_engine_reads_have_the_addresses_the_menu_reads_by`) |

So with this table no row is left out. Every other action relies on the engine's own checks of
the table, which the menu does not see.

### 1.3 Ways the engine is off or unavailable

| Cause | What the menu shows | Silent? |
|---|---|---|
| `LARP_NO_MENU_ENGINE` on (any value `larp_core::switch::on` reads as on) | `Session::Off`: every game row `Unavailable: the menu's engine is switched off (LARP_NO_MENU_ENGINE=1).`; footer `ENGINE OFF`. The pages are still listed (not "left out" as `docs/environment-variables.md:141` says). | No |
| The menu was never opened | The engine is not started at all; nothing hooks the game. | By design |
| Folder or file write failed at first opening | `NotStarted("<dir> not made (…)")` / `("<path> not written (…)")` for the run. | No, but no retry (D21) |
| No folder for the menu's files | `NotStarted("no folder for the menu's files")` | No |
| `rvas.json` not loaded | `Searching("rvas.json not found in M0ModMenu\trainer\")`; footer `NO BINDINGS` | No |
| Another build | `Searching("Build mismatch: …")` | No; the scan keeps running (D25) |
| Title image not found at all | `Searching("Ready (N RVAs) — scanning game")` | **Yes**: reads as "still looking" forever |
| Attach thread failed to start (`lib.rs:574-577`) | Same as above | **Yes** |
| Hook install refused | `Searching("Hook pending @ 0x…: <reason>")` | No |
| Attached, tick never moves (hook host never called, or `fallback tick` mode) | `Session::Loading`: `standby` / `Not now: the game is loading or paused.` | **Yes**: indistinguishable from a loading screen |
| Attached, `LIVE_PLAYER_READY` never set (player ped not found in the pool) | `standby` | **Yes** |
| Player ped pointer `≤ 0x10000` in the engine's telemetry | `standby` | **Yes** |
| A panic in the menu or engine code on the input thread | The `gameinput: poll` thread runs `hub.poll()` in a plain loop (`gameinput.rs:1058-1062`) with no `catch_unwind`: a panic ends that thread, so all pad and keyboard input to the game stops. The menu's locks recover from poisoning (`unwrap_or_else(into_inner)`). | **Yes** |
| A panic on the attach thread | Never attaches; note frozen | **Yes** |

"Ready" needs all of: engine started, hook installed, the tick count moved in the last 2 s
(`engine.rs:604-646`), `LIVE_PLAYER_READY`, and a player ped pointer. Nothing checks that the
session is story mode: Chocolate is offline, so there is no other mode to tell apart, and the
Engine Status text "Story mode, in the world" (`engine.rs:1574`) is an assumption. Because
`LIVE_PLAYER_READY` is never cleared after it is first set, a loading screen is seen as "not
ready" only through the tick standing still; if the main tick keeps running during a load (not
known), actions would be accepted there.

### 1.4 What the menu reads (`Facts`, `engine.rs:613-688`)

| Fact | Source | Read on |
|---|---|---|
| `session` | `started()`, `eng::status().attached`, tick movement, `hook::live_player_ready()`, `world.ped_ptr` | input thread |
| `ticks` | `hook::tick_count()` | atomic |
| `bank`, `pocket` | `hook::live_diag_snapshot()` `cash_wallet` / `cash_pocket`, refreshed by `RefreshCashBalances` on the game thread | game thread, then atomics |
| `wanted` | `safe_read::<i32>(wanted_comp + wanted_level_off)`, 0..=6 | input thread, checked read |
| `vehicle`, `vehicle_model` | engine telemetry `current_veh_ptr`; model read through `entity_model_info_off` / `model_info_hash64_off` | input thread |
| `spawned`, `spawns`, `spawn_pending` | engine counters | atomics |
| `outfit` | `hook::active_outfit_handle()`: set by `ProbeRefreshDiag`'s read of the active outfit (`hook.rs:13312-13324`) and by the outfit apply itself (`hook.rs:23338-23345`) | game thread |
| `lead` | the player's model compared with the engine's default Lucia/Jason models | input thread |
| `model`, `original`, `animal` | ped model read; `hook::orig_player_skin_hash64()`; `hook::is_animal_player()` | mixed |
| `actors`, `props` | engine spawn counters | atomics |
| `dead` | cached health `≤ 0.5` (refreshed on the game thread 4×/s with the menu open, 1×/s closed, `hook.rs:9450-9459`) | atomics |

### 1.5 Every status string

**Settings > Engine Status** row value (`menu.rs:605`): `live`, `engine off`, `not started`,
`no bindings`, `standby` (`actions.rs:49-57`, lower-cased).

**Footer** when no action was pressed (`menu.rs:828-841`): nothing when ready; else
`ENGINE OFF`, `NOT STARTED`, `NO BINDINGS`, `STANDBY`. After a press: `QUEUED` (Working),
`APPLIED` (Confirmed), `UNAVAILABLE`, `FAILED`.

**Refusal text** (`Session::why_not`, `actions.rs:35-46`):

| Session | Text |
|---|---|
| Off | `Unavailable: the menu's engine is switched off (LARP_NO_MENU_ENGINE=1).` |
| NotStarted(e) | `Unavailable: the menu's engine did not start (<e>).` — before the first opening `<e>` is `it starts when the menu first opens` |
| Searching(note) | `Unavailable: no verified bindings for this game build (<note>).` (`looking for the game` when the note is empty) |
| Loading | `Not now: the game is loading or paused. Try again in the world.` |

**Engine Status page rows** (`engine.rs:1573-1594`): Session (word; about = the refusal text,
or "Story mode, in the world: the engine is attached to game build 1.0.2.1 and its main tick
runs."), Network `offline`, Addresses (filled table entries), Game Image (`not found` or the
base), Ticks, Vehicles, Weapons, Actors (catalog sizes), Play As `bound`/`unbound`, Packs,
Places, Toggles On, and two rows from `row_state` (`engine.rs:1602-1618`):

| `row_state` value | When | About |
|---|---|---|
| `engine off` | `Session::Off` | switched off (LARP_NO_MENU_ENGINE=1) |
| `not started` | `NotStarted` | the reason |
| `unbound` | a key missing (Remove All Clothing only) | `Left out of Wardrobe: the address table for game build 1.0.2.1 has no <key>.` |
| `no game build` | `Searching` | the engine's note |
| `standby` | `Loading` | loading or paused |
| `ready` | `Ready` | bound, attached, ticking |

`docs/CHOCOLATE-MENU.md` also lists "the session is not offline story mode" and "you play as an
animal" as reasons this row can give; `row_state` has neither (D23).

### 1.6 `experimental/vodka-next`

Its trainer glue (`engine.rs`, `actions.rs`, `menu.rs`, `packs.rs`, `trainer.rs`) differs from
`main` only in paths and folder names (`third-party/` for the engine, `chocolate-next` folders,
messages); the vendored engine's `lib.rs` and `hook.rs` are byte-identical. So startup, the
first-open engine start, build identification, the command queue, session detection and every
defect below that is in the glue or the engine apply there too. What differs (`CANDIDATE.md`):

- **Input**: VODKA joins the host's pads into one pad in slot 0 before the menus; one flag
  (`mnk::MENU_OPEN`) means "a layer menu has the input" for VODKA's mouse, cursor, map mouse,
  native actions and touchpad. `eng::sync_gamepad` is not called there either (D1).
- **Overlay**: the side panel is drawn opaque (no blend pass), on both present paths.
- **Hooks**: the engine's 119 hook addresses overlap VODKA's at one (`+0x2370f50`, weather);
  different bytes, as with Chocolate's own weather hook.
- **Packs** live in `%LOCALAPPDATA%\chocolate-next\packs`; the Mods page names VODKA's folders.

## 2. Feature matrix

Every row the menu shows, page by page. Legend:

- **Needs**: `R` the session is Ready (1.3); `H` refused while you play as an animal
  (`engine.rs:1714-1733`); `V` the menu checks you are in a vehicle; `F` the menu checks you
  are on foot; `—` no game needed. Rows without `V` that act on a vehicle leave it to the engine.
- **Result shown**: `Q` QUEUED only ("queued for the game", never confirmed); `A✓ <what>`
  QUEUED then APPLIED from a read of the game's state; `A∅` APPLIED with **no** game read-back
  (an engine flag set, or the menu's own state or file); `U` UNAVAILABLE refusals; `F` can end
  FAILED.
- **Class**: `UT` implemented and unit-tested (the row's own dispatch is exercised against the
  stand-in game); `RU` implemented, runtime unverified, no unit test of this row's dispatch
  (refusal-only tests do not count); `IU` implemented but unavailable; `BL` blocked by
  unsupported functionality; `MI` missing. Every implemented row is also runtime unverified.
- **Runtime**: `not run` for every row (no game on the audit machine, no recorded run).

Test names are abbreviated by the file they are in: `e:` `engine.rs` tests, `a:` `actions.rs`,
`m:` `menu.rs`, `p:` `packs.rs`, `pr:` `prefs.rs`, `c:` `clock.rs`, `pd:` `pads.rs`,
`b:` `banner.rs`, `rt:` `rtpage.rs`, `t:` `trainer.rs`.

### 2.1 Opening, input, settings file

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| G1 | Open / close (F11 or Settings key) | `menu.rs:290-345` | — (first open starts the engine) | — | panel | closes on key, or Back on Home | edge-triggered | key list excludes F7-F10 | m:`moving_opening_and_going_back`, m:`keys_and_pads_map_to_the_same_actions`, pr:`no_key_the_layer_takes` | not run | UT |
| G2 | Pad shortcut (Menu + Y; View + RS before #30) | `menu.rs:291-312`, `pads.rs` | — | — | panel | — | once per press, 0.06 s window | pairs exclude View+Menu | pd:`the_two_in_either_order_fire_once_and_are_never_the_titles`, pd:`one_button_alone_keeps_its_own_use_held_or_tapped`, m:`the_pad_shortcut_opens_once_and_the_game_never_sees_its_two_buttons` | not run | UT |
| G3 | Game input held while open, released after | `menu.rs:362-384` | — | — | — | each control at rest until let go | — | — | m:`open_the_menu_has_the_whole_pad_and_closed_it_gives_back_what_is_let_go`, m:`keys_held_at_the_close_wait_and_a_pad_listed_twice_presses_once`, pd:`what_was_held_at_the_close_stays_at_rest_until_let_go` | not run | UT |
| G4 | Tab / Y: favorite | `menu.rs:654-664`, `engine.rs:2297-2307` | — | — | text | Tab again unmarks | — | at most 64 | m:`tab_marks_a_favorite_and_the_favorites_page_runs_it`, e:`favorites_are_marked_listed_and_run` | not run | UT |
| G5 | Typing an amount or a search | `menu.rs:492-518`, `engine.rs:2272-2294` | — | — | text | Esc keeps the old value | — | 24 chars; amount 1..=2 000 000 000 | m:`an_amount_and_a_search_are_typed` | not run | UT |
| G6 | `chocolate-menu.toml` written on close | `menu.rs:531-539`, `trainer.rs:208-226` | — | — | — | `.bad` kept for an unreadable file | — | parse drops bad entries | t:`prefs_save_and_load`, t:`a_settings_file_that_does_not_read_is_kept_aside`, m:`settings_and_favorites_are_written_when_a_page_closes`, pr:`round_trip`, pr:`mistakes_keep_defaults`, pr:`favorites_and_amounts_that_are_wrong_are_left_out` | not run | UT |
| G7 | Header banner PNG | `trainer.rs:120-127`, `banner.rs` | — | — | — | menu's own header when unreadable | — | 8-bit, not interlaced | b:`reads_rgb_rgba_and_palettes_with_filters`, b:`refuses_what_it_cannot_read`, b:`wide_pictures_are_narrowed` | not run | UT |

### 2.2 Home

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| H1 | Home › Add to BuckMe Bank (Enter) | `engine.rs:985-993, 1899-1905`; `actions.rs:266-281, 526-554` | `RefreshCashBalances`, then (2 ticks later, from the poll) `AddStoryCashAccount{account:1}` | R | `A✓` bank read rises by ≥ amount (a partial rise is also APPLIED, "took X of Y"); `F` after 900 ticks | no undo; **raises the game's cash caps for the run** (D5) | one deposit at a time (`busy`) | 1..=2e9 (engine caps at $500M, D24) | e:`one_press_deposits_and_the_balance_is_read_back`, a:`a_deposit_is_confirmed_by_the_balance_read_back`, a:`a_deposit_the_game_does_not_take_is_not_called_done`, m:`each_first_page_action_is_one_press_and_says_what_the_game_read_back` | not run | UT |
| H2 | Home › Add to BuckMe Bank (Left/Right) | `engine.rs:1824-1830` | — | — | amount | — | — | presets $1,000..$10,000,000 | e:`one_press_deposits_and_the_balance_is_read_back` | not run | UT |
| H3 | Home › Change Outfit | `engine.rs:994-999, 1907-1919`; `actions.rs:302-321, 567-578` | `ApplyPedOutfitHandle`, `ProbeRefreshDiag` | R H | `A✓` active outfit handle read back; `U` after 900 ticks | Restore Original Outfit (stale across leads, D7) | newest replaces the pending one; engine coalesces | handle ≠ 0 | e:`outfits_are_the_characters_and_step_with_one_press`, a:`an_outfit_is_worn_only_if_the_game_reads_it_back`, m:`each_first_page_action_is_one_press_and_says_what_the_game_read_back` | not run | UT |
| H4 | Home › Play As (opens) | `engine.rs:1014-1021` | — | — (listed only when bound) | page | — | — | — | e:`the_first_page_has_the_six_actions_then_the_pages` | not run | UT |
| H5 | Home › Spawn & Enter | `engine.rs:1000-1005, 1855-1869, 1936-1939`; `actions.rs:429-453, 593-646` | `SpawnVehicleHash64{keep_prev:false}`, then `WarpIntoLastSpawnedVehicle` | R H | `A✓` spawn count rose and the current vehicle is the spawned one; `F` | vehicle stays (Delete This Vehicle) | refused while a spawn is pending | model in catalog | e:`vehicles_are_searched_spawned_entered_and_duplicated`, a:`a_vehicle_is_entered_only_once_it_is_there`, m:`each_first_page_action_is_one_press_and_says_what_the_game_read_back` | not run | UT |
| H6 | Home › Duplicate & Enter | `engine.rs:1006-1011, 1944-1947`; `actions.rs:457-473` | `SpawnVehicleHash64{keep_prev:true}`, warp, menu-set paint/upgrades | R H V | `A✓` as H5 | — | as H5 | model listed | a:`a_duplicate_keeps_the_first_and_carries_what_the_menu_gave_it`, e:`vehicles_are_searched_spawned_entered_and_duplicated` | not run | UT |
| H7 | Home › Clear Wanted Level | `engine.rs:1012, 1948-1951`; `actions.rs:284-299, 555-566` | `ClearWantedIfActive`, `ProbeRefreshDiag` | R | `A✓` wanted level read 0; `F` | — | `busy` | — | a:`wanted_is_cleared_and_read_back`, e:`toggles_go_on_and_all_off_turns_them_off`, m:`each_first_page_action_is_one_press_and_says_what_the_game_read_back` | not run | UT |
| H8 | Home › the nine page rows | `engine.rs:1022-1025` | — | — | page | — | — | — | e:`the_first_page_has_the_six_actions_then_the_pages` | not run | UT |
| H9 | Home › All Toggles Off | `engine.rs:1026-1031, 1870-1877, 2311-2328`; `menu.rs:686-690` | every `TOGGLES` flag off with its off-command; `SetClockPaused(false)`; gravity, time scale, randomizer reset; pack powers stopped; game speed 1x | — | `A∅` | **misses Lock Weather** (D11), Story Lead Swap, densities, hour, wanted stepper; cash caps raised by a deposit (D5) | — | — | e:`toggles_go_on_and_all_off_turns_them_off`, m:`all_toggles_off_from_the_first_page`, e:`every_toggle_of_a_page_is_one_all_off_knows` | not run | UT |
| H10 | Home › Settings (opens) | `menu.rs:568` | — | — | page | — | — | — | m:`the_first_page_is_the_actions_the_pages_and_the_footer` | not run | UT |

### 2.3 Player & Movement

All toggles here are `Run::Toggle` (`engine.rs:1885-1898`): the engine flag is flipped, the
paired command (if any) is queued, and the row reports **APPLIED with no read-back** (D3). They
also flip on Left/Right and repeat while held (D14). Off clears the flag and queues the paired
off-command; whether the game state returns to normal is up to the engine.

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| P1 | Player › Heal | `engine.rs:1035` | `ReplenishAndRepair` | R | `Q` | — | — | — | e:`a_dog_and_back_and_what_waits_meanwhile` | not run | UT |
| P2 | Player › Refill Stamina & Cores | `engine.rs:1036` | `ReplenishAllCores` | R | `Q` | — | — | — | — | not run | RU |
| P3 | Player › God Mode | `engine.rs:1037` | `LOOP_PLAYER_GOD` + `SetPlayerGodMode(on)` | R | `A∅` | flag off + `SetPlayerGodMode(false)` | flips each press | — | e:`toggles_go_on_and_all_off_turns_them_off`, m:`all_toggles_off_from_the_first_page` | not run | UT |
| P4 | Player › Unlimited Stamina | `engine.rs:1038` | `LOOP_INF_STAMINA` | R | `A∅` | flag off | flips | — | — | not run | RU |
| P5 | Player › Clear Wanted Level | `engine.rs:1039` | as H7 | R | `A✓` | — | `busy` | — | (shared path) a:`wanted_is_cleared_and_read_back` | not run | UT |
| P6 | Player › Never Wanted | `engine.rs:1040, 1888-1896` | `LOOP_NEVER_WANTED`; on: `ClearWantedIfActive` | R | `A∅` | flag off | flips | — | e:`toggles_go_on_and_all_off_turns_them_off` | not run | UT |
| P7 | Player › Wanted Level (0..6) | `engine.rs:1041, 2240-2246` | `SetWantedLevel(n)`; n > 0 turns Never Wanted's flag off | R | `Q` | — | steps, wraps | 0..=6 | — | not run | RU |
| P8 | Player › Clear Bounty & Heat | `engine.rs:1042` | `ClearBountyAndHeat` | R | `Q` | — | — | — | — | not run | RU |
| P9 | Player › Super Jump | `engine.rs:1043` | `LOOP_SUPER_JUMP` | R | `A∅` | flag off; **also turned off by Moon Jump / Low Gravity** (D13) | flips | — | — | not run | RU |
| P10 | Player › Fast Run | `engine.rs:1044` | `LOOP_SUPER_RUN` | R | `A∅` | flag off | flips | — | e:`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it` (same flag as Super Speed) | not run | UT |
| P11 | Player › Fast Swim | `engine.rs:1045` | `LOOP_SUPER_SWIM` | R | `A∅` | flag off | flips | — | — | not run | RU |
| P12 | Player › No Ragdoll | `engine.rs:1046` | `LOOP_NO_RAGDOLL` + `SetPedNoRagdoll` | R | `A∅` | off-command | flips | — | — | not run | RU |
| P13 | Player › Seatbelt | `engine.rs:1047` | `LOOP_SEATBELT` + `SetSeatbelt` | R | `A∅` | off-command | flips | — | — | not run | RU |
| P14 | Player › Invisible | `engine.rs:1048` | `LOOP_INVISIBLE` + `SetPlayerInvisible` | R | `A∅` | off-command | flips | — | — | not run | RU |
| P15 | Player › Ignored by Everyone | `engine.rs:1049` | `LOOP_IGNORED_BY_ALL` + `SetIgnoredByAll` | R | `A∅` | off-command | flips | — | — | not run | RU |
| P16 | Player › Never Drown | `engine.rs:1050` | `LOOP_NEVER_DROWN` | R | `A∅` | flag off | flips | — | — | not run | RU |
| P17 | Player › Max All Stats | `engine.rs:1051` | `MaxAllPlayerStats` | R | `Q` | none (permanent in the save) | — | — | — | not run | RU |
| P18 | Player › Clean Player | `engine.rs:1052` | `CleanPedDamage` | R | `Q` | — | — | — | — | not run | RU |

### 2.4 Money & Banking

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| MB1 | Money › BuckMe Bank (info) | `engine.rs:1057` | — | R to show | read | — | — | — | e:`one_press_deposits_and_the_balance_is_read_back` | not run | UT |
| MB2 | Money › Pocket Cash (info) | `engine.rs:1058` | — | R to show | read | — | — | — | — | not run | RU |
| MB3 | Money › Amount | `engine.rs:1059, 1824-1829` | — | — | value | — | — | presets | e:`one_press_deposits_and_the_balance_is_read_back` | not run | UT |
| MB4 | Money › Custom Amount | `engine.rs:1060, 2274-2280` | — | — | value | — | — | 1..=2e9 | m:`an_amount_and_a_search_are_typed` | not run | UT |
| MB5 | Money › Deposit to BuckMe Bank | `engine.rs:1061` | as H1 | R | `A✓` | as H1 | `busy` | as H1 | m:`an_amount_and_a_search_are_typed` | not run | UT |
| MB6 | Money › Add to Pocket Cash | `engine.rs:1062, 1906` | `AddStoryCashAccount{account:0}` | R | `Q` (the pocket row shows the new balance) | no undo; raises cash caps (D5) | **no guard**: each press adds | as H1 | — | not run | RU |
| MB7 | Money › Unlock Cash Caps | `engine.rs:1063-1071` | `LOOP_EX_UNLOCK_CASH_CAPS` + `SetUnlockCashCaps(on)` | R | `A∅` | off restores the game's caps (`hook.rs:17272-17285`); **shows off while a deposit has raised them** (D5) | flips | — | — | not run | RU |

### 2.5 Wardrobe

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W1 | Wardrobe › Next Outfit | `engine.rs:1082` | as H3 | R H | `A✓` | Restore Original Outfit | newest wins | — | e:`outfits_are_the_characters_and_step_with_one_press` | not run | UT |
| W2 | Wardrobe › Browse Outfits › an outfit | `engine.rs:1083, 1115-1134, 1920-1923` | as H3 | R H | `A✓` | as W1 | newest wins | — | e:`outfits_are_the_characters_and_step_with_one_press` | not run | UT |
| W3 | Wardrobe › Outfits Of | `engine.rs:1084-1089, 1811-1816` | — | — | value | — | — | — | e:`outfits_are_the_characters_and_step_with_one_press` | not run | UT |
| W4 | Wardrobe › Restore Original Outfit | `engine.rs:1090, 1924-1927`; `actions.rs:324-335, 579-591` | `RestoreDefaultOutfit`, `ProbeRefreshDiag` | R H | `A✓` outfit read equals the one noted before the first change; `U` when none was noted; `F` | the original is noted once per run, never per lead or session (D7) | newest wins | — | e:`clothes_come_off_and_the_outfit_before_is_the_one_restored`, e:`engine_status_says_exactly_why_a_wardrobe_row_is_or_is_not_there` | not run | UT |
| W5 | Wardrobe › Save Current Look | `engine.rs:1091, 1928-1931`; `lib.rs:117-163` | — (writes `Outfits\Look_NN.json` on the input thread) | R H | `A∅` (file written) | — | each press a new file | **saves fat 0, muscle 0, height 120 cm** (D2) | — | not run | RU |
| W6 | Wardrobe › Saved Looks › a look | `engine.rs:1092, 1135-1141, 1932-1935`; `lib.rs:231-244` | `enqueue_custom_character` (outfit, items, **body**) | R H | `Q` | not noted as a change for Restore (D7) | — | — | — | not run | RU |
| W7 | Wardrobe › Random Outfit | `engine.rs:1093` | `RandomizePlayerWardrobe` | R H | `Q` | Restore works only if an earlier row noted the original (D7) | — | — | — | not run | RU |
| W8 | Wardrobe › Slot 1..6 | `engine.rs:1095-1097, 2259` | `SetPedWardrobeSlot{slot, delta}` | R H | `Q` | as W7 | steps | slot 0..5 | — | not run | RU |
| W9 | Wardrobe › Remove Item | `engine.rs:1098-1103, 1836-1839, 2154-2158` | `ClearWardrobeSlotGroup{group}` | R H | `Q` | Restore Original Outfit (noted first) | — | 11 pieces | e:`clothes_come_off_and_the_outfit_before_is_the_one_restored` | not run | UT |
| W10 | Wardrobe › Remove All Clothing | `engine.rs:1104-1111, 2159-2162` | `StripPlayerClothes` | R H, bound | `Q` | Restore Original Outfit | — | — | e:`engine_status_says_exactly_why_a_wardrobe_row_is_or_is_not_there`, e:`clothes_come_off_and_the_outfit_before_is_the_one_restored` | not run | UT |
| W11 | Wardrobe › Clean Clothes | `engine.rs:1112` | `CleanPedDamage` | R H | `Q` | — | — | — | — | not run | RU |

### 2.6 Vehicles

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| V1 | Vehicles › Spawn Vehicle › Search / Results / class › a vehicle | `engine.rs:1143, 1167-1207, 1940-1943` | as H5 (enter per *Enter After Spawning*) | R H | `A✓` | — | pending guard | model in catalog | e:`vehicles_are_searched_spawned_entered_and_duplicated`, m:`an_amount_and_a_search_are_typed` | not run | UT |
| V2 | Vehicles › Spawn & Enter | `engine.rs:1144` | as H5 | R H | `A✓` | — | pending guard | — | e:`vehicles_are_searched_spawned_entered_and_duplicated` | not run | UT |
| V3 | Vehicles › Duplicate & Enter | `engine.rs:1145-1150` | as H6 | R H V | `A✓` | — | pending guard | — | a:`a_duplicate_keeps_the_first_and_carries_what_the_menu_gave_it` | not run | UT |
| V4 | Vehicles › Save This Build | `engine.rs:1151, 2163-2179` | — (prefs) | R H V | `A∅` (menu file) | — | each press a new build | 24 builds; model listed | e:`a_build_is_saved_spawned_and_deleted_only_when_asked_twice` | not run | UT |
| V5 | Vehicles › Saved Builds › a build (Enter / Left twice) | `engine.rs:1152, 1376-1395, 1689-1699, 2180-2184`; `actions.rs:418-420, 598-608` | as H5, then paint and `MaxUpgradeVehicle` once seated | R H | `A✓` spawn and seat; paint/upgrades `Q` | Left twice deletes | pending guard | — | e:`a_build_is_saved_spawned_and_deleted_only_when_asked_twice`, a:`a_saved_build_is_given_its_paint_and_upgrades_once_the_player_is_in_it` | not run | UT |
| V6 | Vehicles › Enter After Spawning | `engine.rs:1153, 1851-1854` | — (pref) | — | dot | — | — | — | e:`vehicles_are_searched_spawned_entered_and_duplicated` | not run | UT |
| V7 | Vehicles › Repair | `engine.rs:1154` | `VehicleRepairSilent` | R H | `Q` | — | — | — | — | not run | RU |
| V8 | Vehicles › Paint | `engine.rs:1155, 1959-1969` | `SetVehicleCustomRgb` (Left/Right paint at once) | R H V | `Q` | no undo | engine coalesces | 10 colours | e:`vehicles_are_searched_spawned_entered_and_duplicated`, e:`a_build_is_saved_spawned_and_deleted_only_when_asked_twice` | not run | UT |
| V9 | Vehicles › Max Upgrades | `engine.rs:1156, 1952-1958` | `MaxUpgradeVehicle` | R H V | `Q` | no undo | — | — | e:`a_build_is_saved_spawned_and_deleted_only_when_asked_twice` | not run | UT |
| V10 | Vehicles › Vehicle God Mode | `engine.rs:1157` | `LOOP_VEH_GOD` + `SetVehicleGodMode` | R H | `A∅` | off-command | flips | — | — | not run | RU |
| V11 | Vehicles › Auto Repair | `engine.rs:1158` | `LOOP_VEH_AUTO_REPAIR` | R H | `A∅` | flag off | flips | — | — | not run | RU |
| V12 | Vehicles › Infinite Fuel | `engine.rs:1159` | `LOOP_VEH_INF_FUEL` | R H | `A∅` | flag off | flips | — | — | not run | RU |
| V13 | Vehicles › Refill Fuel | `engine.rs:1160` | `RefillVehicleFuel` | R H | `Q` | — | — | — | — | not run | RU |
| V14 | Vehicles › Wash | `engine.rs:1161` | `SuperWashVehicle` | R H | `Q` | — | — | — | — | not run | RU |
| V15 | Vehicles › Flip Upright | `engine.rs:1162` | `FlipVehicleUpright` | R H | `Q` | — | — | — | — | not run | RU |
| V16 | Vehicles › Rainbow Paint | `engine.rs:1163` | `LOOP_VEH_RAINBOW` | R H | `A∅` | flag off; the paint is not put back | flips | — | — | not run | RU |
| V17 | Vehicles › Into Nearest Vehicle | `engine.rs:1164` | `TeleportIntoNearestVehicle` | R H | `Q` | — | — | — | — | not run | RU |
| V18 | Vehicles › Delete This Vehicle | `engine.rs:1165` | `DeleteCurrentVehicle` | R H | `Q` | none; **one press** (D16) | — | — | — | not run | RU |

### 2.7 Weapons & Ammo

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| X1 | Weapons › Give Weapon › kind › a weapon | `engine.rs:1213, 1237-1259, 2123-2126, 1747-1752` | `GiveWeapon{equip:true}`, `InstantRefillWeaponAmmo` | R H | `Q` | — | each press gives again | in catalog | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X2 | Weapons › Search / Results | `engine.rs:1214-1220, 1260-1269` | as X1 | R H | `Q` | — | — | — | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X3 | Weapons › Give Saved Loadout | `engine.rs:1221, 2127-2142` | N × `GiveWeapon`, `RefillAllAmmo` | R H | `Q` | — | — | listed weapons only | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X4 | Weapons › Save Loadout | `engine.rs:1222, 1840-1849` | — (prefs) | — | `A∅` | — | — | the last 16 given this run | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X5 | Weapons › Ammo Amount | `engine.rs:1223, 1831-1835` | — | — | value | — | — | 30..999 | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X6 | Weapons › Add Ammo | `engine.rs:1224, 2143-2153` | `GiveInventoryItem{ammo_item, n}` | R H | `Q` | — | each press adds | weapon given this run with an ammo item | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X7 | Weapons › Refill Equipped Weapon | `engine.rs:1225` | `InstantRefillWeaponAmmo` | R H | `Q` | — | — | — | — | not run | RU |
| X8 | Weapons › Refill All Weapons | `engine.rs:1226` | `RefillAllAmmo` | R H | `Q` | — | — | — | — (refusal only) | not run | RU |
| X9 | Weapons › Unlimited Ammo | `engine.rs:1227` | `LOOP_INF_AMMO` + `SetWeaponInfAmmo` | R H | `A∅` | off-command | flips | — | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X10 | Weapons › No Reload | `engine.rs:1228` | `LOOP_NO_RELOAD` + `SetWeaponNoReload` | R H | `A∅` | off-command | flips | — | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |
| X11 | Weapons › One-Hit Kill | `engine.rs:1229` | `LOOP_ONE_HIT_KILL` + `SetOneHitKill` | R H | `A∅` | off-command | flips | — | — | not run | RU |
| X12 | Weapons › Explosive Ammo | `engine.rs:1230` | `LOOP_EXPLOSIVE_AMMO` | R H | `A∅` | flag off | flips | — | — | not run | RU |
| X13 | Weapons › Fire Ammo | `engine.rs:1231` | `LOOP_FIRE_AMMO` | R H | `A∅` | flag off | flips | — | — | not run | RU |
| X14 | Weapons › Explosive Melee | `engine.rs:1232` | `LOOP_EXPLOSIVE_MELEE` | R H | `A∅` | flag off | flips | — | — | not run | RU |
| X15 | Weapons › No Weapon Wear | `engine.rs:1233` | `LOOP_NO_WEP_DEGRADATION` + `SetWeaponNeverDegrade` | R H | `A∅` | off-command | flips | — | — | not run | RU |
| X16 | Weapons › Remove All Weapons | `engine.rs:1234, 1700-1712` | `RemoveAllWeapons` at the second Enter | R H | `Q` | none (Give Saved Loadout gives back only weapons given from this menu) | asked twice; anything else cancels | — | e:`weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice` | not run | UT |

### 2.8 Teleport

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| T1 | Teleport › To Map Waypoint | `engine.rs:1512` | `TeleportToWaypointSafe` | R | `Q` | — | — | — | — (refusal only) | not run | RU |
| T2 | Teleport › Save This Place | `engine.rs:1513, 1970-1973`; `lib.rs:887-910` | — (writes the engine's bookmarks file on the input thread) | R | `A∅` (file) | — | each press a new place | needs the engine's position telemetry | — | not run | RU |
| T3 | Teleport › area › a place | `engine.rs:1515-1526, 1636-1642` | `Teleport([x,y,z])` | R | `Q` | — | — | from `names.json` | — | not run | RU |
| T4 | Teleport › a place saved with Save This Place | — (`eng::bookmarks()` is never read) | — | — | — | — | — | — | — | — | MI |

### 2.9 World & Weather

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| WW1 | World › Hour | `engine.rs:1491, 2222-2225` | `SetClockTime{hour}` from the menu's own 12:00, not the game's time | R | `Q` | — | steps | 0..23 | — (refusal only) | not run | RU |
| WW2 | World › Freeze Clock | `engine.rs:1492, 2226-2229` | `SetClockPaused` | R | `Q` | All Toggles Off unfreezes | flips on Left/Right too | — | e:`toggles_go_on_and_all_off_turns_them_off` | not run | UT |
| WW3 | World › Weather | `engine.rs:1493, 2230-2239` | `ForceWeather{id}` | R | `Q` | — | steps | steps over `max(12, catalog)`: raw ids when the catalog is shorter (D12) | — | not run | RU |
| WW4 | World › Lock Weather | `engine.rs:1494, 2230-2239` | `ForceWeather{id, lock}` | R | `Q` | **not turned off by All Toggles Off** (D11); turning it on forces the menu's weather (D12) | flips on Left/Right | — | — | not run | RU |
| WW5 | World › Next Weather | `engine.rs:1495` | `CycleWeather` | R | `Q` | — | — | — | — | not run | RU |
| WW6 | World › Gravity | `engine.rs:1496, 2247-2250` | `SetWorldGravity` | R | `Q` | Reset All Effects / All Toggles Off put 1.0 back | steps | 5 values | — | not run | RU |
| WW7 | World › Traffic | `engine.rs:1497, 2251-2254` | `SetVehDensity` | R | `Q` | never reset by the menu | steps | 5 values | — | not run | RU |
| WW8 | World › Pedestrians | `engine.rs:1498, 2255-2258` | `SetPedDensity` | R | `Q` | never reset | steps | 5 values | — | not run | RU |
| WW9 | World › Spawn Actor (opens Play As) | `engine.rs:1499` | — | — | page | — | — | — | e:`play_as_lists_the_games_actors_by_kind_and_search` | not run | UT |
| WW10 | World › Spawn Prop | `engine.rs:1500` | `SpawnRandomPropAtCrosshair` | R | `Q` (the Clean Up count rises) | Clean Up | each press one prop | — | — | not run | RU |
| WW11 | World › Clean Up | `engine.rs:1501-1506, 2185-2188` | `SpoonerClearAll`, `ClearBodyguards` | R | `Q` (count shown) | — | — | — | e:`random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player` | not run | UT |
| WW12 | World › Game Speed | `menu.rs:573-575, 713-720` | as S8 | — | `A∅` | as S8 | steps | as S8 | as S8 | not run | UT |

### 2.10 Glitches & Fun

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| GF1 | Fun › Low Gravity | `engine.rs:1398, 2189-2195` | `SetWorldGravity(0.4 / 1.0)` | R | `Q` | off: 1.0; turns Super Jump off (D13) | flips on Left/Right | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF2 | Fun › Moon Jump | `engine.rs:1399, 2196-2201` | `LOOP_SUPER_JUMP` + `SetWorldGravity(0.16 / 1.0)` | R | `Q` | off clears Super Jump even if Player set it (D13) | flips | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF3 | Fun › Super Speed | `engine.rs:1400` | `LOOP_SUPER_RUN` | R | `A∅` | flag off | flips | — | e:`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it` | not run | UT |
| GF3p | Fun › Super Speed / Player › Fast Run, **on a pad** | `hook.rs:8826-8831` (needs stick forward + A from the engine's pad bridge) | — | R | — | — | — | — | — | not run | IU |
| GF4 | Fun › Ragdoll Now | `engine.rs:1401` | `ForcePlayerRagdoll` | R | `Q` | — | — | — | — | not run | RU |
| GF5 | Fun › Slow Motion | `engine.rs:1403-1405, 2202-2205` | `SetTimeScale(0.35 / 1.0)` | R, bound | `Q` | Reset / All Off: 1.0 | flips | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF6 | Fun › Rainbow Cars | `engine.rs:1407` | `LOOP_RAINBOW_TRAFFIC` | R | `A∅` | flag off | flips | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF7 | Fun › Rainbow Paint | `engine.rs:1408` | `LOOP_VEH_RAINBOW` | R | `A∅` | flag off; paint not put back | flips | — | — | not run | RU |
| GF8 | Fun › Horn Boost (E key) | `engine.rs:1409` | `LOOP_VEH_HORN_BOOST` | R | `A∅` | flag off | flips | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF9 | Fun › Bounce Cars | `engine.rs:1410` | `LaunchNearbyVehicles{40, 6}` | R | `Q` | — | — | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF10 | Fun › Car Jump (Space) | `engine.rs:1411` | `LOOP_VEH_CAR_JUMP` | R | `A∅` | flag off | flips | — | e:`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it` | not run | UT |
| GF10p | Fun › Car Jump with **RB**, Horn Boost with **L3** on a pad | `hook.rs:7419-7431, 7478-7495`; `eng::sync_gamepad` never called (D1) | — | R | — | — | — | — | — | not run | IU |
| GF11 | Fun › Traffic Randomizer | `engine.rs:1412, 2206-2209` | `SetRainbomizerTraffic` | R | `Q` | Reset / All Off | flips | — | e:`effects_go_on_and_reset_all_effects_undoes_each` | not run | UT |
| GF12 | Fun › Spawn Random Actor | `engine.rs:1413, 2021-2029` | `SpawnPedEx{add_to_spooner:true}` | R | `A✓` the engine's spawned-actor count rose; `F` | Clean Up Spawned | refused while one is pending | civilians only | e:`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it` | not run | UT |
| GF13 | Fun › Clean Up Spawned | `engine.rs:1414` | as WW11 | R | `Q` | — | — | — | e:`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it` | not run | UT |
| GF14 | Fun › Reset All Effects | `engine.rs:1415, 2210-2219, 1755-1774` | gravity 1.0, time scale 1.0, randomizer off; flags off: rainbow cars, rainbow paint, horn boost, super run, car jump | R | `A∅` | also turns off Player's Fast Run (same flag) | — | — | e:`effects_go_on_and_reset_all_effects_undoes_each`, e:`glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it` | not run | UT |

### 2.11 Play As, actors, Story Lead Swap

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| PA1 | Play As › Playing As (info) | `engine.rs:1273-1278` | — | — | read | — | — | — | e:`a_dog_and_back_and_what_waits_meanwhile` | not run | UT |
| PA2 | Play As › Restore Original Character | `engine.rs:1279-1284, 2007-2020`; `actions.rs:377-394, 664-673` | `RestoreOriginalPlayerSkin` (or `RestoreOriginalCharacterClean` after a pack look on a lead) | R | `A✓` model read equals the engine's original, not an animal; `F` | stops pack powers | `busy`; nothing sent when already original | — | e:`a_dog_and_back_and_what_waits_meanwhile`, a:`playing_as_another_is_confirmed_by_the_model_and_keeps_the_way_back` | not run | UT |
| PA3 | Play As › Play as a Dog | `engine.rs:1289-1291, 2110-2113` | `BecomeAnimalSkin` | R F | `A✓` model read; `F` after 900 ticks | PA2; the game putting the original back is reported once (`actions.rs:505-510`) | `busy` | a dog in the catalog | e:`a_dog_and_back_and_what_waits_meanwhile`, m:`each_first_page_action_is_one_press_and_says_what_the_game_read_back` | not run | UT |
| PA3p | Play As an animal: sprint / jump / steering **on a pad** | `hook.rs:4245-4421` read the engine's pad bridge (D1) | — | R | — | — | — | — | — | not run | IU |
| PA4 | Play As › Random Civilian | `engine.rs:1293-1295, 2114-2122` | `SetPlayerSkinHash64` | R F | `A✓` | PA2 | `busy` | not the current model | e:`random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player` | not run | UT |
| PA5 | Play As › Random Animal | `engine.rs:1296-1298` | `BecomeAnimalSkin` (land or bird) | R F | `A✓` | PA2 | `busy` | not aquatic | e:`random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player` | not run | UT |
| PA6 | Play As › Search / Results | `engine.rs:1299-1306, 1327-1334` | — | — | page | — | — | — | e:`play_as_lists_the_games_actors_by_kind_and_search` | not run | UT |
| PA7 | Play As › Story Characters / Civilians / Law Enforcement / Animals | `engine.rs:1307-1311, 1319-1326` | — | — | page | — | — | — | e:`play_as_lists_the_games_actors_by_kind_and_search` | not run | UT |
| PA8 | Play As › Favorites | `engine.rs:1312-1313, 1335-1345` | — | — | page | — | — | — | e:`random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player` | not run | UT |
| PA9 | Play As › Recently Used | `engine.rs:1314, 1335-1345, 1736-1740` | — | — | page | — | — | last 12 | — (the list is asserted, the page is not drawn) | not run | RU |
| PA10 | Actor › Play As <name> | `engine.rs:1355-1365, 1996-1999`; `actions.rs:347-373, 648-663` | `SetPlayerSkinHash64` / `BecomeAnimalSkin` | R F | `A✓` model read; `F` | PA2 | `busy` | model in catalog | e:`a_dog_and_back_and_what_waits_meanwhile`, a:`a_model_that_does_not_load_and_a_character_the_game_puts_back_are_said` | not run | UT |
| PA11 | Actor › Spawn Nearby | `engine.rs:1366-1367, 2000-2006`; `actions.rs:398-414, 674-678` | `SpawnPedEx{add_to_spooner:true}` | R | `A✓` spawned count rose; `F` | Clean Up | `busy` | — | e:`random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player`, a:`an_actor_spawned_nearby_is_apart_from_the_player` | not run | UT |
| PA12 | Actor › Model, Kind (info), Restore Original Character | `engine.rs:1371-1373` | as PA2 | R | as PA2 | — | — | — | e:`a_dog_and_back_and_what_waits_meanwhile` | not run | UT |
| SL1 | Play As › Story Lead Swap › Character Swap | `engine.rs:1531, 1795-1799`; `protag_swap.rs:903-911` | — (called on the input thread; written to `protagonist-swap.ini`, kept across runs) | — (no session check) | `Q` ("Working") with no read-back | toggle again; Back to the Story's Characters | flips on Left/Right | — | — | not run | RU |
| SL2 | Story Lead Swap › Change (lead) | `engine.rs:1532, 1807-1810` | — | — | value | — | — | — | — | not run | RU |
| SL3 | Story Lead Swap › Plays As | `engine.rs:1533, 1817`; `protag_swap.rs:946-979` | — (persisted) | — | `Q` | SL6 | steps | roster | — | not run | RU |
| SL4 | Story Lead Swap › Look | `engine.rs:1534-1539, 1818-1823`; `protag_swap.rs:981-1010` | — (persisted) | — | `Q` | SL6 | steps | — | — | not run | RU |
| SL5 | Story Lead Swap › Lucia and Jason Trade Places | `engine.rs:1540, 1800` | — (persisted) | — | `Q` | toggle again | flips | — | — | not run | RU |
| SL6 | Story Lead Swap › Back to the Story's Characters | `engine.rs:1541, 1801-1804`; `protag_swap.rs:1059-1086` | — (persisted) | — | `Q` | — | — | — | — | not run | RU |

### 2.12 Community packs

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| PK1 | Packs › Packs Folder (info) | `engine.rs:1422` | — | — | count | — | — | — | e:`a_community_pack_is_played_as_armed_restored_and_switched_off` | not run | UT |
| PK2 | Packs › Import Packs | `engine.rs:1423-1428, 2030-2044`; `packs.rs:591-628` | — (copies folders) | **R** (D15) | `A∅` / `F` with the reason | — | — | each pack read and checked; data files only | e:`packs_are_imported_from_the_menu_and_a_broken_one_is_listed_with_why`, p:`import_takes_good_packs_and_leaves_bad_ones_and_off_is_kept_in_the_folder` | not run | UT |
| PK3 | Packs › Reload | `engine.rs:1429, 2045-2048` | — | **R** (D15) | `A∅` | — | — | — | e:`packs_are_imported_from_the_menu_and_a_broken_one_is_listed_with_why` | not run | UT |
| PK4 | Packs › Restore Original Character | `engine.rs:1430-1435` | as PA2 | R | as PA2 | stops powers, undoes the pack's look | — | — | e:`a_community_pack_is_played_as_armed_restored_and_switched_off` | not run | UT |
| PK5 | Pack › Play As <pack> | `engine.rs:1461, 2063-2095` | lead base: `enqueue_custom_character` (pack look); actor base: as PA10 | R F | lead base `Q`; actor base `A✓` | abilities armed, all off | — | enabled; read with `packs::read` | e:`a_community_pack_is_played_as_armed_restored_and_switched_off` | not run | UT |
| PK6 | Pack › Spawn Nearby | `engine.rs:1462, 2096-2109` | as PA11 (base model) | R | `A✓` | Clean Up | `busy` | base model listed | — | not run | RU |
| PK7 | Pack › Enabled | `engine.rs:1463, 2049-2062`; `packs.rs:563-589` | — (writes `disabled.txt`) | **R** (D15) | `A∅` | off stops the pack's powers if played | **flips on Left/Right and repeats** (D14) | — | e:`a_community_pack_is_played_as_armed_restored_and_switched_off` | not run | UT |
| PK8 | Pack › Look: <name> | `engine.rs:1467-1471, 2063-2095` | `enqueue_custom_character` | R F | `Q` | PK4 | — | — | e:`a_community_pack_is_played_as_armed_restored_and_switched_off` | not run | UT |
| PK9 | Pack › Built On, Version, ability rows (info) | `engine.rs:1465, 1474-1484` | — | — | text | — | — | — | e:`a_community_pack_is_played_as_armed_restored_and_switched_off` | not run | UT |
| PK10 | Pack abilities, menu closed: Flight, Hover, Super Speed, Super Strength, Energy Beam | `menu.rs:385-404`; `packs.rs:715-834` | flags (`LOOP_FREECAM_NOCLIP`, `LOOP_SUPER_RUN`, `LOOP_SUPER_JUMP`, `LOOP_EX_SUPER_PUNCH`, `LOOP_DAMAGE_MULT`), `SetEntityFrozen`, `OrbitalStrikeAtCrosshair`, tunes | R, played as the pack | `A∅` ("Flight on."); Energy Beam `Q` | all off and flags put back on Restore, death, model change, All Toggles Off, session not Ready (**including a pause of 2 s**, D10) | cooldowns; Toggle / Hold / Press | keys and pad pairs from the pack, checked by the reader | p:`abilities_turn_on_and_off_by_their_keys_and_cooldowns_hold`, p:`powers_stop_and_restore_on_death_session_change_and_another_character` | not run | UT |
| PK11 | A pack that brings code | `packs.rs:40-41, 245-464` | — | — | refused at read and import | — | — | only `json md txt png jpg`; no code member | p:`a_pack_with_anything_that_could_run_is_refused`, p:`mistakes_are_named_with_their_place`, p:`the_sample_pack_reads_whole`, p:`the_published_schema_agrees_with_the_reader` | not run | UT |

### 2.13 Favorites

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| FV1 | Favorites › a vehicle | `engine.rs:1974-1981` | as V1 | R H | `A✓` | — | pending guard | still listed | e:`favorites_are_marked_listed_and_run`, m:`tab_marks_a_favorite_and_the_favorites_page_runs_it` | not run | UT |
| FV2 | Favorites › a weapon | `engine.rs:1986-1989` | as X1 | R H | `Q` | — | — | still listed | — | not run | RU |
| FV3 | Favorites › an outfit | `engine.rs:1982-1985` | as H3 | R H | `A✓` | — | newest wins | — | — | not run | RU |
| FV4 | Favorites › a place | `engine.rs:1991-1994` | `Teleport` | R | `Q` | — | — | still among places | — | not run | RU |
| FV5 | Favorites › an actor (opens its page) | `engine.rs:1850, 1990` | — | — | page | — | — | — | e:`random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player` | not run | UT |
| FV6 | Favorites › a switch (the docs' "switches you marked") | — (`FavKind` has no switch, `prefs.rs`) | — | — | — | — | — | — | — | — | MI |

### 2.14 Settings, Mods, Runtimes, Engine Status

| # | Path › Label | Source | Sends | Needs | Result | Off / restore | Repeat press | Input checks | Unit tests | Runtime | Class |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S1 | Settings › Open Key | `menu.rs:593, 721` | — | — | value | — | steps | never F7-F10 | m:`settings_and_favorites_are_written_when_a_page_closes`, pr:`no_key_the_layer_takes` | not run | UT |
| S2 | Settings › Pad Shortcut | `menu.rs:594, 722` | — | — | dot | — | flips | — | m:`one_shortcut_button_alone_is_the_games_and_the_shortcut_can_be_off` | not run | UT |
| S3 | Settings › Shortcut Button 1 / 2 | `menu.rs:595-596, 723-733` | — | — | value | — | steps | a pair allowed (`pair_allowed`) | pr:`the_pad_shortcut_is_two_buttons_by_either_pads_names_and_never_f10s` | not run | UT |
| S4 | Settings › Menu Side | `menu.rs:597, 734` | — | — | value | — | flips | — | pr:`round_trip` (the field only) | not run | RU |
| S5 | Settings › Frame-rate cap | `menu.rs:598, 736-739` | `crate::settings::step_option("frame_rate")` | — | `Q` (F10's message) | — | steps | fixed by `LARP_*`: shown orange | — | not run | RU |
| S6 | Settings › Upscaler | `menu.rs:599` | `step_option("upscaler")` | — | `Q` | — | steps | as S5 | — | not run | RU |
| S7 | Settings › Performance Panel | `menu.rs:600, 740` | `overlay::perf::toggle()` | — | dot | — | flips | — | — | not run | RU |
| S8 | Settings › Game Speed | `menu.rs:601, 713-720, 916-923`; `clock.rs:126-160` | scales the title's clock imports (QPC, GetTickCount(64), interrupt time, timeGetTime) | — | `A∅` "Game speed Nx." (whether the simulation follows is not known) | All Toggles Off: 1x | steps | 0.1..4x | c:`speed_changes_keep_clocks_going_forward`, c:`lines` | not run | UT |
| S9 | Settings › Keep Game Speed at Start | `menu.rs:602, 735`; `trainer.rs:117-119` | — | — | dot | — | flips | — | pr:`round_trip` (the field only) | not run | RU |
| S10 | Settings › Mods (page) | `menu.rs:603, 866-888` | — | — | list | — | — | — | — | not run | RU |
| S11 | Settings › Runtimes › a runtime / Download all compatible / Check the files again | `menu.rs:604, 698-708, 891-913`; `rtpage.rs` | starts the installer in its own window; re-hashes | — | `Q` | — | — | SHA-256 by the installer | rt:`rows_say_installed_apart_from_in_use` | not run | UT |
| S12 | Settings › Engine Status (page) | `menu.rs:605`; `engine.rs:1570-1618` | — | — | read | — | — | — | e:`engine_status_says_exactly_why_a_wardrobe_row_is_or_is_not_there`, m:`a_game_that_is_loading_gets_nothing_and_the_menu_says_why` | not run | UT |
| S13 | Settings › Chocolate Menu 0.6 (info) | `menu.rs:606` | — | — | text | — | — | — | m:`the_first_page_is_the_actions_the_pages_and_the_footer` | not run | UT |

### 2.15 Documented as not in the menu

| # | Feature | Where it is said | Why | Class |
|---|---|---|---|---|
| N1 | Weapon attachments | `docs/CHOCOLATE-MENU.md` (Pages) | no verified engine binding | BL |
| N2 | Previewing a clothing piece before wearing it | same | the slot rows wear at once | BL |
| N3 | Reading paint or upgrades not set from this menu | same; `actions.rs:160-161` | no verified reader | BL |
| N4 | A loadout of weapons not given from this menu | `engine.rs:1222, 1840-1849` | no inventory reader is used | BL |

### 2.16 Totals

| Class | Rows |
|---|---|
| Implemented and unit-tested (`UT`) | 95 |
| Runtime unverified, no unit test of the row (`RU`) | 68 |
| Implemented but unavailable (`IU`) | 3 |
| Blocked by unsupported functionality (`BL`) | 4 |
| Missing (`MI`) | 2 |
| **All rows** | **172** |

Runtime: **0 of 172 run in the game.** All 166 implemented rows (`UT`, `RU`, `IU`) are
runtime unverified. Result shown: 65 rows can report APPLIED; 25 of them from a read of the
game's state (deposit, outfit, wanted level, model, spawn and seat, spawned-actor count), the
other 40 with no read of the game (engine flags and toggles, Reset All Effects, All Toggles
Off, Game Speed, pack abilities, the menu's own files). The rest stay at QUEUED or show a
value.

## 3. Defects

Found by reading the code; each was traced to the lines cited. None is fixed here. Severity:
**High** a row does something other than it says, or does nothing, in a common case;
**Medium** wrong state shown or a cleanup missed in a plausible case; **Low** a corner case,
cost, or documentation.

| # | Sev. | Where | Defect and failing scenario | Smallest fix | Test that would prove it |
|---|---|---|---|---|---|
| D1 | High | `engine.rs:573-577`; `lib.rs:944-950`; `hook.rs:7419-7453, 7478-7495, 8826-8831, 4245-4421` | **The engine's pad bridge is never fed.** Chocolate tells the engine only whether the menu is open (`eng::sync_menu_open`), never the pad (`eng::sync_gamepad` has no caller). The engine reads pad buttons, sticks and triggers only from that bridge, so on a pad: Car Jump (RB), Horn Boost (L3), Fast Run / Super Speed (stick forward + A), a pack's Super Speed, and an animal's sprint, jump and steering do nothing. Keyboard works (`GetAsyncKeyState`). The docs promise "Car Jump (Space, or RB on a pad)". | In `menu::poll`'s closed branch, after the hold-back is applied, pass the merged pads to `eng::sync_gamepad` (zero while the menu is open), through the `World` trait. The bridge's bit masks are the same as `prefs::pad`'s (RB `0x800`, A `0x4`). | Stage records the pad it is given: with the menu closed and RB held, `poll` gives `0x800`; open, it gives 0; a button held through the close is not passed until let go. |
| D2 | High | `engine.rs:1928`; `lib.rs:117-163, 231-244`; `custom_chars.rs:136-139`; `hook.rs:36165-36177` | **Save Current Look saves a fake body, and Saved Looks applies it.** The menu saves with fat 0, muscle 0, height 0 (clamped to 120 cm) and scale 1.0; applying the look sets fat and muscle to 0 and the height to 120 cm on the player. "Outfit, accessories and body as saved" shrinks the character. | Do not carry a body the menu did not read: apply saved looks without the physique step (a spec with the body fields left out), or read the current body first; until then hide Save Current Look. | A pure helper builds the look's save arguments / apply spec; assert it carries no height under 180 cm and no fat/muscle reset (or `None` for the body). |
| D3 | High | `engine.rs:1885-1898, 2218`, `engine.rs:1876`; `menu.rs:401, 719, 831-833`; `CHANGELOG.md:199`; `docs/CHOCOLATE-MENU.md` (footer) | **APPLIED without evidence.** Every toggle (26 flags), Reset All Effects, All Toggles Off, Game Speed and pack abilities return `Mark::Confirmed`, shown as green `APPLIED`, after only setting an engine flag or the menu's own value. The docs say APPLIED means "the game's own state confirmed it". | Toggles and effects report `Working` ("on: the engine applies it each frame") or a distinct word (`SET`); keep `Confirmed` for read-back. | In `toggles_go_on_and_all_off_turns_them_off`, assert the mark of `God Mode on.` is not `Confirmed`; same for Reset All Effects. |
| D4 | Medium | `hook.rs:5375-5385`; `engine.rs:1662`; `actions.rs:260-262, 529-531, 636-638`; tests `actions.rs:766, 841` | **A full queue drops commands silently.** At 512 queued commands `enqueue` skips the push and returns `true`; the menu shows QUEUED for a command that will never run (an off-command of a toggle included), and its "queue is full" branches are dead. `false` means "hook not installed", which the menu words as "queue is full". | Engine: return `false` when full (one line, recorded in `ORIGIN.md`); glue: word a `false` as "not attached" when not installed. | Engine unit test: 512 enqueues return true, the 513th false; glue test: a `false` send says "not sent", not QUEUED. |
| D5 | Medium | `hook.rs:17693-17695, 9460-9466, 11596-11606, 17272-17285`; `engine.rs:1063-1071, 2313-2320` | **Deposits raise the game's cash caps without saying so.** Every deposit and pocket add sets the engine's auto-unlock and raises the caps, kept raised every 120 ticks for the run. *Unlock Cash Caps* reads only its own flag, so it shows off while the caps are raised, and All Toggles Off does not put them back. | Show the row from `hook::cash_caps_unlocked()`; All Toggles Off sends `SetUnlockCashCaps(false)` when that is true; say it in the deposit's text. | Stage: after a deposit, the row shows on and All Toggles Off queues `SetUnlockCashCaps(false)`. |
| D6 | Medium | `lib.rs:651-655, 665-673, 682-722` | **The actor catalog is never scanned again.** Catalogs are scanned 1.5 s after attaching (which happens at the menu's first opening, possibly before the world is loaded); afterwards only while vehicles or weapons are empty. An empty ped scan leaves Play As at "No actors listed yet" for the run; no catalog ever refreshes. | Engine: add `st.peds.is_empty()` to the rescan condition (recorded in `ORIGIN.md`); or the glue calls a rescan when Ready and `actors()` is empty. | A pure `need_rescan(vehicles, weapons, peds)` helper with a test that empty peds alone asks for a rescan. |
| D7 | Medium | `actions.rs:211-212, 333, 338-342, 579-591`; `engine.rs:1093, 1932-1935, 2078, 2259` | **Restore Original Outfit remembers one outfit per run.** It is noted at the first change and never reset on a lead switch, a session change or a Play As; after Lucia's note, Restore on Jason waits 900 ticks and says FAILED although the game put his own outfit on. Random Outfit, the slot rows, Saved Looks and pack looks never note it, so after them Restore says "nothing to compare with". | Key the noted outfit by the player's model; call `keep_outfit` for every wardrobe change. | actions test: note on Lucia's model, switch to Jason's, Restore → `Confirmed` once the default is read; Random Outfit first, then Restore → the outfit before is noted. |
| D8 | Medium | `engine.rs:1513, 1970-1973, 1509-1526`; `lib.rs:879-910` | **Saved places cannot be used.** *Save This Place* writes the engine's bookmarks; the Teleport page lists only `eng::locations()` and nothing reads `eng::bookmarks()`. | A "Saved Places" group on Teleport from `eng::bookmarks()` (through `World`), each a `Teleport`. | Stage with two bookmarks: the Teleport page lists them; Enter sends `Teleport([x,y,z])`. |
| D9 | Medium | `menu.rs:327-333, 385-395`; `actions.rs:254-258`; `engine.rs:646-652`; `lib.rs:789-813` | **Game-thread work with the menu closed.** While playing as another character (`swapped`) the menu polls the game every 100 ms, and every 50 ms while a pack is played; each `Real::facts` when ready queues `ProbeRefreshDiag` and `RefreshCashBalances` (an inventory walk on the game thread) once a second, and clones the engine's address table 4×/s on the input thread, for the whole swap. | Probe only while the menu is open or an action is pending (pass a flag to `facts`, or move the probe out of `facts`). | With the menu closed, no pending action and `swapped`, a second of polls queues no probe command (Stage counts sends). |
| D10 | Medium | `packs.rs:733-737`; `engine.rs:604-646`; `hook.rs:7519` | **A pause ends a pack's abilities.** Abilities stop when the session is not Ready; Ready needs a tick within 2 s and the main tick does not run while the game is paused, so opening the pause menu or map for 2 s turns every ability off ("the game left the world"). | Stop on `Off`, `NotStarted`, `Searching`, death or a model change, not on `Loading`. | packs test: a step with `Session::Loading` keeps the powers; `Searching` stops them. |
| D11 | Medium | `engine.rs:851-854, 1494, 2311-2328` | **All Toggles Off leaves Lock Weather on.** Lock Weather is drawn as an on/off dot but is neither counted in "N on" nor turned off. | Count and clear `weather_lock` (send `ForceWeather{lock:false}`). | toggles test: Lock Weather on, All Toggles Off → `weather_lock` false and the command sent. |
| D12 | Low | `engine.rs:2230-2239` | **Weather rows send ids that may not exist, and Lock forces a weather.** Weather steps over `max(12, catalog)`, so with a shorter or empty catalog it sends the raw index as an id; Lock Weather sends `ForceWeather` with the menu's weather (index 0 at start), changing the weather instead of locking the current one. | Step over the catalog only and refuse when it is empty; lock only a weather chosen from the menu. | Needs `weathers()` on `World`; Stage with 3 weathers: stepping wraps at 3; Lock with none chosen sends nothing. |
| D13 | Low | `engine.rs:1762-1764, 2190-2192, 2196-2199` | **Moon Jump and Low Gravity turn off the player's own Super Jump.** Both clear `LOOP_SUPER_JUMP` when Moon Jump ends, even when Player › Super Jump was on before. | Remember whether Super Jump was on when Moon Jump started (as the packs' `took` does). | Super Jump on, Moon Jump on then off → Super Jump still on. |
| D14 | Low | `engine.rs:1885, 2049, 2189-2209, 2226-2236`; `menu.rs:470-489` | **Toggles act on Left/Right and repeat while held.** Holding Right on a toggle flips it every 80 ms, each flip queuing a command; on a pack's *Enabled* each flip writes `disabled.txt` on the input thread. | Toggles act on Enter, or on Left/Right without repeat. | `press(dir=1)` on God Mode does not flip it; `repeated` never repeats on a toggle row. |
| D15 | Low | `engine.rs:1881-1883, 2030, 2045, 2049` | **Pack Import, Reload and Enabled need the game in the world.** They only touch files but come after the session check, so they say "Not now" on a loading screen or with the engine off. | Move them into the "needs no game" match. | With `Session::Loading`, Import Packs imports and Reload lists. |
| D16 | Low | `engine.rs:1165` | **Delete This Vehicle acts on one press**, while Remove All Weapons asks twice; it deletes the vehicle you are in (a mission or personal vehicle included). | `Run::Twice(Cmd::DeleteCurrentVehicle)`. | First Enter sends nothing and asks; the second sends. |
| D17 | Low | `actions.rs:213-214, 475-496` | **Vehicle notes are kept by address.** What the menu painted or upgraded is keyed by the vehicle's pointer and never cleared; a later vehicle at the same address inherits it, so Save This Build and Duplicate claim paint or upgrades it never got. | Key by (pointer, model) and clear on a session change. | Note paint on vehicle P model A; a vehicle P of model B has no notes. |
| D18 | Low | `actions.rs:174-178, 245-247, 271, 289, 364, 406, 441, 522-524` | **Pending actions never expire while the tick stands still**, and their guards then refuse new deposits, spawns and swaps ("still being …") with no way to cancel; nothing resets them on a session change. | Also give up after a wall-clock time, and on a session change. | Ticks frozen, time advanced → `Failed`; a session change clears pending. |
| D19 | Low | `menu.rs:356-358, 614-616, 790-793`; `engine.rs:873, 976, 1680-1681, 733`; `lib.rs:345-387` | **Each redraw rebuilds catalogs on the input thread** (menu open only): every 250 ms the page's rows are rebuilt (Home clones the vehicle list twice and recomputes outfits: a map of every named outfit, a scan of up to 65 536 outfit buckets, two sorts); a press builds the rows twice; a pack's page lists its folder each redraw. The input thread polls the pads every 8 ms. No closed-menu cost. | Measure first (`docs/perf/local-profiling.md`); then cache the catalogs per redraw. | Stage counts calls: one press calls `vehicles()` at most once. |
| D20 | Low | `menu.rs:336-345`; `engine.rs:553-569`; `lib.rs:557-580` | **The first opening hitches input.** The engine starts on the input thread under the menu lock: a 2 MB compare and write, then parsing `names.json`. | Start the engine on a thread of its own at the first opening. | None as a unit test (timing); measure the first-open input gap with `dev.ps1`. |
| D21 | Low | `engine.rs:541-570` | **A failed start is final.** The `OnceLock` keeps the first `Err` for the run. | Keep only success; retry at the next opening. | `start` with an unwritable folder → error; a later `start` with a good one → started. |
| D22 | Low | `menu.rs:423-431, 680-692` | **Most outcomes are not logged.** Only settled answers, ability lines and imports reach `play.log`; QUEUED, UNAVAILABLE and the toggles' APPLIED are only on screen, so a runtime tester cannot confirm them from a log. | Print every outcome in `took`. | `took` records the outcome in a field the test reads (typed value, not captured text). |
| D23 | Low | `trainer.rs:4-5`; `docs/environment-variables.md:141`; `docs/CHOCOLATE-MENU.md` (Engine Status, Favorites); `CHANGELOG.md:199`; `cheats.template.toml`; `protag_swap.rs:768-777, 903-911` | **Docs that disagree with the code**: the module doc names RB + d-pad left; the variable's doc says the live pages are left out (they are listed and refuse); Engine Status reasons "not story mode" and "an animal" do not exist; Favorites do not take switches; APPLIED is not always read back (D3); `cheats.template.toml` is read by nothing and describes the old placeholder menu; Story Lead Swap choices persist in `menu-engine\protagonist-swap.ini` across runs and are undocumented. | One docs PR. | — |
| D24 | Low | `actions.rs:180`; `engine.rs:2275`; `hook.rs:3419-3425, 17698-17700` | **The amount allows $2,000,000,000; the engine caps an account at $500,000,000.** Larger deposits are clamped and reported as "took X of Y (the account's limit)". | `MOST_DEPOSIT = 500_000_000`. | `typed(Amount, "600000000")` is refused. |
| D25 | Low | `lib.rs:639-680, 1135-1245` | **On a build the tables do not match, the attach thread scans for ever**: every 1.2 s, up to 524 288 memory regions, once the menu was opened. | Stop scanning after a "Build mismatch" diagnosis, or back off. | A pure back-off helper tested for its schedule. |

Checked and **not** a defect:

- **Duplicate spawns**: vehicle spawns, builds and duplicates are refused while one is pending
  (`actions.rs:441`, plus the engine's own pending flag); actor spawns while one is pending
  (`actions.rs:406`); deposits, wanted clears and swaps likewise. Spawn Prop, Add to Pocket
  Cash, Give Weapon and Add Ammo act on each press by design.
- **Money overflow**: amounts are `i64`, validated 1..=2e9 when typed or read from the file
  (`engine.rs:2275`, `prefs.rs:320-322`); `dollars` uses `unsigned_abs`; the engine clamps with
  `saturating_sub` (`hook.rs:17698-17700`).
- **Pack abilities running code**: a pack is data only; files other than `json md txt png jpg`
  and any code member are refused by the one reader (`packs.rs:40-41`,
  `a_pack_with_anything_that_could_run_is_refused`); abilities pick from five built-in powers.
- **Locks or file I/O on the game thread from Chocolate**: none; the glue runs on the input
  thread and only queues commands. (File I/O on the input thread: D14, D19, D20.)
- **Closed-menu per-frame catalog building**: none; with the menu closed the poll does small
  per-poll allocations only (key lists), apart from D9.
