//! The menu's live pages: rows that drive the vendored trainer engine
//! (`third_party/m0-trainer-engine`, M0 Mod Menu's, GPL-3.0-or-later).
//!
//! The engine knows the game's addresses for one build (1.0.2.1), checks
//! the loaded game against them, hooks the game's main tick and runs
//! what is queued here on the game's own main thread: a game function
//! called from any other thread faults. This module only lists rows and
//! queues commands; it never touches the game's memory itself.
//!
//! The engine is started the first time the menu opens, not with the game,
//! so a run in which the menu stays shut is a run without it.
//! `LARP_NO_MENU_ENGINE=1` keeps it from starting at all.

use std::path::Path;
use std::sync::OnceLock;

use m0_trainer_engine as eng;
use m0_trainer_engine::hook;
use m0_trainer_engine::{MainThreadCmd as Cmd, protag_swap};

/// The engine's address table and names, written beside the menu's files
/// for the engine to read (it takes a folder, not text).
const RVAS: &str = include_str!("../../../../third_party/m0-trainer-engine/assets/rvas.json");
const NAMES: &str = include_str!("../../../../third_party/m0-trainer-engine/assets/names.json");
/// The folder of the engine's files, in the menu's.
const FOLDER: &str = "menu-engine";

/// A live page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Live {
    Player,
    Money,
    Vehicle,
    /// The classes of the vehicles that can be spawned.
    VehicleClasses,
    /// The vehicles of one class, by its place in the sorted classes.
    Vehicles(u16),
    Weapons,
    WeaponClasses,
    WeaponsOf(u16),
    World,
    Teleport,
    /// The places of one group, by its place in the sorted groups.
    Places(u16),
    Character,
    Clothing,
    Engine,
}

impl Live {
    /// The pages the main menu lists, in its order.
    /// (Engine status is on the Settings page: the main page fits the
    /// panel without scrolling.)
    pub(super) const MAIN: [Live; 8] =
        [Live::Player, Live::Money, Live::Vehicle, Live::Weapons, Live::World, Live::Teleport, Live::Character, Live::Clothing];

    pub(super) fn title(self) -> &'static str {
        match self {
            Live::Player => "Player & powers",
            Live::Money => "Money & cash",
            Live::Vehicle => "Vehicles",
            Live::VehicleClasses => "Vehicle spawner",
            Live::Vehicles(_) => "Spawn a vehicle",
            Live::Weapons => "Weapons",
            Live::WeaponClasses => "Weapon armory",
            Live::WeaponsOf(_) => "Give a weapon",
            Live::World => "World, time & weather",
            Live::Teleport => "Teleport",
            Live::Places(_) => "Places",
            Live::Character => "Character swap",
            Live::Clothing => "Clothing",
            Live::Engine => "Engine status",
        }
    }

    pub(super) fn about(self) -> &'static str {
        match self {
            Live::Player => "God mode, wanted level, stamina, super jump and run, invisibility.",
            Live::Money => "Add story-mode cash to your pocket, wallet or safe.",
            Live::Vehicle => "Spawn any vehicle; repair, god mode, fuel, upgrades.",
            Live::Weapons => "Give any weapon; infinite ammo, no reload, one-hit kill.",
            Live::World => "Time of day, weather, gravity, traffic and pedestrians.",
            Live::Teleport => "To your map waypoint, or to a named place.",
            Live::Character => "Play as another story character; swap Lucia and Jason.",
            Live::Clothing => "Random outfit, or step each clothing slot.",
            Live::Engine => "Whether the engine found your game build and is attached.",
            _ => "",
        }
    }
}

/// What the menu remembers for the rows that step through values.
#[derive(Debug, Clone)]
pub(super) struct Local {
    hour: i32,
    clock_frozen: bool,
    weather: usize,
    weather_lock: bool,
    wanted: i32,
    account: u8,
    gravity: usize,
    traffic: usize,
    crowd: usize,
    lead: usize,
}

impl Default for Local {
    fn default() -> Local {
        Local { hour: 12, clock_frozen: false, weather: 0, weather_lock: false, wanted: 0, account: 0, gravity: 0, traffic: 2, crowd: 2, lead: 0 }
    }
}

