//! The menu's pages over the game: rows that drive the vendored trainer
//! engine (`third_party/m0-trainer-engine`, M0 Mod Menu's,
//! GPL-3.0-or-later).
//!
//! The engine knows the game's addresses for one build (1.0.2.1), checks
//! the loaded game against them, hooks the game's main tick and runs
//! what is queued here on the game's own main thread: a game function
//! called from any other thread faults. This module lists rows and queues
//! commands; what it reads of the game it reads from what the engine keeps
//! ([`Real`]), with reads Windows checks first.
//!
//! The engine is started the first time the menu opens, not with the game,
//! so a run in which the menu stays shut is a run without it.
//! `LARP_NO_MENU_ENGINE=1` keeps it from starting at all.

use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use m0_trainer_engine as eng;
use m0_trainer_engine::hook;
use m0_trainer_engine::{MainThreadCmd as Cmd, protag_swap};

use super::actions::{Actions, Facts, Game, Lead, Mark, Outcome, Session, dollars};
use super::prefs::{DEPOSITS, Fav, FavKind, MOST_FAVORITES, Prefs};

/// The engine's address table and names, written beside the menu's files
/// for the engine to read (it takes a folder, not text).
const RVAS: &str = include_str!("../../../../third_party/m0-trainer-engine/assets/rvas.json");
const NAMES: &str = include_str!("../../../../third_party/m0-trainer-engine/assets/names.json");
/// The folder of the engine's files, in the menu's.
const FOLDER: &str = "menu-engine";

/// A page over the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Live {
    /// The first page: the one-press actions and the pages.
    Home,
    Player,
    Money,
    Wardrobe,
    /// The outfits of the character (or of whom the Wardrobe says).
    Outfits,
    /// The looks saved.
    Looks,
    Vehicle,
    /// The classes of the vehicles that can be spawned.
    VehicleClasses,
    /// The vehicles of one class, by its place in the sorted classes.
    Vehicles(u16),
    /// The vehicles the search found.
    VehicleSearch,
    Weapons,
    WeaponClasses,
    WeaponsOf(u16),
    World,
    Teleport,
    /// The places of one group, by its place in the sorted groups.
    Places(u16),
    Character,
    Favorites,
    Engine,
}

impl Live {
    /// The pages the first page lists, in its order.
    pub(super) const PAGES: [Live; 8] =
        [Live::Player, Live::Money, Live::Wardrobe, Live::Vehicle, Live::Weapons, Live::Teleport, Live::World, Live::Favorites];

    pub(super) fn title(self) -> &'static str {
        match self {
            Live::Home => "Chocolate Menu",
            Live::Player => "Player",
            Live::Money => "Money & Banking",
            Live::Wardrobe => "Wardrobe",
            Live::Outfits => "Outfits",
            Live::Looks => "Saved Looks",
            Live::Vehicle => "Vehicles",
            Live::VehicleClasses => "Spawn Vehicle",
            Live::Vehicles(_) => "Spawn Vehicle",
            Live::VehicleSearch => "Vehicle Search",
            Live::Weapons => "Weapons",
            Live::WeaponClasses => "Give Weapon",
            Live::WeaponsOf(_) => "Give Weapon",
            Live::World => "World & Weather",
            Live::Teleport => "Teleport",
            Live::Places(_) => "Places",
            Live::Character => "Character Swap",
            Live::Favorites => "Favorites",
            Live::Engine => "Engine Status",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Live::Player => "Health, stamina, god mode, Never Wanted, super jump and run.",
            Live::Money => "The BuckMe bank balance and pocket cash, deposits of any amount.",
            Live::Wardrobe => "Outfits worn at once, saved looks, Restore Original.",
            Live::Vehicle => "Spawn, duplicate, repair, paint, upgrades, fuel.",
            Live::Weapons => "Give any weapon, ammo, no reload.",
            Live::Teleport => "To your map waypoint, or to a named place.",
            Live::World => "Time of day, weather, gravity, traffic, game speed.",
            Live::Favorites => "The vehicles, weapons, places and outfits you marked (Tab, or Y on a pad).",
            _ => "",
        }
    }
}

/// Whose outfits the Wardrobe lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Whose {
    /// The character played, as read from the game.
    #[default]
    Current,
    Lucia,
    Jason,
    Everyone,
}

impl Whose {
    const ALL: [Whose; 4] = [Whose::Current, Whose::Lucia, Whose::Jason, Whose::Everyone];

    fn name(self) -> &'static str {
        match self {
            Whose::Current => "current character",
            Whose::Lucia => "Lucia",
            Whose::Jason => "Jason",
            Whose::Everyone => "everyone",
        }
    }
}

/// What the menu remembers for the rows that step through values (not
/// saved: the game starts each run as its save has it).
#[derive(Debug, Clone)]
pub(super) struct Local {
    hour: i32,
    clock_frozen: bool,
    weather: usize,
    weather_lock: bool,
    wanted: i32,
    gravity: usize,
    traffic: usize,
    crowd: usize,
    lead: usize,
    whose: Whose,
    /// The outfit asked for last (the game may not have read it back yet).
    outfit: Option<u32>,
    paint: usize,
    /// What the vehicle search looks for.
    pub search: String,
}

impl Default for Local {
    fn default() -> Local {
        Local {
            hour: 12,
            clock_frozen: false,
            weather: 0,
            weather_lock: false,
            wanted: 0,
            gravity: 0,
            traffic: 2,
            crowd: 2,
            lead: 0,
            whose: Whose::Current,
            outfit: None,
            paint: 0,
            search: String::new(),
        }
    }
}

const GRAVITY: [(&str, f32); 5] = [("Normal", 1.0), ("Moon", 0.16), ("Low", 0.4), ("Zero", 0.0), ("Heavy", 2.0)];
const DENSITY: [(&str, f32); 5] = [("None", 0.0), ("Half", 0.5), ("Normal", 1.0), ("Double", 2.0), ("Triple", 3.0)];
const LEADS: [&str; 2] = ["Lucia", "Jason"];
const SLOTS: [&str; 6] = ["Slot 1", "Slot 2", "Slot 3", "Slot 4", "Slot 5", "Slot 6"];
const PAINTS: [(&str, [u8; 3]); 10] = [
    ("Chocolate", [74, 44, 26]),
    ("Black", [8, 8, 10]),
    ("White", [240, 240, 240]),
    ("Silver", [150, 156, 164]),
    ("Red", [200, 24, 30]),
    ("Orange", [240, 120, 20]),
    ("Yellow", [240, 204, 40]),
    ("Green", [30, 150, 70]),
    ("Blue", [30, 80, 200]),
    ("Pink", [240, 90, 170]),
];

/// A flag the engine keeps applying while it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Flag {
    Loop(u64),
    Ex(u64),
}

/// A vehicle the game lists for spawning.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Vehicle {
    pub name: String,
    pub model: String,
    pub class: String,
    pub hash64: u64,
}

/// The game as the pages need it: [`Game`], and what the engine lists.
pub(super) trait World: Game {
    fn flag(&self, flag: Flag) -> bool;
    fn set_flag(&mut self, flag: Flag, on: bool);
    fn vehicles(&self) -> Vec<Vehicle>;
    /// Outfits: handle, name, and whose ("F", "M", "U").
    fn outfits(&self) -> Vec<(u32, String, String)>;
}

/// What a row shows on its right.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shown {
    Button,
    Toggle(bool),
    /// A value Left and Right step.
    Choice(String),
    /// A value typed.
    Typed(String),
    Opens(Live, String),
    Info(String),
}

/// What is typed into a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    /// A deposit's amount: digits.
    Amount,
    /// The vehicle search: letters and digits.
    Search,
}

/// What a row does.
#[derive(Clone)]
enum Run {
    Nothing,
    Open(Live),
    /// A flag, and the command that goes with its change.
    Toggle(Flag, Option<fn(bool) -> Cmd>),
    /// A command with nothing to read back.
    Do(Cmd),
    /// Two commands, in order.
    Both(Cmd, Cmd),
    Step(Stepper),
    /// Something of the character swap's, which is called, not queued.
    Swap(Swap),
    Type(Field),
    Deposit,
    DepositAmount,
    Pocket,
    OutfitStep,
    Outfit(u32),
    RestoreOutfit,
    SaveLook,
    Look(String),
    SpawnChosen,
    Spawn(u64),
    Duplicate,
    EnterAfter,
    ClearWanted,
    AllOff,
    MaxUpgrades,
    Paint,
    SavePlace,
    Favorite(Fav),
}

#[derive(Clone, Copy)]
enum Stepper {
    Hour,
    FreezeClock,
    Weather,
    WeatherLock,
    Wanted,
    Gravity,
    Traffic,
    Crowd,
    Lead,
    Character,
    Look,
    Whose,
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
    /// What Tab (Y on a pad) marks as a favorite.
    pub fav: Option<Fav>,
    run: Run,
}