const ACCOUNTS: [&str; 3] = ["Pocket", "Wallet / ATM", "Safe"];
const GRAVITY: [(&str, f32); 5] = [("Normal", 1.0), ("Moon", 0.16), ("Low", 0.4), ("Zero", 0.0), ("Heavy", 2.0)];
const DENSITY: [(&str, f32); 5] = [("None", 0.0), ("Half", 0.5), ("Normal", 1.0), ("Double", 2.0), ("Triple", 3.0)];
const LEADS: [&str; 2] = ["Lucia", "Jason"];
const SLOTS: [&str; 6] = ["Slot 1", "Slot 2", "Slot 3", "Slot 4", "Slot 5", "Slot 6"];

/// What a row shows on its right.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shown {
    Button,
    Toggle(bool),
    /// A value Left and Right step.
    Choice(String),
    Opens(Live, String),
    Info(String),
}

/// What a row does.
#[derive(Clone, Copy)]
enum Run {
    Nothing,
    Open(Live),
    /// A flag the engine keeps applying, and the command that goes with
    /// its change.
    Loop(u64, Option<fn(bool) -> Cmd>),
    LoopEx(u64, fn(bool) -> Cmd),
    Do(Cmd),
    /// Two commands, in order.
    Both(Cmd, Cmd),
    Step(Stepper),
    /// Something of the character swap's, which is called, not queued.
    Swap(Swap),
}

#[derive(Clone, Copy)]
enum Stepper {
    Hour,
    FreezeClock,
    Weather,
    WeatherLock,
    Wanted,
    Account,
    Gravity,
    Traffic,
    Crowd,
    Lead,
    Character,
    Look,
    Slot(u8),
}

#[derive(Clone, Copy)]
enum Swap {
    Enabled,
    Places,
    Reset,
}

pub(super) struct Entry {
    pub label: String,
    pub about: String,
    pub show: Shown,
    /// Tells this row from another at the same place after a catalog
    /// changed between drawing and pressing.
    pub key: u64,
    run: Run,
}

fn entry(label: impl Into<String>, about: impl Into<String>, show: Shown, run: Run) -> Entry {
    let label = label.into();
    let key = label.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    Entry { label, about: about.into(), show, key, run }
}

fn toggle(label: &str, about: &str, bit: u64, with: Option<fn(bool) -> Cmd>) -> Entry {
    entry(label, about, Shown::Toggle(eng::is_loop(bit)), Run::Loop(bit, with))
}

fn button(label: &str, about: &str, cmd: Cmd) -> Entry {
    entry(label, about, Shown::Button, Run::Do(cmd))
}

/// Whether the engine may run: not with `LARP_NO_MENU_ENGINE=1`.
pub(super) fn allowed() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !larp_core::switch::on("LARP_NO_MENU_ENGINE"))
}

fn started() -> &'static OnceLock<Result<(), String>> {
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    &STARTED
}

/// Starts the engine, once: its two files written under `dir`, then its
/// own start, which looks for the game's image on a thread of its own.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn start(dir: Option<&Path>) {
    if !allowed() {
        return;
    }
    started().get_or_init(|| {
        let dir = dir.ok_or("no folder for the menu's files")?.join(FOLDER);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{} not made ({e})", dir.display()))?;
        for (name, text) in [("rvas.json", RVAS), ("names.json", NAMES)] {
            let path = dir.join(name);
            // Written again only when it differs: ours for this build of
            // the menu, not one a player edited for an older table.
            if std::fs::read_to_string(&path).is_ok_and(|was| was == text) {
                continue;
            }
            std::fs::write(&path, text).map_err(|e| format!("{} not written ({e})", path.display()))?;
        }
        eng::set_log_callback(|line| println!("menu engine    {line}"));
        eng::init(dir.clone());
        println!("menu           live engine started (files in {})", dir.display());
        Ok(())
    });
}

/// The engine is told while the menu is open (it holds its own keys then).
pub(super) fn menu_open(open: bool) {
    if started().get().is_some_and(Result::is_ok) {
        eng::sync_menu_open(open);
    }
}

/// One line on where the engine is: not allowed, not started, looking for
/// the game, or attached.
pub(super) fn state_line() -> (String, bool) {
    if !allowed() {
        return ("off (LARP_NO_MENU_ENGINE=1)".into(), false);
    }
    match started().get() {
        None => ("not started".into(), false),
        Some(Err(e)) => (format!("not started: {e}"), false),
        Some(Ok(())) => {
            eng::poll_telemetry_if_due();
            let s = eng::status();
            (if s.attached { "attached".into() } else { s.status_note }, s.attached)
        }
    }
}

fn attached() -> bool {
    started().get().is_some_and(Result::is_ok) && eng::status().attached
}

/// The sorted, distinct groups of a catalog.
fn groups(of: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = of.map(|g| if g.trim().is_empty() { "Other".to_owned() } else { g }).collect();
    out.sort();
    out.dedup();
    out
}

fn group_of(text: &str) -> &str {
    if text.trim().is_empty() { "Other" } else { text }
}

/// The rows of a live page, as the engine stands.
pub(super) fn entries(page: Live, l: &Local) -> Vec<Entry> {
    if started().get().is_none_or(|r| r.is_err()) {
        let (line, _) = state_line();
        return vec![entry("Live engine", "The engine that drives these pages did not start.", Shown::Info(line), Run::Nothing)];
    }
    match page {
        Live::Player => vec![
            toggle("God mode", "You take no damage.", hook::LOOP_PLAYER_GOD, Some(Cmd::SetPlayerGodMode)),
            button("Heal and repair", "Full health, and your vehicle repaired.", Cmd::ReplenishAndRepair),
            button("Refill all cores", "Health, stamina and the other cores full.", Cmd::ReplenishAllCores),
            entry(
                "Never wanted",
                "The wanted level is cleared and stays at zero.",
                Shown::Toggle(eng::is_loop(hook::LOOP_NEVER_WANTED)),
                Run::Loop(hook::LOOP_NEVER_WANTED, Some(|_| Cmd::ClearWantedIfActive)),
            ),
            entry("Wanted level", "Left and Right set the stars, 0 to 6.", Shown::Choice(l.wanted.to_string()), Run::Step(Stepper::Wanted)),
            button("Clear bounty and heat", "Bounties and police heat are wiped.", Cmd::ClearBountyAndHeat),
            toggle("Infinite stamina", "Stamina never runs out.", hook::LOOP_INF_STAMINA, None),
            toggle("Super jump", "Jump much higher.", hook::LOOP_SUPER_JUMP, None),
            toggle("Super run", "Run much faster.", hook::LOOP_SUPER_RUN, None),
            toggle("Super swim", "Swim much faster.", hook::LOOP_SUPER_SWIM, None),
            toggle("No ragdoll", "You are never knocked down.", hook::LOOP_NO_RAGDOLL, Some(Cmd::SetPedNoRagdoll)),
            toggle("Seatbelt", "You are never thrown from a vehicle.", hook::LOOP_SEATBELT, Some(Cmd::SetSeatbelt)),
            toggle("Invisible", "Nobody sees you.", hook::LOOP_INVISIBLE, Some(Cmd::SetPlayerInvisible)),
            toggle("Ignored by everyone", "Police and people leave you alone.", hook::LOOP_IGNORED_BY_ALL, Some(Cmd::SetIgnoredByAll)),
            toggle("Never drown", "You can stay under water.", hook::LOOP_NEVER_DROWN, None),
            button("Max all stats", "Every player stat at its highest.", Cmd::MaxAllPlayerStats),
            button("Clean up", "Blood, dirt and damage marks removed.", Cmd::CleanPedDamage),
        ],
        Live::Money => {
            let mut out = vec![entry(
                "Account",
                "Where the cash goes: Left and Right choose.",
                Shown::Choice(ACCOUNTS[usize::from(l.account).min(2)].into()),
                Run::Step(Stepper::Account),
            )];
            for amount in [1_000i64, 10_000, 100_000, 1_000_000, 10_000_000] {
                out.push(entry(
                    format!("Add ${}", thousands(amount)),
                    "Story-mode cash, added to the account above.",
                    Shown::Button,
                    Run::Do(Cmd::AddStoryCashAccount { amount, account: l.account }),
                ));
            }
            out.push(entry(
                "Unlock cash caps",
                "Lifts the story's limit on how much cash you can hold; off puts the game's own limits back.",
                Shown::Toggle(eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS)),
                Run::LoopEx(hook::LOOP_EX_UNLOCK_CASH_CAPS, Cmd::SetUnlockCashCaps),
            ));
            out
        }
        Live::Vehicle => vec![
            entry("Spawn a vehicle", "Every vehicle the engine found in your game, by class.", Shown::Opens(Live::VehicleClasses, eng::vehicles().len().to_string()), Run::Open(Live::VehicleClasses)),
            button("Repair", "Your vehicle as new.", Cmd::VehicleRepairSilent),
            toggle("Vehicle god mode", "Your vehicle takes no damage.", hook::LOOP_VEH_GOD, Some(Cmd::SetVehicleGodMode)),
            toggle("Auto repair", "Damage is repaired as it happens.", hook::LOOP_VEH_AUTO_REPAIR, None),
            toggle("Infinite fuel", "The tank never empties.", hook::LOOP_VEH_INF_FUEL, None),
            button("Refill fuel", "A full tank.", Cmd::RefillVehicleFuel),
            button("Max upgrades", "Every upgrade your vehicle can take.", Cmd::MaxUpgradeVehicle),
            button("Wash", "Your vehicle cleaned.", Cmd::SuperWashVehicle),
            button("Flip upright", "Back on its wheels.", Cmd::FlipVehicleUpright),
            toggle("Rainbow paint", "The paint cycles through colours.", hook::LOOP_VEH_RAINBOW, None),
            button("Into the nearest vehicle", "You are put in the nearest vehicle.", Cmd::TeleportIntoNearestVehicle),
            button("Delete this vehicle", "The vehicle you are in is removed.", Cmd::DeleteCurrentVehicle),
        ],
        Live::VehicleClasses => {
            let all = eng::vehicles();
            let classes = groups(all.iter().map(|v| v.category.clone()));
            if classes.is_empty() {
                return vec![waiting("No vehicles listed yet")];
            }
            classes
                .iter()
                .enumerate()
                .map(|(i, class)| {
                    let n = all.iter().filter(|v| group_of(&v.category) == class).count();
                    entry(class.clone(), "Open the class.", Shown::Opens(Live::Vehicles(i as u16), n.to_string()), Run::Open(Live::Vehicles(i as u16)))
                })
                .collect()
        }
        Live::Vehicles(class) => {
            let all = eng::vehicles();
            let classes = groups(all.iter().map(|v| v.category.clone()));
            let Some(class) = classes.get(usize::from(class)) else { return vec![waiting("No vehicles listed yet")] };
            let mut list: Vec<_> = all.iter().filter(|v| group_of(&v.category) == class).collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list.into_iter()
                .map(|v| {
                    let name = if v.name.is_empty() { v.model_name.clone() } else { v.name.clone() };
                    let mut e = entry(
                        name,
                        "Spawned in front of you, with you in the driver's seat.",
                        Shown::Button,
                        Run::Do(Cmd::SpawnVehicleHash64 { hash64: v.hash64, keep_prev: false, warp_inside: true, disable_alarm: true }),
                    );
                    e.key = v.hash64;
                    e
                })
                .collect()
        }
        Live::Weapons => vec![
            entry("Give a weapon", "Every weapon the engine found in your game, by kind.", Shown::Opens(Live::WeaponClasses, eng::weapons().len().to_string()), Run::Open(Live::WeaponClasses)),
            toggle("Infinite ammo", "Ammo never runs out.", hook::LOOP_INF_AMMO, Some(Cmd::SetWeaponInfAmmo)),
            toggle("No reload", "The clip never empties.", hook::LOOP_NO_RELOAD, Some(Cmd::SetWeaponNoReload)),
            toggle("One-hit kill", "Everything you hit goes down.", hook::LOOP_ONE_HIT_KILL, Some(Cmd::SetOneHitKill)),
            toggle("Explosive ammo", "Bullets explode where they hit.", hook::LOOP_EXPLOSIVE_AMMO, None),
            toggle("Fire ammo", "Bullets set fire to what they hit.", hook::LOOP_FIRE_AMMO, None),
            toggle("Explosive melee", "Punches explode.", hook::LOOP_EXPLOSIVE_MELEE, None),
            toggle("No weapon wear", "Weapons never degrade.", hook::LOOP_NO_WEP_DEGRADATION, Some(Cmd::SetWeaponNeverDegrade)),
            button("Refill all ammo", "Every weapon's ammo full.", Cmd::RefillAllAmmo),
            button("Remove all weapons", "Your weapons are taken away.", Cmd::RemoveAllWeapons),
        ],
        Live::WeaponClasses => {
            let all = eng::weapons();
            let classes = groups(all.iter().map(|w| w.category.clone()));
            if classes.is_empty() {
                return vec![waiting("No weapons listed yet")];
            }
            classes
                .iter()
                .enumerate()
                .map(|(i, class)| {
                    let n = all.iter().filter(|w| group_of(&w.category) == class).count();
                    entry(class.clone(), "Open the kind.", Shown::Opens(Live::WeaponsOf(i as u16), n.to_string()), Run::Open(Live::WeaponsOf(i as u16)))
                })
                .collect()
        }
        Live::WeaponsOf(class) => {
            let all = eng::weapons();
            let classes = groups(all.iter().map(|w| w.category.clone()));
            let Some(class) = classes.get(usize::from(class)) else { return vec![waiting("No weapons listed yet")] };
            let mut list: Vec<_> = all.iter().filter(|w| group_of(&w.category) == class).collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list.into_iter()
                .map(|w| {
                    let name = if w.name.is_empty() { w.model_name.clone() } else { w.name.clone() };
                    let give = Cmd::GiveWeapon { hash32: w.hash32, award_hash32: w.award_hash32, ammo_award_hash32: w.ammo_award_hash32, equip: true };
                    let mut e = entry(name, "Given to you with full ammo, and equipped.", Shown::Button, Run::Both(give, Cmd::InstantRefillWeaponAmmo));
                    e.key = u64::from(w.hash32);
                    e
                })
                .collect()
        }
        Live::World => {
            let weathers = eng::weathers();
            let weather = weathers.get(l.weather).map_or_else(|| format!("#{}", l.weather), |w| w.name.clone());
            vec![
                entry("Hour", "Left and Right set the time of day.", Shown::Choice(format!("{:02}:00", l.hour)), Run::Step(Stepper::Hour)),
                entry("Freeze the clock", "The time of day stops.", Shown::Toggle(l.clock_frozen), Run::Step(Stepper::FreezeClock)),
                entry("Weather", "Left and Right change the weather now.", Shown::Choice(weather), Run::Step(Stepper::Weather)),
                entry("Lock the weather", "The weather chosen above stays.", Shown::Toggle(l.weather_lock), Run::Step(Stepper::WeatherLock)),
                button("Next weather", "The game's own next weather.", Cmd::CycleWeather),
                entry("Gravity", "Left and Right change the world's gravity.", Shown::Choice(GRAVITY[l.gravity].0.into()), Run::Step(Stepper::Gravity)),
                entry("Traffic", "How many vehicles are on the road.", Shown::Choice(DENSITY[l.traffic].0.into()), Run::Step(Stepper::Traffic)),
                entry("Pedestrians", "How many people are on the street.", Shown::Choice(DENSITY[l.crowd].0.into()), Run::Step(Stepper::Crowd)),
            ]
        }
        Live::Teleport => {
            let all = eng::locations();
            let mut out = vec![button("To the map waypoint", "Set a waypoint on the map first.", Cmd::TeleportToWaypointSafe)];
            for (i, group) in groups(all.iter().map(|p| p.category.clone())).iter().enumerate() {
                let n = all.iter().filter(|p| group_of(&p.category) == group).count();
                out.push(entry(group.clone(), "Places to go to.", Shown::Opens(Live::Places(i as u16), n.to_string()), Run::Open(Live::Places(i as u16))));
            }
            out
        }
        Live::Places(group) => {
            let all = eng::locations();
            let names = groups(all.iter().map(|p| p.category.clone()));
            let Some(group) = names.get(usize::from(group)) else { return vec![waiting("No places listed")] };
            all.iter()
                .filter(|p| group_of(&p.category) == group)
                .map(|p| {
                    let about = if p.desc.is_empty() { "You are put there.".to_owned() } else { p.desc.clone() };
                    let mut e = entry(p.name.clone(), about, Shown::Button, Run::Do(Cmd::Teleport([p.x, p.y, p.z])));
                    e.key = u64::from(p.x.to_bits()) << 32 | u64::from(p.y.to_bits());
                    e
                })
                .collect()
        }
        Live::Character => {
            let lead = l.lead.min(1);
            let looks = protag_swap::looks_count(lead);
            vec![
                entry("Character swap", "On: the choices below are applied. Off: the story's own characters.", Shown::Toggle(!protag_swap::restore()), Run::Swap(Swap::Enabled)),
                entry("Change", "Which of the two leads the rows below change.", Shown::Choice(LEADS[lead].into()), Run::Step(Stepper::Lead)),
                entry("Plays as", "Left and Right step through the story's characters.", Shown::Choice(protag_swap::character(lead).name.into()), Run::Step(Stepper::Character)),
                entry(
                    "Look",
                    "Left and Right step through that character's outfits.",
                    Shown::Choice(if looks == 0 { format!("{}", protag_swap::look(lead) + 1) } else { format!("{} of {looks}", protag_swap::look(lead) + 1) }),
                    Run::Step(Stepper::Look),
                ),
                entry("Lucia and Jason trade places", "Each lead plays as the other.", Shown::Toggle(protag_swap::swap_places()), Run::Swap(Swap::Places)),
                entry("Back to the story's characters", "Both leads as the story has them.", Shown::Button, Run::Swap(Swap::Reset)),
            ]
        }
        Live::Clothing => {
            let mut out = vec![button("Random outfit", "A random outfit from your character's wardrobe.", Cmd::RandomizePlayerWardrobe)];
            for (slot, name) in SLOTS.iter().enumerate() {
                out.push(entry(*name, "Left and Right step this part of the outfit.", Shown::Choice("< >".into()), Run::Step(Stepper::Slot(slot as u8))));
            }
            out.push(button("Clean clothes", "Blood and dirt removed.", Cmd::CleanPedDamage));
            out
        }
        Live::Engine => {
            let (line, _) = state_line();
            let s = eng::status();
            let info = |label: &str, value: String, about: &str| entry(label, about, Shown::Info(value), Run::Nothing);
            vec![
                info("Engine", line, "Attached means the engine found game build 1.0.2.1 and hooked its main tick."),
                info("Addresses", s.rva_count.to_string(), "Entries of the address table that are filled in."),
                info("Game image", if s.title_base == 0 { "not found".into() } else { format!("{:#x}", s.title_base) }, "Where the game's image is loaded."),
                info("Ticks", s.ticks.to_string(), "Main-thread ticks the engine has run; it stands still while the game is paused or loading."),
                info("Vehicles", s.vehicle_count.to_string(), "Vehicles the engine found in the game."),
                info("Weapons", s.weapon_count.to_string(), "Weapons the engine found in the game."),
                info("Places", s.location_count.to_string(), "Named places to teleport to."),
                info("Active", s.active_cheats.to_string(), "Toggles that are on."),
            ]
        }
    }
}