fn key_of(label: &str) -> u64 {
    label.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

fn entry(label: impl Into<String>, about: impl Into<String>, show: Shown, run: Run) -> Entry {
    let label = label.into();
    Entry { key: key_of(&label), label, about: about.into(), show, fav: None, run }
}

fn button(label: &str, about: &str, cmd: Cmd) -> Entry {
    entry(label, about, Shown::Button, Run::Do(cmd))
}

fn opens(page: Live, count: impl Into<String>) -> Entry {
    entry(page.title(), page.about(), Shown::Opens(page, count.into()), Run::Open(page))
}

fn waiting(label: &str) -> Entry {
    entry(label, "The game lists these once you are in the world.", Shown::Info(String::new()), Run::Nothing)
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

/// An offset of the engine's address table, by its key (`"key": "0x.."`).
fn offset(key: &str) -> u64 {
    let Some(at) = RVAS.find(&format!("\"{key}\"")) else { return 0 };
    let rest = &RVAS[at + key.len() + 2..];
    let Some(value) = rest.split('"').nth(1) else { return 0 };
    u64::from_str_radix(value.trim_start_matches("0x"), 16).unwrap_or(0)
}

/// The model (its 64-bit hash) of the entity at `entity`, read as the
/// engine reads a character's: none if a read fails.
fn model_of(entity: u64) -> u64 {
    static OFFSETS: OnceLock<(u64, u64)> = OnceLock::new();
    let (info, hash) = *OFFSETS.get_or_init(|| (offset("entity_model_info_off"), offset("model_info_hash64_off")));
    if entity < 0x10000 || info == 0 || hash == 0 {
        return 0;
    }
    eng::trainer::safe_read::<u64>(entity.wrapping_add(info) as usize)
        .filter(|&mi| mi > 0x10000)
        .and_then(|mi| eng::trainer::safe_read::<u64>(mi.wrapping_add(hash) as usize))
        .unwrap_or(0)
}

/// The game, through the engine.
pub(super) struct Real;

/// The tick count seen last and when it last moved; when the game was
/// last asked to read its state anew.
static WATCH: Mutex<(u64, Option<Instant>, Option<Instant>)> = Mutex::new((0, None, None));
/// The game's tick is taken to stand still after this long without one.
const STILL: Duration = Duration::from_secs(2);
/// The game is asked to read its state anew this often while the menu looks.
const PROBE: Duration = Duration::from_secs(1);

impl Game for Real {
    fn facts(&mut self) -> Facts {
        let session = |s| Facts { session: s, ..Facts::default() };
        if !allowed() {
            return session(Session::Off);
        }
        match started().get() {
            None => return session(Session::NotStarted("it starts when the menu first opens".into())),
            Some(Err(e)) => return session(Session::NotStarted(e.clone())),
            Some(Ok(())) => {}
        }
        eng::poll_telemetry_if_due();
        let s = eng::status();
        if !s.attached {
            return session(Session::Searching(s.status_note));
        }
        let now = Instant::now();
        let (moving, probe) = {
            let mut w = WATCH.lock().unwrap_or_else(|e| e.into_inner());
            if w.0 != s.ticks {
                // The first count seen says nothing of whether it moves.
                let seen_before = w.0 != 0;
                w.0 = s.ticks;
                if seen_before {
                    w.1 = Some(now);
                }
            }
            let moving = w.1.is_some_and(|at| now.duration_since(at) < STILL);
            let probe = moving && w.2.is_none_or(|at| now.duration_since(at) >= PROBE);
            if probe {
                w.2 = Some(now);
            }
            (moving, probe)
        };
        let ready = moving && hook::live_player_ready() && s.world.ped_ptr > 0x10000;
        if ready && probe {
            // Read on the game's thread: the outfit worn, the wanted state,
            // the cash.
            eng::enqueue(Cmd::ProbeRefreshDiag { check_weapon_hash: 0 });
            eng::enqueue(Cmd::RefreshCashBalances);
        }
        let d = hook::live_diag_snapshot();
        static WANTED: OnceLock<u64> = OnceLock::new();
        let wanted_at = *WANTED.get_or_init(|| offset("wanted_level_off"));
        let wanted = (d.wanted_comp > 0x10000 && wanted_at != 0)
            .then(|| eng::trainer::safe_read::<i32>(d.wanted_comp.wrapping_add(wanted_at) as usize))
            .flatten()
            .filter(|n| (0..=6).contains(n));
        let vehicle = if s.world.in_vehicle && s.world.current_veh_ptr > 0x10000 { s.world.current_veh_ptr } else { 0 };
        let lead = match model_of(s.world.ped_ptr) {
            0 => None,
            m if m == eng::custom_chars::default_model_hash_for_mp_type(1) => Some(Lead::Lucia),
            m if m == eng::custom_chars::default_model_hash_for_mp_type(0) => Some(Lead::Jason),
            _ => None,
        };
        Facts {
            session: if ready { Session::Ready } else { Session::Loading },
            ticks: s.ticks,
            bank: d.cash_wallet,
            pocket: d.cash_pocket,
            wanted,
            vehicle,
            vehicle_model: model_of(vehicle),
            spawned: d.last_spawned_veh,
            spawns: hook::spawn_success_count(),
            spawn_pending: hook::has_pending_spawn(),
            outfit: hook::active_outfit_handle(),
            lead,
        }
    }

    fn send(&mut self, cmd: Cmd) -> bool {
        eng::enqueue(cmd)
    }
}

impl World for Real {
    fn flag(&self, flag: Flag) -> bool {
        match flag {
            Flag::Loop(bit) => eng::is_loop(bit),
            Flag::Ex(bit) => eng::is_loop_ex(bit),
        }
    }

    fn set_flag(&mut self, flag: Flag, on: bool) {
        match flag {
            Flag::Loop(bit) => eng::set_loop(bit, on),
            Flag::Ex(bit) => eng::set_loop_ex(bit, on),
        }
    }

    fn vehicles(&self) -> Vec<Vehicle> {
        eng::vehicles()
            .into_iter()
            .map(|v| Vehicle { name: if v.name.is_empty() { v.model_name.clone() } else { v.name }, model: v.model_name, class: v.category, hash64: v.hash64 })
            .collect()
    }

    fn outfits(&self) -> Vec<(u32, String, String)> {
        eng::live_or_catalog_outfits()
    }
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

/// The toggles, and the command that goes with each one's change.
const TOGGLES: [(Flag, Option<fn(bool) -> Cmd>); 23] = [
    (Flag::Loop(hook::LOOP_PLAYER_GOD), Some(Cmd::SetPlayerGodMode)),
    (Flag::Loop(hook::LOOP_NO_RAGDOLL), Some(Cmd::SetPedNoRagdoll)),
    (Flag::Loop(hook::LOOP_SEATBELT), Some(Cmd::SetSeatbelt)),
    (Flag::Loop(hook::LOOP_INVISIBLE), Some(Cmd::SetPlayerInvisible)),
    (Flag::Loop(hook::LOOP_IGNORED_BY_ALL), Some(Cmd::SetIgnoredByAll)),
    (Flag::Loop(hook::LOOP_VEH_GOD), Some(Cmd::SetVehicleGodMode)),
    (Flag::Loop(hook::LOOP_INF_AMMO), Some(Cmd::SetWeaponInfAmmo)),
    (Flag::Loop(hook::LOOP_NO_RELOAD), Some(Cmd::SetWeaponNoReload)),
    (Flag::Loop(hook::LOOP_ONE_HIT_KILL), Some(Cmd::SetOneHitKill)),
    (Flag::Loop(hook::LOOP_NO_WEP_DEGRADATION), Some(Cmd::SetWeaponNeverDegrade)),
    (Flag::Loop(hook::LOOP_NEVER_WANTED), None),
    (Flag::Loop(hook::LOOP_INF_STAMINA), None),
    (Flag::Loop(hook::LOOP_SUPER_JUMP), None),
    (Flag::Loop(hook::LOOP_SUPER_RUN), None),
    (Flag::Loop(hook::LOOP_SUPER_SWIM), None),
    (Flag::Loop(hook::LOOP_NEVER_DROWN), None),
    (Flag::Loop(hook::LOOP_VEH_AUTO_REPAIR), None),
    (Flag::Loop(hook::LOOP_VEH_INF_FUEL), None),
    (Flag::Loop(hook::LOOP_VEH_RAINBOW), None),
    (Flag::Loop(hook::LOOP_EXPLOSIVE_AMMO), None),
    (Flag::Loop(hook::LOOP_FIRE_AMMO), None),
    (Flag::Loop(hook::LOOP_EXPLOSIVE_MELEE), None),
    (Flag::Ex(hook::LOOP_EX_UNLOCK_CASH_CAPS), Some(Cmd::SetUnlockCashCaps)),
];

fn toggle(g: &dyn World, label: &str, about: &str, bit: u64) -> Entry {
    let flag = Flag::Loop(bit);
    let with = TOGGLES.iter().find(|t| t.0 == flag).and_then(|t| t.1);
    entry(label, about, Shown::Toggle(g.flag(flag)), Run::Toggle(flag, with))
}

/// How many toggles are on (the frozen clock among them).
pub(super) fn toggles_on(g: &dyn World, l: &Local) -> usize {
    TOGGLES.iter().filter(|t| g.flag(t.0)).count() + usize::from(l.clock_frozen)
}

/// The outfits listed for `whose`, by name.
fn outfits_of(g: &dyn World, f: &Facts, whose: Whose) -> Vec<(u32, String)> {
    let lead = match whose {
        Whose::Current => f.lead,
        Whose::Lucia => Some(Lead::Lucia),
        Whose::Jason => Some(Lead::Jason),
        Whose::Everyone => None,
    };
    let mut out: Vec<(u32, String)> =
        g.outfits().into_iter().filter(|o| o.0 != 0 && lead.is_none_or(|l| l.wears(&o.2))).map(|o| (o.0, o.1)).collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    out
}

/// The vehicles Left and Right step through on the first page: the
/// favorites the game lists, or every vehicle, by name.
fn spawn_choices(g: &dyn World, p: &Prefs) -> Vec<(u64, String)> {
    let mut all: Vec<(u64, String)> = g.vehicles().into_iter().map(|v| (v.hash64, v.name)).collect();
    all.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let favorites: Vec<(u64, String)> =
        all.iter().filter(|v| p.favorites.iter().any(|f| f.kind == FavKind::Vehicle && f.key == v.0)).cloned().collect();
    if favorites.is_empty() { all } else { favorites }
}

fn matches(v: &Vehicle, search: &str) -> bool {
    let s = search.trim().to_lowercase();
    !s.is_empty() && (v.name.to_lowercase().contains(&s) || v.model.to_lowercase().contains(&s))
}

fn vehicle_entry(v: &Vehicle, p: &Prefs) -> Entry {
    let about = if p.enter { "Spawned on clear ground beside you; you are seated once it is there." } else { "Spawned on clear ground beside you." };
    let mut e = entry(v.name.clone(), format!("{about} Tab or Y: favorite."), Shown::Button, Run::Spawn(v.hash64));
    e.key = v.hash64;
    e.fav = Some(Fav { kind: FavKind::Vehicle, key: v.hash64, name: v.name.clone() });
    mark(e, p)
}

/// A favorite's row says so.
fn mark(mut e: Entry, p: &Prefs) -> Entry {
    if e.fav.as_ref().is_some_and(|f| p.favorites.iter().any(|x| x.kind == f.kind && x.key == f.key)) && e.show == Shown::Button {
        e.show = Shown::Info("*".into());
    }
    e
}

/// What the rows are made from.
pub(super) struct View<'a> {
    pub g: &'a dyn World,
    pub f: &'a Facts,
    pub l: &'a Local,
    pub p: &'a Prefs,
}

/// The rows of a page, as the game stands.
pub(super) fn entries(page: Live, v: &View) -> Vec<Entry> {
    let (g, f, l, p) = (v.g, v.f, v.l, v.p);
    let ready = f.session == Session::Ready;
    match page {
        Live::Home => {
            let outfits = outfits_of(g, f, l.whose);
            let worn = outfits.iter().find(|o| Some(o.0) == l.outfit.or((f.outfit != 0).then_some(f.outfit))).map(|o| o.1.clone());
            let chosen = p.vehicle.as_ref().map(|v| v.name.clone()).or_else(|| spawn_choices(g, p).first().map(|v| v.1.clone()));
            let vehicle = match (f.vehicle, f.vehicle_model) {
                (0, _) => "on foot".to_owned(),
                (_, model) => g.vehicles().into_iter().find(|v| v.hash64 == model).map_or("this vehicle".to_owned(), |v| v.name),
            };
            let wanted = match f.wanted {
                Some(0) => "clear".to_owned(),
                Some(n) => format!("{n} star{}", if n == 1 { "" } else { "s" }),
                None => "-".to_owned(),
            };
            let on = toggles_on(g, l);
            let mut out = vec![
                entry(
                    "Add to BuckMe Bank",
                    format!(
                        "Enter banks it and reads the balance back; Left and Right change the amount. {}",
                        if ready { format!("Bank {}; pocket {}.", dollars(f.bank), dollars(f.pocket)) } else { String::new() }
                    ),
                    Shown::Choice(format!("+{}", dollars(p.deposit))),
                    Run::Deposit,
                ),
                entry(
                    "Change Outfit",
                    "Enter or Right: the next outfit, worn at once. Left: the one before. Wardrobe has the list, saved looks and Restore Original.",
                    Shown::Choice(worn.unwrap_or_else(|| if outfits.is_empty() { "-".into() } else { "next".into() })),
                    Run::OutfitStep,
                ),
                entry(
                    "Spawn Vehicle",
                    format!(
                        "Enter spawns it on clear ground beside you{}. Left and Right choose; Vehicles has search.",
                        if p.enter { " and seats you once it is there" } else { "" }
                    ),
                    Shown::Choice(chosen.unwrap_or_else(|| "choose".into())),
                    Run::SpawnChosen,
                ),
                entry(
                    "Duplicate Current Vehicle",
                    "Another of the vehicle you are in, beside it, the first left where it is. Paint and upgrades this menu gave it are copied.",
                    Shown::Info(vehicle),
                    Run::Duplicate,
                ),
                entry("Clear Wanted Level", "Sets the wanted level to zero and reads it back. Never Wanted is a toggle of its own, under Player.", Shown::Info(wanted), Run::ClearWanted),
            ];
            for page in Live::PAGES {
                let count = if page == Live::Favorites { p.favorites.len().to_string() } else { String::new() };
                out.push(opens(page, count));
            }
            out.push(entry(
                "All Toggles Off",
                "Every toggle of this menu off at once: god mode, Never Wanted, infinite ammo and the rest; the clock runs; game speed 1x.",
                Shown::Info(if on == 0 { "none on".into() } else { format!("{on} on") }),
                Run::AllOff,
            ));
            out
        }
        Live::Player => vec![
            button("Heal", "Full health, and your vehicle repaired.", Cmd::ReplenishAndRepair),
            button("Refill Stamina & Cores", "Health, stamina and the other cores full.", Cmd::ReplenishAllCores),
            toggle(g, "God Mode", "You take no damage.", hook::LOOP_PLAYER_GOD),
            toggle(g, "Infinite Stamina", "Stamina never runs out.", hook::LOOP_INF_STAMINA),
            entry("Clear Wanted Level", "Sets the wanted level to zero and reads it back.", Shown::Button, Run::ClearWanted),
            toggle(g, "Never Wanted", "Keeps the wanted level at zero until you turn this off.", hook::LOOP_NEVER_WANTED),
            entry("Wanted Level", "Left and Right set the stars, 0 to 6.", Shown::Choice(l.wanted.to_string()), Run::Step(Stepper::Wanted)),
            button("Clear Bounty & Heat", "Bounties and police heat are wiped.", Cmd::ClearBountyAndHeat),
            toggle(g, "Super Jump", "Jump much higher.", hook::LOOP_SUPER_JUMP),
            toggle(g, "Super Run", "Run much faster.", hook::LOOP_SUPER_RUN),
            toggle(g, "Super Swim", "Swim much faster.", hook::LOOP_SUPER_SWIM),
            toggle(g, "No Ragdoll", "You are never knocked down.", hook::LOOP_NO_RAGDOLL),
            toggle(g, "Seatbelt", "You are never thrown from a vehicle.", hook::LOOP_SEATBELT),
            toggle(g, "Invisible", "Nobody sees you.", hook::LOOP_INVISIBLE),
            toggle(g, "Ignored by Everyone", "Police and people leave you alone.", hook::LOOP_IGNORED_BY_ALL),
            toggle(g, "Never Drown", "You can stay under water.", hook::LOOP_NEVER_DROWN),
            button("Max All Stats", "Every player stat at its highest.", Cmd::MaxAllPlayerStats),
            button("Clean Up", "Blood, dirt and damage marks removed.", Cmd::CleanPedDamage),
            opens(Live::Character, ""),
        ],
        Live::Money => {
            let read = |n: i64| if ready { dollars(n) } else { "-".into() };
            vec![
                entry("BuckMe Bank", "The bank balance, as the game's inventory gives it now.", Shown::Info(read(f.bank)), Run::Nothing),
                entry("Pocket Cash", "The cash carried, apart from the bank.", Shown::Info(read(f.pocket)), Run::Nothing),
                entry("Amount", "Left and Right step through the amounts.", Shown::Choice(dollars(p.deposit)), Run::DepositAmount),
                entry("Custom Amount", "Enter, type the dollars, Enter.", Shown::Typed(p.deposit.to_string()), Run::Type(Field::Amount)),
                entry("Deposit to BuckMe Bank", "The amount above, credited to the bank account and read back.", Shown::Button, Run::Deposit),
                entry("Add to Pocket Cash", "The amount above, as cash carried. Read the row above for the result.", Shown::Button, Run::Pocket),
                {
                    let flag = Flag::Ex(hook::LOOP_EX_UNLOCK_CASH_CAPS);
                    entry(
                        "Unlock Cash Caps",
                        "Lifts the story's limit on how much cash you can hold; off puts the game's own limits back.",
                        Shown::Toggle(g.flag(flag)),
                        Run::Toggle(flag, Some(Cmd::SetUnlockCashCaps)),
                    )
                },
            ]
        }
        Live::Wardrobe => {
            let n = outfits_of(g, f, l.whose).len();
            let whose = match (l.whose, f.lead) {
                (Whose::Current, Some(lead)) => format!("{} (current)", lead.name()),
                (Whose::Current, None) => "everyone".to_owned(),
                (w, _) => w.name().to_owned(),
            };
            let mut out = vec![
                entry("Next Outfit", "The next outfit of the list, worn at once. Left: the one before.", Shown::Button, Run::OutfitStep),
                entry("Browse Outfits", "Every outfit listed; Enter wears one.", Shown::Opens(Live::Outfits, n.to_string()), Run::Open(Live::Outfits)),
                entry(
                    "Outfits Of",
                    "Whose outfits are listed. The current character is read from the game; a character it cannot tell is shown everyone's.",
                    Shown::Choice(whose),
                    Run::Step(Stepper::Whose),
                ),
                entry("Restore Original", "The outfit worn before this menu changed it.", Shown::Button, Run::RestoreOutfit),
                entry("Save Current Look", "The outfit and body as they are now, kept as a look.", Shown::Button, Run::SaveLook),
                entry("Saved Looks", "Looks kept; Enter wears one.", Shown::Opens(Live::Looks, eng::saved_outfits().len().to_string()), Run::Open(Live::Looks)),
                button("Random Outfit", "A random outfit from your character's wardrobe.", Cmd::RandomizePlayerWardrobe),
            ];
            for (slot, name) in SLOTS.iter().enumerate() {
                out.push(entry(*name, "Left and Right step this part of the outfit.", Shown::Choice("< >".into()), Run::Step(Stepper::Slot(slot as u8))));
            }
            out.push(button("Clean Clothes", "Blood and dirt removed.", Cmd::CleanPedDamage));
            out
        }
        Live::Outfits => {
            let list = outfits_of(g, f, l.whose);
            if list.is_empty() {
                return vec![waiting("No outfits listed yet")];
            }
            list.into_iter()
                .map(|(handle, name)| {
                    let worn = f.outfit == handle;
                    let mut e = entry(
                        name.clone(),
                        "Worn at once; the game is asked what is worn after. Tab or Y: favorite.",
                        if worn { Shown::Info("worn".into()) } else { Shown::Button },
                        Run::Outfit(handle),
                    );
                    e.key = u64::from(handle);
                    e.fav = Some(Fav { kind: FavKind::Outfit, key: u64::from(handle), name });
                    mark(e, p)
                })
                .collect()
        }
        Live::Looks => {
            let looks = eng::saved_outfits();
            if looks.is_empty() {
                return vec![entry("No looks saved", "Wardrobe, Save Current Look keeps one.", Shown::Info(String::new()), Run::Nothing)];
            }
            looks.into_iter().map(|name| entry(name.clone(), "Outfit, accessories and body as saved.", Shown::Button, Run::Look(name))).collect()
        }
        Live::Vehicle => vec![
            entry("Spawn Vehicle", "Search, classes and every vehicle the game lists.", Shown::Opens(Live::VehicleClasses, g.vehicles().len().to_string()), Run::Open(Live::VehicleClasses)),
            entry(
                "Duplicate Current Vehicle",
                "Another of the vehicle you are in, beside it, the first left where it is.",
                Shown::Button,
                Run::Duplicate,
            ),
            entry("Enter After Spawning", "You are seated in a vehicle once it is seen to be there.", Shown::Toggle(p.enter), Run::EnterAfter),
            button("Repair", "Your vehicle as new.", Cmd::VehicleRepairSilent),
            entry("Paint", "Left and Right paint your vehicle.", Shown::Choice(PAINTS[l.paint].0.into()), Run::Paint),
            entry("Max Upgrades", "Every upgrade your vehicle can take.", Shown::Button, Run::MaxUpgrades),
            toggle(g, "Vehicle God Mode", "Your vehicle takes no damage.", hook::LOOP_VEH_GOD),
            toggle(g, "Auto Repair", "Damage is repaired as it happens.", hook::LOOP_VEH_AUTO_REPAIR),
            toggle(g, "Infinite Fuel", "The tank never empties.", hook::LOOP_VEH_INF_FUEL),
            button("Refill Fuel", "A full tank.", Cmd::RefillVehicleFuel),
            button("Wash", "Your vehicle cleaned.", Cmd::SuperWashVehicle),
            button("Flip Upright", "Back on its wheels.", Cmd::FlipVehicleUpright),
            toggle(g, "Rainbow Paint", "The paint cycles through colours.", hook::LOOP_VEH_RAINBOW),
            button("Into Nearest Vehicle", "You are put in the nearest vehicle.", Cmd::TeleportIntoNearestVehicle),
            button("Delete This Vehicle", "The vehicle you are in is removed.", Cmd::DeleteCurrentVehicle),
        ],
        Live::VehicleClasses => {
            let all = g.vehicles();
            let found = all.iter().filter(|v| matches(v, &l.search)).count();
            let mut out = vec![
                entry("Search", "Enter, type part of a vehicle's name or model, Enter.", Shown::Typed(l.search.clone()), Run::Type(Field::Search)),
                entry(
                    "Results",
                    "The vehicles whose name or model has what was typed.",
                    Shown::Opens(Live::VehicleSearch, if l.search.trim().is_empty() { String::new() } else { found.to_string() }),
                    Run::Open(Live::VehicleSearch),
                ),
                opens(Live::Favorites, p.favorites.iter().filter(|f| f.kind == FavKind::Vehicle).count().to_string()),
            ];
            let classes = groups(all.iter().map(|v| v.class.clone()));
            if classes.is_empty() {
                out.push(waiting("No vehicles listed yet"));
            }
            for (i, class) in classes.iter().enumerate() {
                let n = all.iter().filter(|v| group_of(&v.class) == class).count();
                out.push(entry(class.clone(), "Open the class.", Shown::Opens(Live::Vehicles(i as u16), n.to_string()), Run::Open(Live::Vehicles(i as u16))));
            }
            out
        }
        Live::Vehicles(class) => {
            let all = g.vehicles();
            let classes = groups(all.iter().map(|v| v.class.clone()));
            let Some(class) = classes.get(usize::from(class)) else { return vec![waiting("No vehicles listed yet")] };
            let mut list: Vec<_> = all.iter().filter(|v| group_of(&v.class) == class).collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list.into_iter().map(|v| vehicle_entry(v, p)).collect()
        }
        Live::VehicleSearch => {
            let all = g.vehicles();
            let mut list: Vec<_> = all.iter().filter(|v| matches(v, &l.search)).collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            if list.is_empty() {
                let label = if l.search.trim().is_empty() { "Nothing typed yet".to_owned() } else { format!("Nothing has \"{}\"", l.search.trim()) };
                return vec![entry(label, "Back, then Search: part of a name (\"coupe\") or of a model.", Shown::Info(String::new()), Run::Nothing)];
            }
            list.into_iter().map(|v| vehicle_entry(v, p)).collect()
        }
        Live::Weapons => vec![
            entry("Give Weapon", "Every weapon the game lists, by kind.", Shown::Opens(Live::WeaponClasses, eng::weapons().len().to_string()), Run::Open(Live::WeaponClasses)),
            button("Refill Ammo", "Every weapon's ammo full.", Cmd::RefillAllAmmo),
            toggle(g, "Infinite Ammo", "Ammo never runs out.", hook::LOOP_INF_AMMO),
            toggle(g, "No Reload", "The clip never empties.", hook::LOOP_NO_RELOAD),
            toggle(g, "One-Hit Kill", "Everything you hit goes down.", hook::LOOP_ONE_HIT_KILL),
            toggle(g, "Explosive Ammo", "Bullets explode where they hit.", hook::LOOP_EXPLOSIVE_AMMO),
            toggle(g, "Fire Ammo", "Bullets set fire to what they hit.", hook::LOOP_FIRE_AMMO),
            toggle(g, "Explosive Melee", "Punches explode.", hook::LOOP_EXPLOSIVE_MELEE),
            toggle(g, "No Weapon Wear", "Weapons never degrade.", hook::LOOP_NO_WEP_DEGRADATION),
            button("Remove All Weapons", "Your weapons are taken away.", Cmd::RemoveAllWeapons),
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
            list.into_iter().map(|w| mark(weapon_entry(w), p)).collect()
        }
        Live::World => {
            let weathers = eng::weathers();
            let weather = weathers.get(l.weather).map_or_else(|| format!("#{}", l.weather), |w| w.name.clone());
            vec![
                entry("Hour", "Left and Right set the time of day.", Shown::Choice(format!("{:02}:00", l.hour)), Run::Step(Stepper::Hour)),
                entry("Freeze Clock", "The time of day stops.", Shown::Toggle(l.clock_frozen), Run::Step(Stepper::FreezeClock)),
                entry("Weather", "Left and Right change the weather now.", Shown::Choice(weather), Run::Step(Stepper::Weather)),
                entry("Lock Weather", "The weather chosen above stays.", Shown::Toggle(l.weather_lock), Run::Step(Stepper::WeatherLock)),
                button("Next Weather", "The game's own next weather.", Cmd::CycleWeather),
                entry("Gravity", "Left and Right change the world's gravity.", Shown::Choice(GRAVITY[l.gravity].0.into()), Run::Step(Stepper::Gravity)),
                entry("Traffic", "How many vehicles are on the road.", Shown::Choice(DENSITY[l.traffic].0.into()), Run::Step(Stepper::Traffic)),
                entry("Pedestrians", "How many people are on the street.", Shown::Choice(DENSITY[l.crowd].0.into()), Run::Step(Stepper::Crowd)),
            ]
        }
        Live::Teleport => {
            let all = eng::locations();
            let mut out = vec![
                button("To Map Waypoint", "Set a waypoint on the map first.", Cmd::TeleportToWaypointSafe),
                entry("Save This Place", "Where you stand, kept with the engine's places.", Shown::Button, Run::SavePlace),
            ];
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
            all.iter().filter(|p| group_of(&p.category) == group).map(|place| mark(place_entry(place), p)).collect()
        }
        Live::Character => {
            let lead = l.lead.min(1);
            let looks = protag_swap::looks_count(lead);
            vec![
                entry("Character Swap", "On: the choices below are applied. Off: the story's own characters.", Shown::Toggle(!protag_swap::restore()), Run::Swap(Swap::Enabled)),
                entry("Change", "Which of the two leads the rows below change.", Shown::Choice(LEADS[lead].into()), Run::Step(Stepper::Lead)),
                entry("Plays As", "Left and Right step through the story's characters.", Shown::Choice(protag_swap::character(lead).name.into()), Run::Step(Stepper::Character)),
                entry(
                    "Look",
                    "Left and Right step through that character's outfits.",
                    Shown::Choice(if looks == 0 { format!("{}", protag_swap::look(lead) + 1) } else { format!("{} of {looks}", protag_swap::look(lead) + 1) }),
                    Run::Step(Stepper::Look),
                ),
                entry("Lucia and Jason Trade Places", "Each lead plays as the other.", Shown::Toggle(protag_swap::swap_places()), Run::Swap(Swap::Places)),
                entry("Back to the Story's Characters", "Both leads as the story has them.", Shown::Button, Run::Swap(Swap::Reset)),
            ]
        }
        Live::Favorites => {
            if p.favorites.is_empty() {
                return vec![entry(
                    "No favorites yet",
                    "On a vehicle, weapon, place or outfit, Tab (Y on a pad) marks it; the same again takes the mark away.",
                    Shown::Info(String::new()),
                    Run::Nothing,
                )];
            }
            p.favorites
                .iter()
                .map(|fav| {
                    let about = match fav.kind {
                        FavKind::Vehicle => "Enter spawns it beside you. Tab or Y takes it off this list.",
                        FavKind::Weapon => "Enter gives it with full ammo. Tab or Y takes it off this list.",
                        FavKind::Place => "Enter puts you there. Tab or Y takes it off this list.",
                        FavKind::Outfit => "Enter wears it. Tab or Y takes it off this list.",
                    };
                    let mut e = entry(fav.name.clone(), about, Shown::Info(fav.kind.word().into()), Run::Favorite(fav.clone()));
                    e.key = fav.key ^ key_of(fav.kind.word());
                    e.fav = Some(fav.clone());
                    e
                })
                .collect()
        }
        Live::Engine => {
            let s = eng::status();
            let info = |label: &str, value: String, about: &str| entry(label, about, Shown::Info(value), Run::Nothing);
            vec![
                info("Session", f.session.word().into(), &f.session.why_not().unwrap_or_else(|| "Story mode, in the world: the engine is attached to game build 1.0.2.1 and its main tick runs.".into())),
                info("Network", "offline".into(), "Chocolate answers the game as a console with no network: there is no online session to act on."),
                info("Addresses", s.rva_count.to_string(), "Entries of the address table that are filled in, for game build 1.0.2.1."),
                info("Game Image", if s.title_base == 0 { "not found".into() } else { format!("{:#x}", s.title_base) }, "Where the game's image is loaded."),
                info("Ticks", s.ticks.to_string(), "Main-thread ticks the engine has run; it stands still while the game is paused or loading."),
                info("Vehicles", s.vehicle_count.to_string(), "Vehicles the engine found in the game."),
                info("Weapons", s.weapon_count.to_string(), "Weapons the engine found in the game."),
                info("Places", s.location_count.to_string(), "Named places to teleport to."),
                info("Toggles On", toggles_on(g, l).to_string(), "Toggles that are on."),
            ]
        }
    }
}

fn weapon_entry(w: &eng::trainer::WeaponCatalogEntry) -> Entry {
    let name = if w.name.is_empty() { w.model_name.clone() } else { w.name.clone() };
    let give = Cmd::GiveWeapon { hash32: w.hash32, award_hash32: w.award_hash32, ammo_award_hash32: w.ammo_award_hash32, equip: true };
    let mut e = entry(name.clone(), "Given to you with full ammo, and equipped. Tab or Y: favorite.", Shown::Button, Run::Both(give, Cmd::InstantRefillWeaponAmmo));
    e.key = u64::from(w.hash32);
    e.fav = Some(Fav { kind: FavKind::Weapon, key: u64::from(w.hash32), name });
    e
}

fn place_key(p: &eng::LocationEntry) -> u64 {
    u64::from(p.x.to_bits()) << 32 | u64::from(p.y.to_bits())
}

fn place_entry(p: &eng::LocationEntry) -> Entry {
    let about = if p.desc.is_empty() { "You are put there. Tab or Y: favorite.".to_owned() } else { p.desc.clone() };
    let mut e = entry(p.name.clone(), about, Shown::Button, Run::Do(Cmd::Teleport([p.x, p.y, p.z])));
    e.key = place_key(p);
    e.fav = Some(Fav { kind: FavKind::Place, key: e.key, name: p.name.clone() });
    e
}

/// What pressing a row came to.
pub(super) enum Done {
    /// Nothing to say.
    Quiet,
    Said(Outcome),
    Open(Live),
    /// The row's value is typed: the field and the text to start from.
    Type(Field, String),
    /// Every toggle was turned off; the menu's own are to follow.
    AllOff(Outcome),
}

fn said(mark: Mark, text: impl Into<String>) -> Done {
    Done::Said(Outcome { mark, text: text.into() })
}

/// A command with nothing to read back: sent, and said to be no more.
fn sent(g: &mut dyn World, cmd: Cmd, label: &str) -> Done {
    if g.send(cmd) { said(Mark::Working, format!("{label}: sent to the game.")) } else { said(Mark::Unavailable, format!("{label}: the game's queue is full; try again.")) }
}

fn step(i: usize, by: i32, n: usize) -> usize {
    (i as i64 + i64::from(by)).rem_euclid(n.max(1) as i64) as usize
}

/// What a press works on.
pub(super) struct Ctx<'a> {
    pub g: &'a mut dyn World,
    pub l: &'a mut Local,
    pub p: &'a mut Prefs,
    pub a: &'a mut Actions,
}

/// Does row `index` of `page` (`key` its [`Entry::key`] when drawn): `dir`
/// is Left (-1) or Right (1), `confirm` Enter or A.
pub(super) fn run(page: Live, index: usize, key: u64, dir: i32, confirm: bool, cx: &mut Ctx) -> Done {
    let f = cx.g.facts();
    let list = entries(page, &View { g: &*cx.g, f: &f, l: cx.l, p: cx.p });
    let Some(e) = list.get(index).filter(|e| e.key == key) else {
        return said(Mark::Unavailable, "The list changed; choose again.");
    };
    let by = if dir != 0 { dir } else { 1 };
    let (label, run) = (e.label.clone(), e.run.clone());
    do_run(&label, run, &f, by, dir, confirm, cx)
}

fn do_run(label: &str, run: Run, f: &Facts, by: i32, dir: i32, confirm: bool, cx: &mut Ctx) -> Done {
    // What needs no game.
    match &run {
        Run::Nothing => return Done::Quiet,
        Run::Open(p) => return if confirm { Done::Open(*p) } else { Done::Quiet },
        Run::Type(field) => {
            if !confirm {
                return Done::Quiet;
            }
            return Done::Type(*field, match field {
                Field::Amount => cx.p.deposit.to_string(),
                Field::Search => cx.l.search.clone(),
            });
        }
        // The swap keeps its own settings and needs no attached engine.
        Run::Swap(what) => {
            return said(Mark::Working, match what {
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
            cx.l.lead = step(cx.l.lead, by, 2);
            return Done::Quiet;
        }
        Run::Step(Stepper::Whose) => {
            let at = Whose::ALL.iter().position(|w| *w == cx.l.whose).unwrap_or(0);
            cx.l.whose = Whose::ALL[step(at, by, Whose::ALL.len())];
            cx.l.outfit = None;
            return Done::Quiet;
        }
        Run::Step(Stepper::Character) => return said(Mark::Working, format!("{} plays as {}.", LEADS[cx.l.lead.min(1)], protag_swap::cycle_character(cx.l.lead, by))),
        Run::Step(Stepper::Look) => {
            return said(Mark::Working, match protag_swap::cycle_look(cx.l.lead, by) {
                Some((look, of)) => format!("Look {} of {of}.", look + 1),
                None => "Choose a character first: the lead's own looks are the story's.".into(),
            });
        }
        Run::DepositAmount => {
            let at = DEPOSITS.iter().position(|&d| d >= cx.p.deposit).unwrap_or(DEPOSITS.len() - 1);
            let at = if DEPOSITS[at] == cx.p.deposit || by < 0 { (at as i32 + by).clamp(0, DEPOSITS.len() as i32 - 1) as usize } else { at };
            cx.p.deposit = DEPOSITS[at];
            return Done::Quiet;
        }
        Run::Deposit if dir != 0 => return do_run(label, Run::DepositAmount, f, by, dir, false, cx),
        Run::EnterAfter => {
            cx.p.enter = !cx.p.enter;
            return Done::Quiet;
        }
        Run::SpawnChosen if dir != 0 || cx.p.vehicle.is_none() => {
            let list = spawn_choices(&*cx.g, cx.p);
            if list.is_empty() {
                return if confirm { Done::Open(Live::VehicleClasses) } else { Done::Quiet };
            }
            let at = cx.p.vehicle.as_ref().and_then(|v| list.iter().position(|x| x.0 == v.key));
            let to = match at {
                Some(at) => step(at, dir, list.len()),
                None => 0,
            };
            cx.p.vehicle = Some(Fav { kind: FavKind::Vehicle, key: list[to].0, name: list[to].1.clone() });
            if dir != 0 {
                return Done::Quiet;
            }
        }
        Run::AllOff => {
            if !confirm {
                return Done::Quiet;
            }
            let n = all_off(cx.g, cx.l);
            let text = if n == 0 { "No toggle was on.".to_owned() } else { format!("{n} toggle{} turned off.", if n == 1 { "" } else { "s" }) };
            return Done::AllOff(Outcome { mark: Mark::Confirmed, text });
        }
        _ => {}
    }
    // The rest acts on the game, in a session that is ready.
    if let Some(why) = f.session.why_not() {
        return said(Mark::Unavailable, why);
    }
    match run {
        Run::Toggle(flag, with) => {
            let on = !cx.g.flag(flag);
            cx.g.set_flag(flag, on);
            let never_wanted = flag == Flag::Loop(hook::LOOP_NEVER_WANTED);
            if let Some(with) = with {
                cx.g.send(with(on));
            }
            if never_wanted && on {
                // Cleared now; the engine then keeps it so.
                cx.g.send(Cmd::ClearWantedIfActive);
                cx.l.wanted = 0;
            }
            said(Mark::Confirmed, format!("{label} {}.", if on { "on" } else { "off" }))
        }
        Run::Deposit => {
            if confirm {
                Done::Said(cx.a.deposit(cx.g, cx.p.deposit))
            } else {
                Done::Quiet
            }
        }
        Run::Pocket if confirm => sent(cx.g, Cmd::AddStoryCashAccount { amount: cx.p.deposit, account: 0 }, &format!("{} to pocket cash", dollars(cx.p.deposit))),
        Run::OutfitStep => {
            let list = outfits_of(&*cx.g, f, cx.l.whose);
            if list.is_empty() {
                return said(Mark::Unavailable, "No outfits are listed for this character yet.");
            }
            let worn = cx.l.outfit.or((f.outfit != 0).then_some(f.outfit));
            let to = match worn.and_then(|h| list.iter().position(|o| o.0 == h)) {
                Some(at) => step(at, by, list.len()),
                None => 0,
            };
            cx.l.outfit = Some(list[to].0);
            Done::Said(cx.a.outfit(cx.g, list[to].0, &list[to].1))
        }
        Run::Outfit(handle) if confirm => {
            cx.l.outfit = Some(handle);
            Done::Said(cx.a.outfit(cx.g, handle, label))
        }
        Run::RestoreOutfit if confirm => {
            cx.l.outfit = None;
            Done::Said(cx.a.restore_outfit(cx.g))
        }
        Run::SaveLook if confirm => match eng::save_current_look(None, 0.0, 0.0, 0, 1.0) {
            Ok(name) => said(Mark::Confirmed, format!("Look saved as {name}.")),
            Err(e) => said(Mark::Failed, format!("Look not saved: {e}.")),
        },
        Run::Look(name) if confirm => match eng::load_and_apply_saved_look(&name, false) {
            Ok(_) => said(Mark::Working, format!("{name}: sent to the game.")),
            Err(e) => said(Mark::Unavailable, format!("{name}: {e}.")),
        },
        Run::SpawnChosen if confirm => match cx.p.vehicle.clone() {
            Some(v) => spawn(cx, v.key, &v.name),
            None => Done::Open(Live::VehicleClasses),
        },
        Run::Spawn(hash64) if confirm => {
            cx.p.vehicle = Some(Fav { kind: FavKind::Vehicle, key: hash64, name: label.to_owned() });
            spawn(cx, hash64, label)
        }
        Run::Duplicate if confirm => {
            let listed = cx.g.vehicles();
            let enter = cx.p.enter;
            Done::Said(cx.a.duplicate(cx.g, |model| listed.iter().find(|v| v.hash64 == model).map(|v| v.name.clone()), enter))
        }
        Run::ClearWanted if confirm => {
            cx.l.wanted = 0;
            Done::Said(cx.a.clear_wanted(cx.g))
        }
        Run::MaxUpgrades if confirm => {
            if f.vehicle == 0 {
                return said(Mark::Unavailable, "Max upgrades: get in a vehicle first.");
            }
            cx.a.note_custom(f.vehicle, |c| c.maxed = true);
            sent(cx.g, Cmd::MaxUpgradeVehicle, label)
        }
        Run::Paint => {
            if f.vehicle == 0 {
                return said(Mark::Unavailable, "Paint: get in a vehicle first.");
            }
            if dir != 0 {
                cx.l.paint = step(cx.l.paint, dir, PAINTS.len());
            }
            let (name, rgb) = PAINTS[cx.l.paint];
            cx.a.note_custom(f.vehicle, |c| c.paint = Some(rgb));
            sent(cx.g, Cmd::SetVehicleCustomRgb(rgb), &format!("Paint {name}"))
        }
        Run::SavePlace if confirm => match eng::save_current_bookmark() {
            Ok(name) => said(Mark::Confirmed, format!("Place saved: {name}.")),
            Err(e) => said(Mark::Failed, format!("Place not saved: {e}.")),
        },
        Run::Favorite(fav) if confirm => match fav.kind {
            FavKind::Vehicle => {
                if cx.g.vehicles().iter().any(|v| v.hash64 == fav.key) {
                    spawn(cx, fav.key, &fav.name)
                } else {
                    said(Mark::Unavailable, format!("{}: the game does not list this vehicle now.", fav.name))
                }
            }
            FavKind::Outfit => {
                cx.l.outfit = Some(fav.key as u32);
                Done::Said(cx.a.outfit(cx.g, fav.key as u32, &fav.name))
            }
            FavKind::Weapon => match eng::weapons().iter().find(|w| u64::from(w.hash32) == fav.key) {
                Some(w) => {
                    cx.g.send(Cmd::GiveWeapon { hash32: w.hash32, award_hash32: w.award_hash32, ammo_award_hash32: w.ammo_award_hash32, equip: true });
                    sent(cx.g, Cmd::InstantRefillWeaponAmmo, &fav.name)
                }
                None => said(Mark::Unavailable, format!("{}: the game does not list this weapon now.", fav.name)),
            },
            FavKind::Place => match eng::locations().iter().find(|p| place_key(p) == fav.key) {
                Some(p) => sent(cx.g, Cmd::Teleport([p.x, p.y, p.z]), &fav.name),
                None => said(Mark::Unavailable, format!("{}: not among the places now.", fav.name)),
            },
        },
        Run::Do(cmd) if confirm => sent(cx.g, cmd, label),
        Run::Both(first, then) if confirm => {
            cx.g.send(first);
            sent(cx.g, then, label)
        }
        Run::Step(s) => match s {
            Stepper::Hour => {
                cx.l.hour = (cx.l.hour + by).rem_euclid(24);
                sent(cx.g, Cmd::SetClockTime { hour: cx.l.hour, minute: 0, second: 0 }, "Hour")
            }
            Stepper::FreezeClock => {
                cx.l.clock_frozen = !cx.l.clock_frozen;
                sent(cx.g, Cmd::SetClockPaused(cx.l.clock_frozen), if cx.l.clock_frozen { "Clock frozen" } else { "Clock running" })
            }
            Stepper::Weather | Stepper::WeatherLock => {
                let weathers = eng::weathers();
                if matches!(s, Stepper::Weather) {
                    cx.l.weather = step(cx.l.weather, by, weathers.len().max(12));
                } else {
                    cx.l.weather_lock = !cx.l.weather_lock;
                }
                let id = weathers.get(cx.l.weather).map_or(cx.l.weather as i32, |w| w.id);
                sent(cx.g, Cmd::ForceWeather { prev: id, next: id, interp: 0.0, lock: cx.l.weather_lock }, "Weather")
            }
            Stepper::Wanted => {
                cx.l.wanted = (cx.l.wanted + by).rem_euclid(7);
                if cx.l.wanted > 0 {
                    cx.g.set_flag(Flag::Loop(hook::LOOP_NEVER_WANTED), false);
                }
                sent(cx.g, Cmd::SetWantedLevel(cx.l.wanted), "Wanted level")
            }
            Stepper::Gravity => {
                cx.l.gravity = step(cx.l.gravity, by, GRAVITY.len());
                sent(cx.g, Cmd::SetWorldGravity(GRAVITY[cx.l.gravity].1), "Gravity")
            }
            Stepper::Traffic => {
                cx.l.traffic = step(cx.l.traffic, by, DENSITY.len());
                sent(cx.g, Cmd::SetVehDensity(DENSITY[cx.l.traffic].1), "Traffic")
            }
            Stepper::Crowd => {
                cx.l.crowd = step(cx.l.crowd, by, DENSITY.len());
                sent(cx.g, Cmd::SetPedDensity(DENSITY[cx.l.crowd].1), "Pedestrians")
            }
            Stepper::Slot(slot) => sent(cx.g, Cmd::SetPedWardrobeSlot { slot, delta: by }, SLOTS[usize::from(slot).min(5)]),
            Stepper::Lead | Stepper::Whose | Stepper::Character | Stepper::Look => Done::Quiet,
        },
        _ => Done::Quiet,
    }
}

fn spawn(cx: &mut Ctx, hash64: u64, name: &str) -> Done {
    let enter = cx.p.enter;
    Done::Said(cx.a.spawn(cx.g, name, hash64, enter))
}

/// What was typed into `field`, given to it.
pub(super) fn typed(field: Field, text: &str, cx: &mut Ctx) -> Done {
    match field {
        Field::Amount => match text.trim().parse::<i64>() {
            Ok(n) if (1..=super::actions::MOST_DEPOSIT).contains(&n) => {
                cx.p.deposit = n;
                said(Mark::Working, format!("Amount {}. Deposit to BuckMe Bank credits it.", dollars(n)))
            }
            _ => said(Mark::Unavailable, format!("An amount from $1 to {}.", dollars(super::actions::MOST_DEPOSIT))),
        },
        Field::Search => {
            cx.l.search = text.trim().to_owned();
            if cx.l.search.is_empty() { Done::Quiet } else { Done::Open(Live::VehicleSearch) }
        }
    }
}

/// Marks `fav` a favorite, or takes the mark away; what is said of it.
pub(super) fn favorite(fav: &Fav, p: &mut Prefs) -> String {
    if let Some(at) = p.favorites.iter().position(|x| x.kind == fav.kind && x.key == fav.key) {
        p.favorites.remove(at);
        return format!("{}: no longer a favorite.", fav.name);
    }
    if p.favorites.len() >= MOST_FAVORITES {
        return format!("{MOST_FAVORITES} favorites are kept; take one away first.");
    }
    p.favorites.push(fav.clone());
    format!("{}: a favorite now.", fav.name)
}

/// Every toggle off, and the clock running; how many were on. A flag is
/// the engine's own, so this needs no session.
pub(super) fn all_off(g: &mut dyn World, l: &mut Local) -> usize {
    let mut n = 0;
    for (flag, with) in TOGGLES {
        if g.flag(flag) {
            n += 1;
            g.set_flag(flag, false);
            if let Some(with) = with {
                g.send(with(false));
            }
        }
    }
    if l.clock_frozen {
        n += 1;
        l.clock_frozen = false;
        g.send(Cmd::SetClockPaused(false));
    }
    n
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::actions::tests::Fake;
    use super::*;

    /// The made-up game with what the pages list.
    #[derive(Default)]
    pub(in super::super) struct Stage {
        pub game: Fake,
        pub flags: Vec<Flag>,
        pub vehicles: Vec<Vehicle>,
        pub outfits: Vec<(u32, String, String)>,
    }

    impl Stage {
        pub(in super::super) fn ready() -> Stage {
            let v = |name: &str, model: &str, class: &str, hash64| Vehicle { name: name.into(), model: model.into(), class: class.into(), hash64 };
            Stage {
                game: Fake::ready(),
                flags: Vec::new(),
                vehicles: vec![v("Bravado Coupe", "bcoupe", "Sports", 0xC0), v("Vapid Truck", "vtruck", "Trucks", 0xC1), v("Dinka Bike", "dbike", "Bikes", 0xC2)],
                outfits: vec![(7, "Casual".into(), "F".into()), (21, "Beach".into(), "F".into()), (30, "Suit".into(), "M".into()), (40, "Raincoat".into(), "U".into())],
            }
        }
    }

    impl Game for Stage {
        fn facts(&mut self) -> Facts {
            self.game.facts()
        }

        fn send(&mut self, cmd: Cmd) -> bool {
            self.game.send(cmd)
        }
    }

    impl World for Stage {
        fn flag(&self, flag: Flag) -> bool {
            self.flags.contains(&flag)
        }

        fn set_flag(&mut self, flag: Flag, on: bool) {
            self.flags.retain(|f| *f != flag);
            if on {
                self.flags.push(flag);
            }
        }

        fn vehicles(&self) -> Vec<Vehicle> {
            self.vehicles.clone()
        }

        fn outfits(&self) -> Vec<(u32, String, String)> {
            self.outfits.clone()
        }
    }

    struct Bench {
        stage: Stage,
        l: Local,
        p: Prefs,
        a: Actions,
    }

    impl Bench {
        fn new() -> Bench {
            Bench { stage: Stage::ready(), l: Local::default(), p: Prefs::default(), a: Actions::default() }
        }

        fn rows(&mut self, page: Live) -> Vec<Entry> {
            let f = self.stage.facts();
            entries(page, &View { g: &self.stage, f: &f, l: &self.l, p: &self.p })
        }

        /// Presses the row labelled `label` of `page`.
        fn press(&mut self, page: Live, label: &str, dir: i32) -> Done {
            let rows = self.rows(page);
            let at = rows.iter().position(|e| e.label == label).unwrap_or_else(|| panic!("no row {label}"));
            let key = rows[at].key;
            run(page, at, key, dir, dir == 0, &mut Ctx { g: &mut self.stage, l: &mut self.l, p: &mut self.p, a: &mut self.a })
        }

        fn settle(&mut self) -> Vec<Outcome> {
            let mut out = Vec::new();
            for _ in 0..4000 {
                self.stage.game.tick();
                out.extend(self.a.poll(&mut self.stage));
                if !self.a.working() {
                    break;
                }
            }
            out
        }
    }

    fn text(d: Done) -> String {
        match d {
            Done::Said(o) | Done::AllOff(o) => o.text,
            Done::Quiet => String::new(),
            Done::Open(p) => format!("opens {p:?}"),
            Done::Type(f, t) => format!("types {f:?} {t}"),
        }
    }

    #[test]
    fn the_first_page_has_the_five_actions_then_the_pages() {
        let mut b = Bench::new();
        let labels: Vec<String> = b.rows(Live::Home).into_iter().map(|e| e.label).collect();
        assert_eq!(
            labels,
            [
                "Add to BuckMe Bank",
                "Change Outfit",
                "Spawn Vehicle",
                "Duplicate Current Vehicle",
                "Clear Wanted Level",
                "Player",
                "Money & Banking",
                "Wardrobe",
                "Vehicles",
                "Weapons",
                "Teleport",
                "World & Weather",
                "Favorites",
                "All Toggles Off",
            ]
        );
        let rows = b.rows(Live::Home);
        assert_eq!(rows[0].show, Shown::Choice("+$100,000".into()));
        assert!(rows[0].about.contains("Bank $1,000; pocket $250."), "{}", rows[0].about);
        assert_eq!(rows[1].show, Shown::Choice("Casual".into()), "the outfit read from the game");
        assert_eq!(rows[3].show, Shown::Info("on foot".into()));
    }

    #[test]
    fn one_press_deposits_and_the_balance_is_read_back() {
        let mut b = Bench::new();
        assert_eq!(text(b.press(Live::Home, "Add to BuckMe Bank", 1)), "");
        assert_eq!(b.p.deposit, 500_000, "Right: the next amount");
        assert!(b.stage.game.sent.is_empty(), "choosing an amount sends nothing");
        assert_eq!(text(b.press(Live::Home, "Add to BuckMe Bank", 0)), "BuckMe: depositing $500,000...");
        let done = b.settle();
        assert_eq!(done[0].text, "BuckMe +$500,000 confirmed: $1,000 to $501,000; pocket cash unchanged.");
        // A typed amount, then the Money page's own button.
        let rows = b.rows(Live::Money);
        assert_eq!(rows[0].show, Shown::Info("$501,000".into()));
        assert_eq!(text(b.press(Live::Money, "Custom Amount", 0)), "types Amount 500000");
        let cx = &mut Ctx { g: &mut b.stage, l: &mut b.l, p: &mut b.p, a: &mut b.a };
        assert!(text(typed(Field::Amount, "abc", cx)).starts_with("An amount from $1"));
        assert!(text(typed(Field::Amount, "1234", cx)).starts_with("Amount $1,234."));
        b.press(Live::Money, "Deposit to BuckMe Bank", 0);
        assert!(b.settle()[0].text.starts_with("BuckMe +$1,234 confirmed"));
        assert_eq!(b.stage.game.facts.pocket, 250);
    }

    #[test]
    fn outfits_are_the_characters_and_step_with_one_press() {
        let mut b = Bench::new();
        // Lucia's: Beach, Casual, Raincoat (everyone's); not Jason's Suit.
        let names: Vec<String> = b.rows(Live::Outfits).into_iter().map(|e| e.label).collect();
        assert_eq!(names, ["Beach", "Casual", "Raincoat"]);
        assert_eq!(text(b.press(Live::Home, "Change Outfit", 0)), "Raincoat: putting it on...");
        assert_eq!(b.settle()[0].text, "Raincoat: worn (the game reads it back).");
        // Left: the one before, and around.
        b.press(Live::Home, "Change Outfit", -1);
        b.settle();
        assert_eq!(b.stage.game.facts.outfit, 7);
        b.press(Live::Wardrobe, "Outfits Of", 1);
        b.press(Live::Wardrobe, "Outfits Of", 1);
        let names: Vec<String> = b.rows(Live::Outfits).into_iter().map(|e| e.label).collect();
        assert_eq!(names, ["Raincoat", "Suit"], "Jason's");
        b.press(Live::Wardrobe, "Restore Original", 0);
        assert!(!b.settle().is_empty());
        // A character the game does not tell: everyone's.
        b.stage.game.facts.lead = None;
        b.l = Local::default();
        assert_eq!(b.rows(Live::Outfits).len(), 4);
    }

    #[test]
    fn vehicles_are_searched_spawned_entered_and_duplicated() {
        let mut b = Bench::new();
        assert_eq!(text(b.press(Live::VehicleClasses, "Search", 0)), "types Search ");
        let cx = &mut Ctx { g: &mut b.stage, l: &mut b.l, p: &mut b.p, a: &mut b.a };
        assert_eq!(text(typed(Field::Search, " TRUCK ", cx)), "opens VehicleSearch");
        let found: Vec<String> = b.rows(Live::VehicleSearch).into_iter().map(|e| e.label).collect();
        assert_eq!(found, ["Vapid Truck"], "by model or name, any case");
        assert_eq!(text(b.press(Live::VehicleSearch, "Vapid Truck", 0)), "Vapid Truck: spawning...");
        assert_eq!(b.settle()[0].text, "Vapid Truck: spawned, and you are in it.");
        // The first page spawns the one chosen last; Right steps on.
        assert_eq!(b.rows(Live::Home)[2].show, Shown::Choice("Vapid Truck".into()));
        b.press(Live::Home, "Spawn Vehicle", 1);
        assert_eq!(b.p.vehicle.as_ref().unwrap().name, "Bravado Coupe");
        // In the truck: it is what is duplicated, and it is named.
        b.stage.game.facts.vehicle_model = 0xC1;
        assert_eq!(b.rows(Live::Home)[3].show, Shown::Info("Vapid Truck".into()));
        b.press(Live::Vehicle, "Paint", 1);
        assert_eq!(text(b.press(Live::Home, "Duplicate Current Vehicle", 0)), "Vapid Truck: spawning...");
        let done = b.settle();
        assert!(done[0].text.starts_with("Copy of Vapid Truck: spawned, and you are in it. The paint"), "{}", done[0].text);
        // Without entering.
        b.press(Live::Vehicle, "Enter After Spawning", 0);
        assert!(!b.p.enter);
        b.press(Live::Home, "Spawn Vehicle", 0);
        assert_eq!(b.settle()[0].text, "Bravado Coupe: spawned beside you.");
    }

    #[test]
    fn favorites_are_marked_listed_and_run() {
        let mut b = Bench::new();
        let fav = b.rows(Live::Vehicles(1)).remove(0).fav.expect("a vehicle can be a favorite");
        assert_eq!(fav.name, "Bravado Coupe");
        assert_eq!(favorite(&fav, &mut b.p), "Bravado Coupe: a favorite now.");
        assert_eq!(b.rows(Live::Vehicles(1))[0].show, Shown::Info("*".into()));
        assert_eq!(b.rows(Live::Home)[12].show, Shown::Opens(Live::Favorites, "1".into()));
        assert_eq!(text(b.press(Live::Favorites, "Bravado Coupe", 0)), "Bravado Coupe: spawning...");
        b.settle();
        // One the game no longer lists is said to be unavailable.
        b.stage.vehicles.clear();
        assert!(text(b.press(Live::Favorites, "Bravado Coupe", 0)).contains("does not list this vehicle"));
        assert_eq!(favorite(&fav, &mut b.p), "Bravado Coupe: no longer a favorite.");
        assert_eq!(b.rows(Live::Favorites)[0].label, "No favorites yet");
    }

    #[test]
    fn toggles_go_on_and_all_off_turns_them_off() {
        let mut b = Bench::new();
        assert_eq!(text(b.press(Live::Player, "Never Wanted", 0)), "Never Wanted on.");
        assert_eq!(text(b.press(Live::Player, "God Mode", 0)), "God Mode on.");
        b.press(Live::World, "Freeze Clock", 0);
        assert_eq!(b.rows(Live::Home)[13].show, Shown::Info("3 on".into()));
        assert_eq!(text(b.press(Live::Home, "All Toggles Off", 0)), "3 toggles turned off.");
        assert!(b.stage.flags.is_empty() && !b.l.clock_frozen);
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SetPlayerGodMode(false))));
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::SetClockPaused(false))));
        assert_eq!(text(b.press(Live::Home, "All Toggles Off", 0)), "No toggle was on.");
        // Never Wanted is apart from the one-press clear.
        b.stage.game.level = 2;
        b.stage.game.facts.wanted = Some(2);
        assert_eq!(b.rows(Live::Home)[4].show, Shown::Info("2 stars".into()));
        b.press(Live::Home, "Clear Wanted Level", 0);
        assert_eq!(b.settle()[0].text, "Wanted level cleared (it was 2 stars); the game reads 0.");
        assert!(b.stage.flags.is_empty(), "the clear turns no toggle on");
    }

    #[test]
    fn nothing_acts_on_a_game_that_is_loading_or_unknown() {
        for session in [Session::Loading, Session::Searching("build not recognised".into()), Session::Off] {
            let mut b = Bench::new();
            b.stage.game.facts.session = session.clone();
            for (page, label) in [
                (Live::Home, "Add to BuckMe Bank"),
                (Live::Home, "Change Outfit"),
                (Live::Home, "Spawn Vehicle"),
                (Live::Home, "Duplicate Current Vehicle"),
                (Live::Home, "Clear Wanted Level"),
                (Live::Player, "God Mode"),
                (Live::Player, "Heal"),
                (Live::Vehicle, "Repair"),
                (Live::World, "Hour"),
                (Live::Teleport, "To Map Waypoint"),
            ] {
                let said = text(b.press(page, label, 0));
                assert_eq!(Some(said), session.why_not(), "{session:?} {label}");
            }
            assert!(b.stage.game.sent.is_empty() && b.stage.flags.is_empty(), "{session:?}");
        }
    }

    #[test]
    fn a_row_that_moved_is_not_pressed() {
        let mut b = Bench::new();
        let d = run(Live::Vehicles(0), 0, 0xDEAD, 0, true, &mut Ctx { g: &mut b.stage, l: &mut b.l, p: &mut b.p, a: &mut b.a });
        assert_eq!(text(d), "The list changed; choose again.");
    }

    #[test]
    fn groups_are_sorted_distinct_and_named() {
        let g = groups(["Sports", "", "Bikes", "Sports", " "].into_iter().map(str::to_owned));
        assert_eq!(g, ["Bikes", "Other", "Sports"]);
        assert_eq!(group_of(""), "Other");
        assert_eq!(group_of("Bikes"), "Bikes");
    }

    #[test]
    fn the_tables_the_engine_reads_have_the_addresses_the_menu_reads_by() {
        for key in ["\"main_tick_callsite\"", "\"main_tick_orig_target\"", "\"local_player_ped\""] {
            assert!(RVAS.contains(key), "{key}");
        }
        assert!(NAMES.trim_start().starts_with('{') && NAMES.trim_end().ends_with('}'));
        // Read by the menu itself: a vehicle's model, the wanted level, and
        // the bank's slots the deposit is confirmed by.
        assert_eq!(offset("entity_model_info_off"), 0x20);
        assert_eq!(offset("model_info_hash64_off"), 0x60);
        assert_eq!(offset("wanted_level_off"), 0x5f2c);
        for key in ["cash_wallet_slot", "cash_bank_slot", "cash_pocket_slot", "currency_cash_hash"] {
            assert_ne!(offset(key), 0, "{key}");
        }
        assert_eq!(offset("no_such_key"), 0);
    }

    #[test]
    fn every_toggle_of_a_page_is_one_all_off_knows() {
        let mut b = Bench::new();
        for page in [Live::Player, Live::Money, Live::Vehicle, Live::Weapons] {
            for e in b.rows(page) {
                if let Run::Toggle(flag, _) = e.run {
                    assert!(TOGGLES.iter().any(|t| t.0 == flag), "{}", e.label);
                }
            }
        }
    }
}