fn waiting(label: &str) -> Entry {
    entry(label, "The engine lists these once it is attached and you are in the world.", Shown::Info(String::new()), Run::Nothing)
}

fn thousands(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What pressing a row came to.
pub(super) enum Done {
    Note(String),
    Open(Live),
}

fn queued(cmd: Cmd, label: &str) -> String {
    if eng::enqueue(cmd) { format!("{label}: done.") } else { format!("{label}: the engine's queue is full; try again.") }
}

fn step(i: usize, by: i32, n: usize) -> usize {
    (i as i64 + i64::from(by)).rem_euclid(n.max(1) as i64) as usize
}

/// Does row `index` of `page` (`key` its [`Entry::key`] when drawn): `dir`
/// is Left (-1) or Right (1), `confirm` Enter or A.
pub(super) fn run(page: Live, index: usize, key: u64, dir: i32, confirm: bool, l: &mut Local) -> Done {
    let list = entries(page, l);
    let Some(e) = list.get(index).filter(|e| e.key == key) else {
        return Done::Note("The list changed; choose again.".into());
    };
    let by = if dir != 0 { dir } else { 1 };
    match e.run {
        Run::Nothing => return Done::Note(String::new()),
        Run::Open(p) if confirm => return Done::Open(p),
        Run::Open(_) => return Done::Note(String::new()),
        // The swap keeps its own settings and needs no attached engine.
        Run::Swap(what) => {
            return Done::Note(match what {
                Swap::Enabled => {
                    let on = protag_swap::restore();
                    protag_swap::set_enabled(on);
                    format!("Character swap {}.", if on { "on" } else { "off" })
                }
                Swap::Places => format!("Trade places {}.", if protag_swap::toggle_swap_places() { "on" } else { "off" }),
                Swap::Reset => {
                    protag_swap::reset_both_to_default();
                    "Both leads are the story's own again.".into()
                }
            });
        }
        Run::Step(Stepper::Lead) => {
            l.lead = step(l.lead, by, 2);
            return Done::Note(String::new());
        }
        Run::Step(Stepper::Account) => {
            l.account = step(usize::from(l.account), by, ACCOUNTS.len()) as u8;
            return Done::Note(String::new());
        }
        Run::Step(Stepper::Character) => return Done::Note(format!("{} plays as {}.", LEADS[l.lead.min(1)], protag_swap::cycle_character(l.lead, by))),
        Run::Step(Stepper::Look) => {
            return Done::Note(match protag_swap::cycle_look(l.lead, by) {
                Some((look, of)) => format!("Look {} of {of}.", look + 1),
                None => "Choose a character first: the lead's own looks are the story's.".into(),
            });
        }
        _ => {}
    }
    if !attached() {
        return Done::Note("The engine is not attached yet: load into the world, and see Settings, Engine status.".into());
    }
    Done::Note(match e.run {
        Run::Loop(bit, with) => {
            let on = !eng::is_loop(bit);
            eng::set_loop(bit, on);
            if let Some(with) = with {
                // Never wanted clears the level when it goes on only.
                if bit != hook::LOOP_NEVER_WANTED || on {
                    eng::enqueue(with(on));
                }
            }
            if bit == hook::LOOP_NEVER_WANTED && on {
                l.wanted = 0;
            }
            format!("{} {}.", e.label, if on { "on" } else { "off" })
        }
        Run::LoopEx(bit, with) => {
            let on = !eng::is_loop_ex(bit);
            eng::set_loop_ex(bit, on);
            eng::enqueue(with(on));
            format!("{} {}.", e.label, if on { "on" } else { "off" })
        }
        Run::Do(_) | Run::Both(..) if !confirm => String::new(),
        Run::Do(cmd) => queued(cmd, &e.label),
        Run::Both(first, then) => {
            eng::enqueue(first);
            queued(then, &e.label)
        }
        Run::Step(s) => match s {
            Stepper::Hour => {
                l.hour = (l.hour + by).rem_euclid(24);
                queued(Cmd::SetClockTime { hour: l.hour, minute: 0, second: 0 }, "Hour")
            }
            Stepper::FreezeClock => {
                l.clock_frozen = !l.clock_frozen;
                queued(Cmd::SetClockPaused(l.clock_frozen), if l.clock_frozen { "Clock frozen" } else { "Clock running" })
            }
            Stepper::Weather | Stepper::WeatherLock => {
                let weathers = eng::weathers();
                if matches!(s, Stepper::Weather) {
                    l.weather = step(l.weather, by, weathers.len().max(12));
                } else {
                    l.weather_lock = !l.weather_lock;
                }
                let id = weathers.get(l.weather).map_or(l.weather as i32, |w| w.id);
                queued(Cmd::ForceWeather { prev: id, next: id, interp: 0.0, lock: l.weather_lock }, "Weather")
            }
            Stepper::Wanted => {
                l.wanted = (l.wanted + by).rem_euclid(7);
                if l.wanted > 0 {
                    eng::set_loop(hook::LOOP_NEVER_WANTED, false);
                }
                queued(Cmd::SetWantedLevel(l.wanted), "Wanted level")
            }
            Stepper::Gravity => {
                l.gravity = step(l.gravity, by, GRAVITY.len());
                queued(Cmd::SetWorldGravity(GRAVITY[l.gravity].1), "Gravity")
            }
            Stepper::Traffic => {
                l.traffic = step(l.traffic, by, DENSITY.len());
                queued(Cmd::SetVehDensity(DENSITY[l.traffic].1), "Traffic")
            }
            Stepper::Crowd => {
                l.crowd = step(l.crowd, by, DENSITY.len());
                queued(Cmd::SetPedDensity(DENSITY[l.crowd].1), "Pedestrians")
            }
            Stepper::Slot(slot) => queued(Cmd::SetPedWardrobeSlot { slot, delta: by }, SLOTS[usize::from(slot).min(5)]),
            Stepper::Lead | Stepper::Account | Stepper::Character | Stepper::Look => String::new(),
        },
        Run::Nothing | Run::Open(_) | Run::Swap(_) => String::new(),
    })
}

/// Every toggle of the engine's off, for "All off".
pub(super) fn all_off(l: &mut Local) {
    if started().get().is_none_or(|r| r.is_err()) {
        return;
    }
    for (bit, with) in [
        (hook::LOOP_PLAYER_GOD, Some(Cmd::SetPlayerGodMode as fn(bool) -> Cmd)),
        (hook::LOOP_NO_RAGDOLL, Some(Cmd::SetPedNoRagdoll)),
        (hook::LOOP_SEATBELT, Some(Cmd::SetSeatbelt)),
        (hook::LOOP_INVISIBLE, Some(Cmd::SetPlayerInvisible)),
        (hook::LOOP_IGNORED_BY_ALL, Some(Cmd::SetIgnoredByAll)),
        (hook::LOOP_VEH_GOD, Some(Cmd::SetVehicleGodMode)),
        (hook::LOOP_INF_AMMO, Some(Cmd::SetWeaponInfAmmo)),
        (hook::LOOP_NO_RELOAD, Some(Cmd::SetWeaponNoReload)),
        (hook::LOOP_ONE_HIT_KILL, Some(Cmd::SetOneHitKill)),
        (hook::LOOP_NO_WEP_DEGRADATION, Some(Cmd::SetWeaponNeverDegrade)),
        (hook::LOOP_NEVER_WANTED, None),
        (hook::LOOP_INF_STAMINA, None),
        (hook::LOOP_SUPER_JUMP, None),
        (hook::LOOP_SUPER_RUN, None),
        (hook::LOOP_SUPER_SWIM, None),
        (hook::LOOP_NEVER_DROWN, None),
        (hook::LOOP_VEH_AUTO_REPAIR, None),
        (hook::LOOP_VEH_INF_FUEL, None),
        (hook::LOOP_VEH_RAINBOW, None),
        (hook::LOOP_EXPLOSIVE_AMMO, None),
        (hook::LOOP_FIRE_AMMO, None),
        (hook::LOOP_EXPLOSIVE_MELEE, None),
    ] {
        if eng::is_loop(bit) {
            eng::set_loop(bit, false);
            if let Some(with) = with {
                eng::enqueue(with(false));
            }
        }
    }
    if eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS) {
        eng::set_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS, false);
        eng::enqueue(Cmd::SetUnlockCashCaps(false));
    }
    if l.clock_frozen {
        l.clock_frozen = false;
        eng::enqueue(Cmd::SetClockPaused(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_grouped_in_thousands() {
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(10_000_000), "10,000,000");
        assert_eq!(thousands(999), "999");
    }

    #[test]
    fn groups_are_sorted_distinct_and_named() {
        let g = groups(["Sports", "", "Bikes", "Sports", " "].into_iter().map(str::to_owned));
        assert_eq!(g, ["Bikes", "Other", "Sports"]);
        assert_eq!(group_of(""), "Other");
        assert_eq!(group_of("Bikes"), "Bikes");
    }

    /// Before the engine is started every live page says so, and a press
    /// does nothing to the game.
    #[test]
    fn pages_say_the_engine_is_not_started_and_presses_do_nothing() {
        let mut l = Local::default();
        for page in Live::MAIN.into_iter().chain([Live::Engine]) {
            let rows = entries(page, &l);
            assert_eq!(rows.len(), 1, "{page:?}");
            assert!(matches!(rows[0].show, Shown::Info(_)), "{page:?}");
            assert!(matches!(run(page, 0, rows[0].key, 0, true, &mut l), Done::Note(n) if n.is_empty()), "{page:?}");
        }
        assert!(matches!(run(Live::Player, 7, 1, 0, true, &mut l), Done::Note(n) if n.contains("changed")));
    }

    #[test]
    fn the_tables_the_engine_reads_are_json_with_the_build_check_addresses() {
        for key in ["\"main_tick_callsite\"", "\"main_tick_orig_target\"", "\"local_player_ped\""] {
            assert!(RVAS.contains(key), "{key}");
        }
        assert!(NAMES.trim_start().starts_with('{') && NAMES.trim_end().ends_with('}'));
    }
}
