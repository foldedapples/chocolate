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

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use m0_trainer_engine as eng;
use m0_trainer_engine::hook;
use m0_trainer_engine::{MainThreadCmd as Cmd, protag_swap};

use super::actions::Custom;
use super::actions::{
    Actions, Facts, Game, Lead, Mark, Outcome, Parts, Physique, Session, Slot, dollars,
};
use super::packs::{self, Base, Stopped, Tune};
use super::pads::Pad;
use super::prefs::{Build, DEPOSITS, Fav, FavKind, MOST_BUILDS, MOST_FAVORITES, MOST_LOADOUT, MOST_RECENT, Prefs};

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
    /// Health, and items the game's inventory takes (Zombix, Adrenaline...).
    Consumables,
    Money,
    Wardrobe,
    /// The outfits of the character (or of whom the Wardrobe says).
    Outfits,
    /// The looks saved.
    Looks,
    /// Lucia's and Jason's body: fat, muscle, the game's body morphs, presets.
    Body,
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
    /// Who the player is: the actors' browser.
    PlayAs,
    /// The actors of one kind ([`Kind`] as a number).
    Actors(u8),
    ActorSearch,
    ActorRecent,
    ActorFavorites,
    /// One actor: Play As, or Spawn Nearby.
    Actor(u64),
    WeaponSearch,
    /// The vehicles saved with what this menu gave them.
    Builds,
    /// The parts of the vehicle the player is in, a row a category.
    Parts,
    Fun,
    /// The community packs in the player's packs folder.
    Packs,
    /// One pack, by its place in the list.
    Pack(u16),
}

impl Live {
    /// The pages the first page lists, in its order.
    pub(super) const PAGES: [Live; 10] = [
        Live::Player,
        Live::Consumables,
        Live::Money,
        Live::Wardrobe,
        Live::Vehicle,
        Live::Weapons,
        Live::Teleport,
        Live::World,
        Live::Fun,
        Live::Favorites,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            Live::Home => "Chocolate Menu",
            Live::Player => "Player & Movement",
            Live::Consumables => "Health & Consumables",
            Live::Money => "Money & Banking",
            Live::Wardrobe => "Wardrobe",
            Live::Outfits => "Outfits",
            Live::Looks => "Saved Looks",
            Live::Body => "Body & Physique",
            Live::Vehicle => "Vehicles",
            Live::VehicleClasses => "Spawn Vehicle",
            Live::Vehicles(_) => "Spawn Vehicle",
            Live::VehicleSearch => "Vehicle Search",
            Live::Weapons => "Weapons & Ammo",
            Live::WeaponClasses => "Give Weapon",
            Live::WeaponsOf(_) => "Give Weapon",
            Live::World => "World & Weather",
            Live::PlayAs => "Play As",
            Live::Actors(k) => Kind::ALL[usize::from(k).min(3)].title(),
            Live::ActorSearch => "Actor Search",
            Live::ActorRecent => "Recently Used",
            Live::ActorFavorites => "Favorite Actors",
            Live::Actor(_) => "Actor",
            Live::WeaponSearch => "Weapon Search",
            Live::Builds => "Saved Builds",
            Live::Parts => "Customize",
            Live::Fun => "Glitches & Fun",
            Live::Packs => "Community Packs",
            Live::Pack(_) => "Pack",
            Live::Teleport => "Teleport",
            Live::Places(_) => "Places",
            Live::Character => "Story Lead Swap",
            Live::Favorites => "Favorites",
            Live::Engine => "Engine Status",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Live::Player => "Health, stamina, god mode, Never Wanted, super jump and run.",
            Live::Consumables => {
                "Heal, refill stamina and cores, and give medical items and food (Adrenaline, Zombix...)."
            }
            Live::Money => "The BuckMe bank balance and pocket cash, deposits of any amount.",
            Live::Wardrobe => "Outfits worn at once, saved looks, Restore Original.",
            Live::Vehicle => "Spawn, duplicate, repair, paint, parts, upgrades, fuel.",
            Live::Weapons => "Give any weapon, a saved loadout, ammo, no reload.",
            Live::Fun => "Low gravity, moon jump, super speed, car jump, random traffic; Reset All Effects.",
            Live::Packs => "Characters made by players: data-only packs with looks and abilities.",
            Live::PlayAs => "Play as another character or an animal, or spawn one nearby.",
            Live::Character => "Which story character each lead is, through the game's own swap.",
            Live::Teleport => "To your map waypoint, or to a named place.",
            Live::World => "Time, weather, gravity, traffic, props, and Clean Up of what was spawned.",
            Live::Favorites => "The vehicles, weapons, places, outfits and actors you marked (Tab, or Y on a pad).",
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
    pub actor_search: String,
    pub weapon_search: String,
    /// The wardrobe piece "Remove Item" takes off.
    piece: usize,
    ammo: usize,
    /// Of [`PRESETS`]: the physique preset chosen.
    body_preset: usize,
    /// Of [`GIVE`]: how many of an item one press gives.
    give: usize,
    /// The weapons given from this menu in this run, the latest last.
    given: Vec<Fav>,
    /// The row asked to be pressed again before it acts.
    armed: Option<u64>,
    /// Effects of Glitches & Fun that are the menu's to undo.
    moon: bool,
    slow: bool,
    randomizer: bool,
    /// A count mixed into the random picks.
    rolls: u64,
    /// The community packs, and the abilities of the one played as.
    pub packs: PackState,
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
            actor_search: String::new(),
            weapon_search: String::new(),
            piece: 0,
            ammo: 2,
            body_preset: 0,
            give: 1,
            given: Vec::new(),
            armed: None,
            moon: false,
            slow: false,
            randomizer: false,
            rolls: 0,
            packs: PackState::default(),
        }
    }
}

/// The packs folder as last listed, and the pack played as.
#[derive(Debug, Clone, Default)]
pub(super) struct PackState {
    /// The packs folder (none: no folder of the player's could be found).
    pub dir: Option<PathBuf>,
    pub found: Vec<packs::Found>,
    pub powers: packs::Powers,
    /// A pack's look was put on a story lead: Restore undoes it as well.
    look: bool,
    /// What the last Import said, a line a folder.
    imported: Vec<String>,
}

impl PackState {
    /// Lists the packs folder anew.
    pub fn list(&mut self) {
        self.found = self.dir.as_deref().map(packs::discover).unwrap_or_default();
    }
}

const GRAVITY: [(&str, f32); 5] = [("Normal", 1.0), ("Moon", 0.16), ("Low", 0.4), ("Zero", 0.0), ("Heavy", 2.0)];
const DENSITY: [(&str, f32); 5] = [("None", 0.0), ("Half", 0.5), ("Normal", 1.0), ("Double", 2.0), ("Triple", 3.0)];
/// Gravity's place in [`GRAVITY`] for the effects that set it.
const NORMAL_GRAVITY: usize = 0;
const MOON_GRAVITY: usize = 1;
const LOW_GRAVITY: usize = 2;
/// The game's speed in slow motion.
const SLOW_MOTION: f32 = 0.35;
/// The pieces "Remove Item" takes off, and the engine's group of each.
const PIECES: [(&str, u8); 11] = [
    ("Hat", 0),
    ("Glasses", 1),
    ("Mask", 2),
    ("Jacket", 3),
    ("Top", 4),
    ("Bottoms", 6),
    ("Dress", 7),
    ("Footwear", 8),
    ("Bag", 9),
    ("Watch", 10),
    ("Gloves", 11),
];
const AMMO: [u32; 6] = [30, 60, 120, 250, 500, 999];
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

/// What an actor is listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Story,
    Civilian,
    Law,
    Animal,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Story, Kind::Civilian, Kind::Law, Kind::Animal];

    fn title(self) -> &'static str {
        match self {
            Kind::Story => "Story Characters",
            Kind::Civilian => "Civilians",
            Kind::Law => "Law Enforcement",
            Kind::Animal => "Animals",
        }
    }
}

/// A character or animal model the game has: one to play as, or to spawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Actor {
    pub name: String,
    /// The game's own name of the model (empty where it is not known).
    pub model: String,
    pub kind: Kind,
    pub hash64: u64,
}

impl Actor {
    /// Lives in water: not played on land by chance.
    fn aquatic(&self) -> bool {
        self.kind == Kind::Animal && self.model.to_ascii_lowercase().starts_with("crf_")
    }

    fn dog(&self) -> bool {
        self.kind == Kind::Animal && format!("{} {}", self.name, self.model).to_ascii_lowercase().contains("dog")
    }
}

/// An inventory item the game lists (`names.json`'s `items`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Item {
    pub name: String,
    pub desc: String,
    pub category: String,
    pub hash: u32,
}

/// The groups of items the Health & Consumables page gives, in its order.
const ITEM_GROUPS: [&str; 2] = ["Medical & Buffs", "Food & Snacks"];
/// How many of an item one press gives.
const GIVE: [u32; 4] = [1, 5, 10, 25];

/// A body morph of the game's (`names.json`'s `body_morphs`): an expression
/// of the character's body, by hash, in the game's own range.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Morph {
    pub region: String,
    pub name: String,
    pub hash: u32,
    pub min: f32,
    pub max: f32,
}

/// The Body page's regions, in its order: the lower body first.
const REGIONS: [&str; 8] = [
    "Glutes / Buttocks",
    "Hips & Waist",
    "Legs",
    "Belly & Torso",
    "Bust / Chest",
    "Back & Shoulders",
    "Arms",
    "Neck",
];
/// A press of Left or Right on a morph, and on fat or muscle.
const MORPH_STEP: f32 = 0.25;
const FAT_STEP: f32 = 0.1;

/// The physique presets, by name; each built from the game's own morphs
/// ([`preset`]).
const PRESETS: [&str; 11] = [
    "Default",
    "Slim",
    "Fit",
    "Athletic",
    "Curvy",
    "Muscular",
    "Max Muscle",
    "Heavy",
    "Max Fat",
    "Max Lower Body",
    "Random",
];

/// A muscle morph (the game's range starts at -0.5), not a size or weight one.
fn is_muscle(m: &Morph) -> bool {
    m.min > -0.75
}

/// The preset `name` built from `morphs` (a morph a preset names that the
/// game does not list is left out); `seed` for Random.
fn preset(name: &str, morphs: &[Morph], seed: u64) -> Physique {
    let mut p = Physique::default();
    let set = |p: &mut Physique, morph: &str, v: f32| {
        if let Some(m) = morphs.iter().find(|m| m.name.eq_ignore_ascii_case(morph)) {
            p.set_morph(m.hash, v.clamp(m.min, m.max));
        }
    };
    match name {
        "Slim" => {
            p.fat = -0.6;
            for (m, v) in [
                ("Belly / Stomach Size", -0.6),
                ("Waist / Love Handles", -0.6),
                ("Thighs Weight", -0.4),
                ("Upper Arms Weight", -0.4),
            ] {
                set(&mut p, m, v);
            }
        }
        "Fit" => {
            (p.fat, p.muscle) = (-0.3, 0.4);
            for (m, v) in [("Abs / Core Muscle", 0.7), ("Waist / Obliques", 0.4)] {
                set(&mut p, m, v);
            }
        }
        "Athletic" => {
            (p.fat, p.muscle) = (-0.2, 0.7);
            for (m, v) in [
                ("Abs / Core Muscle", 0.9),
                ("Thighs / Quads Muscle", 0.7),
                ("Buttocks Muscle", 0.7),
                ("Shoulders / Delts", 0.6),
                ("Calves Muscle", 0.5),
            ] {
                set(&mut p, m, v);
            }
        }
        "Curvy" => {
            p.fat = 0.2;
            for (m, v) in [
                ("Hips Width", 0.9),
                ("Buttocks Size", 1.0),
                ("Buttocks Weight", 0.7),
                ("Thighs Weight", 0.7),
                ("Waist / Love Handles", -0.3),
                ("Breasts Size", 0.5),
            ] {
                set(&mut p, m, v);
            }
        }
        "Muscular" | "Max Muscle" => {
            let max = name == "Max Muscle";
            (p.fat, p.muscle) = (if max { 0.0 } else { -0.2 }, 1.0);
            for m in morphs.iter().filter(|m| is_muscle(m)) {
                p.set_morph(m.hash, if max { m.max } else { 1.0f32.min(m.max) });
            }
        }
        "Heavy" | "Max Fat" => {
            let max = name == "Max Fat";
            p.fat = if max { 1.0 } else { 0.7 };
            for m in morphs.iter().filter(|m| !is_muscle(m)) {
                p.set_morph(m.hash, if max { m.max } else { 0.8f32.min(m.max) });
            }
        }
        "Max Lower Body" => {
            for m in morphs.iter().filter(|m| {
                [
                    "Buttocks Size",
                    "Buttocks Weight",
                    "Hips Width",
                    "Thighs Weight",
                ]
                .iter()
                .any(|n| m.name.eq_ignore_ascii_case(n))
            }) {
                p.set_morph(m.hash, m.max);
            }
            for (m, v) in [("Buttocks Muscle", 1.0), ("Calves Weight", 0.8)] {
                set(&mut p, m, v);
            }
        }
        "Random" => {
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut next = || {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 11) as f32 / (1u64 << 53) as f32
            };
            (p.fat, p.muscle) = (next() * 1.4 - 0.6, next() * 1.2 - 0.3);
            for m in morphs {
                // Half the morphs moved, each within a gentle part of its range.
                if next() < 0.5 {
                    p.set_morph(m.hash, (m.min * 0.5) + next() * (m.max - m.min) * 0.6);
                }
            }
        }
        _ => {}
    }
    p
}

/// A weapon the game lists.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Weapon {
    pub name: String,
    pub model: String,
    pub class: String,
    pub hash32: u32,
    pub award: u32,
    pub ammo_award: u32,
    /// Its ammo as an item of the inventory (zero where it has none).
    pub ammo_item: u32,
}

impl Weapon {
    fn give(&self) -> Cmd {
        Cmd::GiveWeapon { hash32: self.hash32, award_hash32: self.award, ammo_award_hash32: self.ammo_award, equip: true }
    }
}

/// The game as the pages need it: [`Game`], and what the engine lists.
pub(super) trait World: Game {
    fn flag(&self, flag: Flag) -> bool;
    fn set_flag(&mut self, flag: Flag, on: bool);
    fn vehicles(&self) -> Vec<Vehicle>;
    /// The character and animal models the running game has.
    fn actors(&self) -> Vec<Actor>;
    fn weapons(&self) -> Vec<Weapon>;
    /// The game's body morphs (`names.json`'s `body_morphs`).
    fn body_morphs(&self) -> Vec<Morph>;
    /// The inventory items of [`ITEM_GROUPS`].
    fn items(&self) -> Vec<Item>;
    /// Outfits: handle, name, and whose ("F", "M", "U").
    fn outfits(&self) -> Vec<(u32, String, String)>;
    /// A setting of the engine's that a pack's ability tunes.
    fn tune(&mut self, tune: Tune);
    /// The names of the looks the engine's loader reads from a pack's folder.
    fn pack_outfits(&self, folder: &Path) -> Vec<String>;
    /// Puts look `outfit` of the pack in `folder` on the player, through
    /// the engine's loader and its game-thread applier: what was queued.
    fn wear_pack(&mut self, folder: &Path, outfit: usize) -> Result<String, String>;
    /// Keeps the outfit worn as a look, with the body it sets when worn
    /// ([`look_body`]): the look's name, or why it was not kept.
    fn save_look(&mut self, body: (f32, f32, u16, f32)) -> Result<String, String>;
    /// The pads as the title gets them, for the engine's own reads of the
    /// pad (Car Jump on RB, Horn Boost on L3, Fast Run, an animal's moves):
    /// at rest while the menu is open. Every poll of the input.
    fn pad(&mut self, pad: &Pad);
}

/// A pad as the engine's bridge takes it (`eng::sync_gamepad`): the button
/// bits as they are (GameInput's, the engine's `PAD_*` in `hook.rs`), the
/// triggers 0 to 255, the left stick -1 to 1, up positive.
pub(super) fn bridge(pad: &Pad) -> (u32, u8, u8, f32, f32) {
    let trigger = |t: f32| (t.clamp(0.0, 1.0) * 255.0).round() as u8;
    (
        pad.buttons,
        trigger(pad.left_trigger),
        trigger(pad.right_trigger),
        pad.left_x,
        pad.left_y,
    )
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
    ActorSearch,
    WeaponSearch,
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
    /// Reads the parts of the vehicle the player is in, and opens them.
    Customize,
    /// Fits the part before or after in a category of parts.
    Part(u32),
    SavePlace,
    Favorite(Fav),
    PlayAs(u64),
    SpawnActor(u64),
    RestoreCharacter,
    /// A random actor of a kind, played as.
    Random(Kind),
    Dog,
    Weapon(u32),
    SaveLoadout,
    GiveLoadout,
    AmmoAmount,
    AddAmmo,
    /// Left and Right choose a physique preset; Enter gives it.
    BodyPreset,
    BodyFat,
    BodyMuscle,
    /// A body morph, by its hash.
    Morph(u32),
    /// The other lead's physique, onto the one played.
    BodyCopy,
    BodySave,
    BodyLoad,
    BodyRestore,
    /// How many of an item one press gives.
    GiveAmount,
    /// Gives the inventory item (its hash).
    Item(u32),
    /// A command sent at the second press.
    Twice(Cmd),
    RemovePiece,
    Strip,
    SaveBuild,
    Build(usize),
    Cleanup,
    LowGravity,
    Moon,
    Slow,
    Randomizer,
    ResetFun,
    SpawnRandom,
    PackImport,
    PackReload,
    PackPlay(u16),
    PackSpawn(u16),
    PackOn(u16),
    PackOutfit(u16, u16),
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

/// The parts the engine's last scan read, with what it read before of the
/// same vehicle ([`Parts::seen`]); a part the game gives no name is
/// named by its place.
fn parts_read() -> Parts {
    static SEEN: Mutex<Parts> = Mutex::new(Parts {
        vehicle: 0,
        slots: Vec::new(),
    });
    let (vehicle, cats) = hook::lsc_categories_snapshot();
    let slots = cats
        .into_iter()
        .map(|c| Slot {
            cat: c.cat_hash,
            parts: c
                .items
                .iter()
                .enumerate()
                .map(|(i, &h)| {
                    (
                        h,
                        c.item_names
                            .get(i)
                            .filter(|n| !n.trim().is_empty())
                            .cloned()
                            .unwrap_or_else(|| format!("Part {}", i + 1)),
                    )
                })
                .collect(),
            name: c.label,
            fitted: c.current_item,
        })
        .collect();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    *seen = Parts::seen(&seen, vehicle, slots);
    seen.clone()
}

/// The game, through the engine. What it reads is kept a moment: the
/// facts for one poll of the input (the input thread polls every 8 ms, and
/// a press and the panel drawn after it read them more than once), the
/// engine's lists for [`LISTS`].
#[derive(Default)]
pub(super) struct Real {
    facts: Option<(Instant, Facts)>,
    lists: std::cell::RefCell<Lists>,
}

/// The engine's lists as last read, each with when.
#[derive(Default)]
struct Lists {
    vehicles: Option<(Instant, Vec<Vehicle>)>,
    outfits: Option<(Instant, Vec<(u32, String, String)>)>,
    actors: Option<(Instant, Vec<Actor>)>,
    weapons: Option<(Instant, Vec<Weapon>)>,
    items: Option<(Instant, Vec<Item>)>,
    morphs: Option<(Instant, Vec<Morph>)>,
}

/// How long the facts read are used: less than one poll of the input.
const FRESH: Duration = Duration::from_millis(5);
/// How long a list read from the engine is used before it is read again.
/// The catalogs are scanned once after the engine attaches; the outfits are
/// a scan of the game's memory each time (thousands of reads), which the
/// first page and the wardrobe asked for at every redraw and press.
const LISTS: Duration = Duration::from_secs(2);

/// The list kept in `slot`, or `read` anew when it is older than [`LISTS`]
/// at `now` or empty (an engine still scanning gives none yet).
fn kept<T: Clone>(
    slot: &mut Option<(Instant, Vec<T>)>,
    now: Instant,
    read: impl FnOnce() -> Vec<T>,
) -> Vec<T> {
    if let Some((at, list)) = slot
        && !list.is_empty()
        && now.saturating_duration_since(*at) < LISTS
    {
        return list.clone();
    }
    let list = read();
    *slot = Some((now, list.clone()));
    list
}

/// The tick count seen last and when it last moved.
static WATCH: Mutex<(u64, Option<Instant>)> = Mutex::new((0, None));
/// The game's tick is taken to stand still after this long without one.
const STILL: Duration = Duration::from_secs(2);
/// While the menu is open the game is asked this often to read what the
/// pages show (the outfit worn, the wanted state, the cash): on its own
/// thread, an inventory walk among it. Closed, it is asked only for the
/// action under way that needs it ([`super::actions`]).
pub(super) const PROBE: Duration = Duration::from_secs(1);

impl Game for Real {
    fn facts(&mut self) -> Facts {
        let now = Instant::now();
        if let Some((at, f)) = &self.facts
            && now.saturating_duration_since(*at) < FRESH
        {
            return f.clone();
        }
        let f = read_facts(now);
        self.facts = Some((now, f.clone()));
        f
    }

    fn send(&mut self, cmd: Cmd) -> bool {
        eng::enqueue(cmd)
    }
}

/// What the engine keeps of the game, read at `now`. Nothing is asked of
/// the game's thread here.
fn read_facts(now: Instant) -> Facts {
    {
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
        let moving = {
            let mut w = WATCH.lock().unwrap_or_else(|e| e.into_inner());
            if w.0 != s.ticks {
                // The first count seen says nothing of whether it moves.
                let seen_before = w.0 != 0;
                w.0 = s.ticks;
                if seen_before {
                    w.1 = Some(now);
                }
            }
            w.1.is_some_and(|at| now.saturating_duration_since(at) < STILL)
        };
        let ready = moving && hook::live_player_ready() && s.world.ped_ptr > 0x10000;
        let d = hook::live_diag_snapshot();
        // What the game's inventory has taken from the engine (Health & Consumables).
        let given = hook::wave8_status();
        static WANTED: OnceLock<u64> = OnceLock::new();
        let wanted_at = *WANTED.get_or_init(|| offset("wanted_level_off"));
        let wanted = (d.wanted_comp > 0x10000 && wanted_at != 0)
            .then(|| eng::trainer::safe_read::<i32>(d.wanted_comp.wrapping_add(wanted_at) as usize))
            .flatten()
            .filter(|n| (0..=6).contains(n));
        let vehicle = if s.world.in_vehicle && s.world.current_veh_ptr > 0x10000 { s.world.current_veh_ptr } else { 0 };
        let model = model_of(s.world.ped_ptr);
        let lead = match model {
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
            parts: parts_read(),
            spawned: d.last_spawned_veh,
            spawns: hook::spawn_success_count(),
            spawn_pending: hook::has_pending_spawn(),
            outfit: hook::active_outfit_handle(),
            lead,
            model,
            original: hook::orig_player_skin_hash64(),
            animal: hook::is_animal_player(),
            actors: hook::ped_spawn_success_count(),
            props: hook::prop_spawn_success_count(),
            dead: s.health.is_some_and(|(hp, _)| hp <= 0.5),
            health: s.health,
            items_given: given.inv_items_given,
            last_item: given.inv_last_item_hash,
            weapon_hits: d.probe_wep_hits,
        }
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
        kept(
            &mut self.lists.borrow_mut().vehicles,
            Instant::now(),
            || {
                eng::vehicles()
                    .into_iter()
                    .map(|v| Vehicle {
                        name: if v.name.is_empty() {
                            v.model_name.clone()
                        } else {
                            v.name
                        },
                        model: v.model_name,
                        class: v.category,
                        hash64: v.hash64,
                    })
                    .collect()
            },
        )
    }

    fn outfits(&self) -> Vec<(u32, String, String)> {
        kept(
            &mut self.lists.borrow_mut().outfits,
            Instant::now(),
            eng::live_or_catalog_outfits,
        )
    }

    fn tune(&mut self, tune: Tune) {
        match tune {
            Tune::FlightSpeed(speed) => hook::set_noclip_speed(speed),
            Tune::Damage(mult) => hook::set_weapon_damage_mult(mult),
        }
    }

    fn pack_outfits(&self, folder: &Path) -> Vec<String> {
        // The pack page asks on every key and every redraw check (4 a second),
        // under the menu's lock on the input thread: the files are read again
        // only when one of them changes (`folder_stamp`).
        static SEEN: Mutex<Vec<(PathBuf, FolderStamp, Vec<String>)>> = Mutex::new(Vec::new());
        let stamp = folder_stamp(folder);
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, names)) = seen.iter().find(|(f, s, _)| f == folder && *s == stamp) {
            return names.clone();
        }
        let names: Vec<String> =
            eng::custom_chars::load_pack_from_dir(folder).map(|p| p.outfits.into_iter().map(|o| o.name).collect()).unwrap_or_default();
        seen.retain(|(f, _, _)| f != folder);
        seen.push((folder.to_owned(), stamp, names.clone()));
        names
    }

    fn wear_pack(&mut self, folder: &Path, outfit: usize) -> Result<String, String> {
        let pack = eng::custom_chars::load_pack_from_dir(folder).ok_or("the engine's loader could not read the pack")?;
        let spec = pack.build_apply_spec(outfit, false).ok_or("the pack has no such look")?;
        let label = spec.label.clone();
        hook::enqueue_custom_character(spec);
        Ok(label)
    }

    fn save_look(
        &mut self,
        (fat, muscle, height, scale): (f32, f32, u16, f32),
    ) -> Result<String, String> {
        eng::save_current_look(None, fat, muscle, height, scale)
    }

    fn pad(&mut self, pad: &Pad) {
        // Not started: nothing reads the bridge, and nothing is written.
        if started().get().is_some_and(Result::is_ok) {
            let (buttons, lt, rt, lx, ly) = bridge(pad);
            eng::sync_gamepad(buttons, lt, rt, lx, ly);
        }
    }

    fn actors(&self) -> Vec<Actor> {
        kept(
            &mut self.lists.borrow_mut().actors,
            Instant::now(),
            read_actors,
        )
    }

    fn body_morphs(&self) -> Vec<Morph> {
        kept(
            &mut self.lists.borrow_mut().morphs,
            Instant::now(),
            read_morphs,
        )
    }

    fn items(&self) -> Vec<Item> {
        kept(
            &mut self.lists.borrow_mut().items,
            Instant::now(),
            read_items,
        )
    }

    fn weapons(&self) -> Vec<Weapon> {
        kept(
            &mut self.lists.borrow_mut().weapons,
            Instant::now(),
            read_weapons,
        )
    }
}

fn read_actors() -> Vec<Actor> {
        eng::peds()
            .into_iter()
            .filter(|p| p.hash64 != 0)
            .map(|p| {
                let kind = match p.category {
                    eng::names::PedCatalogCategory::Animal => Kind::Animal,
                    eng::names::PedCatalogCategory::Player => Kind::Story,
                    // The story's cast: the models its scenes use.
                    _ if p.model_name.to_ascii_lowercase().starts_with("cs_") => Kind::Story,
                    _ if p.is_law => Kind::Law,
                    _ => Kind::Civilian,
                };
                let name = [&p.display_name, &p.name, &p.model_name].into_iter().find(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| format!("{:016X}", p.hash64));
                Actor { name, model: p.model_name, kind, hash64: p.hash64 }
            })
            .collect()
}

fn read_morphs() -> Vec<Morph> {
        eng::names::body_morphs()
            .into_iter()
            .filter(|m| m.expr_hash != 0 && m.min < m.max)
            .map(|m| Morph {
                region: m.region,
                name: m.name,
                hash: m.expr_hash,
                min: m.min,
                max: m.max,
            })
            .collect()
}

fn read_items() -> Vec<Item> {
        ITEM_GROUPS
            .iter()
            .flat_map(|g| eng::names::inventory_items_by_category(g))
            .filter(|it| it.item_hash != 0)
            .map(|it| Item {
                name: it.name,
                desc: it.desc,
                category: it.category,
                hash: it.item_hash,
            })
            .collect()
}

fn read_weapons() -> Vec<Weapon> {
    eng::weapons()
        .into_iter()
        .map(|w| Weapon {
            name: if w.name.is_empty() {
                w.model_name.clone()
            } else {
                w.name
            },
            model: w.model_name,
            class: w.category,
            hash32: w.hash32,
            award: w.award_hash32,
            ammo_award: w.ammo_award_hash32,
            ammo_item: if w.in_inv_db { w.ammo_hash32 } else { 0 },
        })
        .collect()
}

/// Whether the engine's address table has every one of `keys` for this
/// game build: a row whose action needs one it lacks is left out.
fn bound(keys: &[&str]) -> bool {
    keys.iter().all(|k| offset(k) != 0)
}

/// What changing who the player is needs, and spawning an actor.
const ACTOR_KEYS: [&str; 4] = ["create_ped_direct", "ped_params_ctor", "add_ped_to_world", "request_model_by_id"];

fn actors_bound() -> bool {
    static BOUND: OnceLock<bool> = OnceLock::new();
    *BOUND.get_or_init(|| bound(&ACTOR_KEYS))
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
const TOGGLES: [(Flag, Option<fn(bool) -> Cmd>); 26] = [
    (Flag::Loop(hook::LOOP_VEH_CAR_JUMP), None),
    (Flag::Loop(hook::LOOP_RAINBOW_TRAFFIC), None),
    (Flag::Loop(hook::LOOP_VEH_HORN_BOOST), None),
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
    TOGGLES.iter().filter(|t| g.flag(t.0)).count()
        + [l.clock_frozen, l.slow, l.randomizer, l.gravity != NORMAL_GRAVITY].into_iter().filter(|on| *on).count()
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

/// Whether a name or a model's own name has what was typed.
/// A model's own name is matched whatever joins its parts ("cs cal" finds
/// `cs_cal`): the keyboard's underscore is not typed here.
fn has(search: &str, name: &str, model: &str) -> bool {
    let s = search.trim().to_lowercase();
    let squash = |t: &str| t.chars().filter(|c| !matches!(c, '_' | '-' | ' ')).collect::<String>().to_lowercase();
    !s.is_empty() && (name.to_lowercase().contains(&s) || (!squash(&s).is_empty() && squash(model).contains(&squash(&s))))
}

fn actor_fav(a: &Actor) -> Fav {
    Fav { kind: FavKind::Actor, key: a.hash64, name: a.name.clone() }
}

/// An actor's row: it opens the actor's own page.
fn actor_entry(a: &Actor, p: &Prefs) -> Entry {
    let star = if p.favorites.iter().any(|f| f.kind == FavKind::Actor && f.key == a.hash64) { "*" } else { "" };
    let about = if a.model.is_empty() { "Enter: Play As, or Spawn Nearby. Tab or Y: favorite.".to_owned() } else { format!("Model {}. Enter: Play As, or Spawn Nearby. Tab or Y: favorite.", a.model) };
    let mut e = entry(a.name.clone(), about, Shown::Opens(Live::Actor(a.hash64), star.into()), Run::Open(Live::Actor(a.hash64)));
    e.key = a.hash64;
    e.fav = Some(actor_fav(a));
    e
}

fn sorted(mut list: Vec<Actor>) -> Vec<Actor> {
    list.sort_by(|a, b| a.name.cmp(&b.name).then(a.hash64.cmp(&b.hash64)));
    list
}

/// The dog "Play as a Dog" is: a breed asked for first where the game has it.
fn dog(actors: &[Actor]) -> Option<Actor> {
    let dogs = sorted(actors.iter().filter(|a| a.dog()).cloned().collect());
    ["rottweiler", "shepherd", "labrador", "retriever"]
        .iter()
        .find_map(|breed| dogs.iter().find(|d| format!("{} {}", d.name, d.model).to_ascii_lowercase().contains(breed)))
        .or(dogs.first())
        .cloned()
}

/// A pick among `n` that differs from press to press (no more is asked of it).
fn pick(seed: u64, n: usize) -> usize {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x % n.max(1) as u64) as usize
}

/// Who the player is, in words.
fn playing(g: &dyn World, f: &Facts) -> String {
    match (f.lead, f.model) {
        (Some(lead), _) => lead.name().to_owned(),
        (None, 0) => "-".to_owned(),
        (None, model) => g.actors().into_iter().find(|a| a.hash64 == model).map_or("another model".to_owned(), |a| a.name),
    }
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
    /// The menu's actions: Lucia's and Jason's physiques among them.
    pub a: &'a Actions,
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
                    "Spawn & Enter",
                    "Enter spawns it on clear ground beside you and seats you once it is there. Left and Right choose; Vehicles has search.",
                    Shown::Choice(chosen.unwrap_or_else(|| "choose".into())),
                    Run::SpawnChosen,
                ),
                entry(
                    "Duplicate & Enter",
                    "Another of the vehicle you are in, and you in it; the first stays. Paint and upgrades this menu gave are copied.",
                    Shown::Info(vehicle),
                    Run::Duplicate,
                ),
                entry("Clear Wanted Level", "Sets the wanted level to zero and reads it back. Never Wanted is a toggle of its own, under Player.", Shown::Info(wanted), Run::ClearWanted),
            ];
            if actors_bound() {
                out.insert(2, entry(
                    "Play As",
                    "Become another character or an animal, or spawn one nearby. Search, favorites, and Restore Original Character.",
                    Shown::Opens(Live::PlayAs, playing(g, f)),
                    Run::Open(Live::PlayAs),
                ));
            }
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
            toggle(g, "Unlimited Stamina", "Stamina never runs out.", hook::LOOP_INF_STAMINA),
            entry("Clear Wanted Level", "Sets the wanted level to zero and reads it back.", Shown::Button, Run::ClearWanted),
            toggle(g, "Never Wanted", "Keeps the wanted level at zero until you turn this off.", hook::LOOP_NEVER_WANTED),
            entry("Wanted Level", "Left and Right set the stars, 0 to 6.", Shown::Choice(l.wanted.to_string()), Run::Step(Stepper::Wanted)),
            button("Clear Bounty & Heat", "Bounties and police heat are wiped.", Cmd::ClearBountyAndHeat),
            toggle(g, "Super Jump", "Jump much higher.", hook::LOOP_SUPER_JUMP),
            toggle(g, "Fast Run", "Run much faster.", hook::LOOP_SUPER_RUN),
            toggle(g, "Fast Swim", "Swim much faster.", hook::LOOP_SUPER_SWIM),
            toggle(g, "No Ragdoll", "You are never knocked down.", hook::LOOP_NO_RAGDOLL),
            toggle(g, "Seatbelt", "You are never thrown from a vehicle.", hook::LOOP_SEATBELT),
            toggle(g, "Invisible", "Nobody sees you.", hook::LOOP_INVISIBLE),
            toggle(g, "Ignored by Everyone", "Police and people leave you alone.", hook::LOOP_IGNORED_BY_ALL),
            toggle(g, "Never Drown", "You can stay under water.", hook::LOOP_NEVER_DROWN),
            // The engine's `MaxAllPlayerStats` raises no stat: it fills the
            // cores, health and armour, cleans the character and turns off
            // the reload, weapon-blocking and wear penalties.
            button(
                "Refill & Clean (No Penalties)",
                "Health, cores and armour full, damage marks cleaned; the reload, weapon-blocking and wear penalties off. Stats such as Strength or Cardio are not changed.",
                Cmd::MaxAllPlayerStats,
            ),
            button(
                "Clean Player",
                "Blood, dirt and damage marks removed.",
                Cmd::CleanPedDamage,
            ),
        ],
        Live::Consumables => {
            let health = match f.health {
                Some((hp, most)) if ready && most > 0.0 => {
                    format!("{:.0} / {:.0}", hp.max(0.0), most)
                }
                _ => "-".to_owned(),
            };
            let mut out = vec![
                entry(
                    "Health",
                    "Your health and its most, as the game gives them now.",
                    Shown::Info(health),
                    Run::Nothing,
                ),
                button(
                    "Heal",
                    "Full health, and your vehicle repaired.",
                    Cmd::ReplenishAndRepair,
                ),
                button(
                    "Refill Stamina & Cores",
                    "Health, stamina, the survival and special cores and the focus bar, full.",
                    Cmd::ReplenishAllCores,
                ),
                entry(
                    "Amount",
                    "How many of an item one press gives; Left and Right on an item change it too.",
                    Shown::Choice(GIVE[l.give].to_string()),
                    Run::GiveAmount,
                ),
            ];
            let items = g.items();
            if items.is_empty() {
                out.push(waiting("No items listed yet"));
            }
            for group in ITEM_GROUPS {
                for it in items
                    .iter()
                    .filter(|it| it.category.eq_ignore_ascii_case(group))
                {
                    let about = if it.desc.is_empty() {
                        group.to_owned()
                    } else {
                        format!("{}. {group}.", it.desc.trim_end_matches('.'))
                    };
                    let mut e = entry(
                        it.name.clone(),
                        format!(
                            "{about} Enter gives {}; the game's inventory confirms it.",
                            GIVE[l.give]
                        ),
                        Shown::Button,
                        Run::Item(it.hash),
                    );
                    e.key = u64::from(it.hash);
                    out.push(e);
                }
            }
            out
        }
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
                entry(
                    "Body & Physique",
                    "Lucia's and Jason's body: fat, muscle, glutes, hips, thighs and the rest of the game's body morphs; presets, save and restore.",
                    Shown::Opens(Live::Body, String::new()),
                    Run::Open(Live::Body),
                ),
                entry(
                    "Next Outfit",
                    "The next outfit of the list, worn at once. Left: the one before.",
                    Shown::Button,
                    Run::OutfitStep,
                ),
                entry(
                    "Browse Outfits",
                    "Every outfit listed; Enter wears one.",
                    Shown::Opens(Live::Outfits, n.to_string()),
                    Run::Open(Live::Outfits),
                ),
                entry(
                    "Outfits Of",
                    "Whose outfits are listed. The current character is read from the game; a character it cannot tell is shown everyone's.",
                    Shown::Choice(whose),
                    Run::Step(Stepper::Whose),
                ),
                entry(
                    "Restore Original Outfit",
                    "The outfit worn before this menu changed it or took pieces off.",
                    Shown::Button,
                    Run::RestoreOutfit,
                ),
                entry(
                    "Save Current Look",
                    "The outfit and accessories as they are now, kept as a look, with the body as this menu set it (neutral if it set none) at the character's own height.",
                    Shown::Button,
                    Run::SaveLook,
                ),
                entry(
                    "Saved Looks",
                    "Looks kept; Enter wears one.",
                    Shown::Opens(Live::Looks, eng::saved_outfits().len().to_string()),
                    Run::Open(Live::Looks),
                ),
                button(
                    "Random Outfit",
                    "A random outfit from your character's wardrobe.",
                    Cmd::RandomizePlayerWardrobe,
                ),
            ];
            for (slot, name) in SLOTS.iter().enumerate() {
                out.push(entry(*name, "Left and Right step this part of the outfit.", Shown::Choice("< >".into()), Run::Step(Stepper::Slot(slot as u8))));
            }
            out.push(entry(
                "Remove Item",
                "Left and Right choose a piece; Enter takes it off. Restore Original Outfit puts the outfit back.",
                Shown::Choice(PIECES[l.piece].0.into()),
                Run::RemovePiece,
            ));
            if bound(&["strip_base_outfit_hash"]) {
                out.push(entry(
                    "Remove All Clothing",
                    "Every piece that comes off is taken off; the model's own body layers stay. Restore Original Outfit undoes it.",
                    Shown::Button,
                    Run::Strip,
                ));
            }
            out.push(button("Clean Clothes", "Blood and dirt removed.", Cmd::CleanPedDamage));
            out
        }
        Live::Body => {
            let morphs = g.body_morphs();
            let lead = f.lead.filter(|_| !f.animal);
            let body = lead.map(|l| v.a.body(l).clone()).unwrap_or_default();
            let who = match lead {
                Some(l) => format!(
                    "{}{}",
                    l.name(),
                    if body.is_default() { "" } else { " (changed)" }
                ),
                None => "not Lucia or Jason".to_owned(),
            };
            let mut out = vec![
                entry(
                    "Character",
                    "Whose body these rows change: the lead you play. Lucia and Jason each keep their own; switching leads gives the other's.",
                    Shown::Info(who),
                    Run::Nothing,
                ),
                entry(
                    "Preset",
                    "Left and Right choose; Enter gives it to the body. Max Lower Body and Curvy fill out the glutes, hips and thighs.",
                    Shown::Choice(PRESETS[l.body_preset].into()),
                    Run::BodyPreset,
                ),
                entry(
                    "Body Fat",
                    "The game's body fat, -1 to 1. Left and Right change it at once.",
                    Shown::Choice(format!("{:+.1}", body.fat)),
                    Run::BodyFat,
                ),
                entry(
                    "Muscle",
                    "The game's muscle, -0.5 to 1. Left and Right change it at once.",
                    Shown::Choice(format!("{:+.1}", body.muscle)),
                    Run::BodyMuscle,
                ),
            ];
            if morphs.is_empty() {
                out.push(waiting("No body morphs listed yet"));
            }
            for region in REGIONS {
                for m in morphs.iter().filter(|m| m.region == region) {
                    let mut e = entry(
                        m.name.clone(),
                        format!(
                            "{region}: the game's own morph, {:+.1} to {:+.1}. Left and Right change it at once.",
                            m.min, m.max
                        ),
                        Shown::Choice(format!("{:+.2}", body.morph(m.hash))),
                        Run::Morph(m.hash),
                    );
                    e.key = u64::from(m.hash);
                    out.push(e);
                }
            }
            let other = match lead {
                Some(Lead::Lucia) => "Jason",
                Some(Lead::Jason) => "Lucia",
                None => "the other lead",
            };
            out.push(entry(
                format!("Copy From {other}"),
                format!("{other}'s physique as this menu keeps it, given to this body."),
                Shown::Button,
                Run::BodyCopy,
            ));
            out.push(entry(
                "Save Physique",
                "This lead's physique kept in the menu's settings file, to load again.",
                Shown::Button,
                Run::BodySave,
            ));
            let saved = lead.is_some_and(|l| !v.p.physiques[l.at()].is_empty());
            out.push(entry(
                "Load Saved Physique",
                "The physique saved for this lead, given to the body.",
                Shown::Info(if saved { "saved".into() } else { "none".into() }),
                Run::BodyLoad,
            ));
            out.push(entry(
                "Restore Default",
                "Every morph off, and fat and muscle at 0 (neutral). The game's own fat and muscle return when it next sets them.",
                Shown::Button,
                Run::BodyRestore,
            ));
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
            entry("Spawn & Enter", "The vehicle chosen on the first page, and you in it. Left and Right choose.", Shown::Choice(p.vehicle.as_ref().map_or("choose".into(), |v| v.name.clone())), Run::SpawnChosen),
            entry(
                "Duplicate & Enter",
                "Another of the vehicle you are in, beside it, and you in it; the first is left as it is.",
                Shown::Button,
                Run::Duplicate,
            ),
            entry("Save This Build", "The vehicle you are in, with the paint and upgrades this menu gave it, kept to spawn again.", Shown::Button, Run::SaveBuild),
            entry("Saved Builds", "Builds kept; Enter spawns one and seats you. Left, twice, deletes one.", Shown::Opens(Live::Builds, p.builds.len().to_string()), Run::Open(Live::Builds)),
            entry("Enter After Spawning", "For the lists under Spawn Vehicle: you are seated once the vehicle is seen to be there.", Shown::Toggle(p.enter), Run::EnterAfter),
            button("Repair", "Your vehicle as new.", Cmd::VehicleRepairSilent),
            entry("Paint", "Left and Right paint your vehicle.", Shown::Choice(PAINTS[l.paint].0.into()), Run::Paint),
            entry("Max Upgrades", "Every upgrade your vehicle can take.", Shown::Button, Run::MaxUpgrades),
            entry(
                "Customize",
                "The parts of the vehicle you are in, as the game offers them: hood, bumpers, spoiler, rims, tyres, engine, brakes and the rest.",
                Shown::Opens(
                    Live::Parts,
                    if f.vehicle != 0 && f.parts.vehicle == f.vehicle {
                        f.parts.slots.len().to_string()
                    } else {
                        String::new()
                    },
                ),
                Run::Customize,
            ),
            toggle(g, "Vehicle God Mode", "Your vehicle takes no damage.", hook::LOOP_VEH_GOD),
            toggle(g, "Auto Repair", "Damage is repaired as it happens.", hook::LOOP_VEH_AUTO_REPAIR),
            toggle(g, "Infinite Fuel", "The tank never empties.", hook::LOOP_VEH_INF_FUEL),
            button("Refill Fuel", "A full tank.", Cmd::RefillVehicleFuel),
            button("Wash", "Your vehicle cleaned.", Cmd::SuperWashVehicle),
            button(
                "Flip Upright",
                "Back on its wheels.",
                Cmd::FlipVehicleUpright,
            ),
            toggle(
                g,
                "Rainbow Paint",
                "The paint cycles through colours.",
                hook::LOOP_VEH_RAINBOW,
            ),
            button(
                "Into Nearest Vehicle",
                "You are put in the nearest vehicle.",
                Cmd::TeleportIntoNearestVehicle,
            ),
            entry(
                "Delete This Vehicle",
                "The vehicle you are in is removed. Asked twice: press Enter again to do it.",
                Shown::Button,
                Run::Twice(Cmd::DeleteCurrentVehicle),
            ),
        ],
        Live::Parts => {
            let again = button(
                "Read Parts Again",
                "The game is asked anew which parts this vehicle offers, and which are fitted.",
                Cmd::ScanVehicleLscMods,
            );
            let note = |label: &str, about: &str| {
                entry(label, about, Shown::Info(String::new()), Run::Nothing)
            };
            if f.vehicle == 0 {
                return vec![note(
                    "Not in a vehicle",
                    "Get in the vehicle to change, then open Customize again.",
                )];
            }
            if f.parts.vehicle != f.vehicle {
                return vec![
                    note(
                        "Reading the parts...",
                        "The game lists them on its next tick, and they are shown here.",
                    ),
                    again,
                ];
            }
            if f.parts.slots.is_empty() {
                return vec![
                    note(
                        "No parts to choose",
                        "The game offers no choice of parts for this vehicle.",
                    ),
                    again,
                ];
            }
            let mut out: Vec<Entry> = f
                .parts
                .slots
                .iter()
                .map(|s| {
                    let fitted = part_choices(s).into_iter().find(|c| c.0 == s.fitted).map_or_else(|| "other".to_owned(), |c| c.1);
                    let mut e = entry(s.name.clone(), "Left and Right fit the part before or after; the game reads the part fitted back.", Shown::Choice(fitted), Run::Part(s.cat));
                    e.key = u64::from(s.cat);
                    e
                })
                .collect();
            out.push(again);
            out
        }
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
        Live::Weapons => {
            let all = g.weapons();
            let found = all.iter().filter(|w| has(&l.weapon_search, &w.name, &w.model)).count();
            let last = l.given.last().map_or("give a weapon first".to_owned(), |w| w.name.clone());
            vec![
                entry("Give Weapon", "Every weapon the game lists, by kind.", Shown::Opens(Live::WeaponClasses, all.len().to_string()), Run::Open(Live::WeaponClasses)),
                entry("Search", "Enter, type part of a weapon's name or model, Enter.", Shown::Typed(l.weapon_search.clone()), Run::Type(Field::WeaponSearch)),
                entry(
                    "Results",
                    "The weapons whose name or model has what was typed.",
                    Shown::Opens(Live::WeaponSearch, if l.weapon_search.trim().is_empty() { String::new() } else { found.to_string() }),
                    Run::Open(Live::WeaponSearch),
                ),
                entry("Give Saved Loadout", "Every weapon of the loadout saved, each with full ammo.", Shown::Info(p.loadout.len().to_string()), Run::GiveLoadout),
                entry("Save Loadout", "The weapons given from this menu since the game started become the loadout.", Shown::Info(l.given.len().to_string()), Run::SaveLoadout),
                entry("Ammo Amount", "Left and Right choose how much Add Ammo adds.", Shown::Choice(AMMO[l.ammo].to_string()), Run::AmmoAmount),
                entry("Add Ammo", "That much ammo for the weapon this menu gave last. Left and Right change the amount.", Shown::Info(last), Run::AddAmmo),
                button("Refill Equipped Weapon", "The weapon in your hands: clip and reserve full.", Cmd::InstantRefillWeaponAmmo),
                button("Refill All Weapons", "Every weapon you own: ammo full.", Cmd::RefillAllAmmo),
                toggle(g, "Unlimited Ammo", "Ammo never runs out. Apart from No Reload.", hook::LOOP_INF_AMMO),
                toggle(g, "No Reload", "The clip never empties. Apart from Unlimited Ammo.", hook::LOOP_NO_RELOAD),
                toggle(g, "One-Hit Kill", "Everything you hit goes down.", hook::LOOP_ONE_HIT_KILL),
                toggle(g, "Explosive Ammo", "Bullets explode where they hit.", hook::LOOP_EXPLOSIVE_AMMO),
                toggle(g, "Fire Ammo", "Bullets set fire to what they hit.", hook::LOOP_FIRE_AMMO),
                toggle(g, "Explosive Melee", "Punches explode.", hook::LOOP_EXPLOSIVE_MELEE),
                toggle(g, "No Weapon Wear", "Weapons never degrade.", hook::LOOP_NO_WEP_DEGRADATION),
                entry("Remove All Weapons", "Every weapon you carry is taken away. Asked twice: press Enter again to do it.", Shown::Button, Run::Twice(Cmd::RemoveAllWeapons)),
            ]
        }
        Live::WeaponClasses => {
            let all = g.weapons();
            let classes = groups(all.iter().map(|w| w.class.clone()));
            if classes.is_empty() {
                return vec![waiting("No weapons listed yet")];
            }
            classes
                .iter()
                .enumerate()
                .map(|(i, class)| {
                    let n = all.iter().filter(|w| group_of(&w.class) == class).count();
                    entry(class.clone(), "Open the kind.", Shown::Opens(Live::WeaponsOf(i as u16), n.to_string()), Run::Open(Live::WeaponsOf(i as u16)))
                })
                .collect()
        }
        Live::WeaponsOf(class) => {
            let all = g.weapons();
            let classes = groups(all.iter().map(|w| w.class.clone()));
            let Some(class) = classes.get(usize::from(class)) else { return vec![waiting("No weapons listed yet")] };
            let mut list: Vec<_> = all.iter().filter(|w| group_of(&w.class) == class).collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list.into_iter().map(|w| mark(weapon_entry(w), p)).collect()
        }
        Live::WeaponSearch => {
            let all = g.weapons();
            let mut list: Vec<_> = all.iter().filter(|w| has(&l.weapon_search, &w.name, &w.model)).collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            if list.is_empty() {
                let label = if l.weapon_search.trim().is_empty() { "Nothing typed yet".to_owned() } else { format!("Nothing has \"{}\"", l.weapon_search.trim()) };
                return vec![entry(label, "Back, then Search: part of a name or of a model.", Shown::Info(String::new()), Run::Nothing)];
            }
            list.into_iter().map(|w| mark(weapon_entry(w), p)).collect()
        }
        Live::PlayAs => {
            let all = g.actors();
            let now = playing(g, f);
            let mut out = vec![entry(
                "Playing As",
                "Who you are now, as the game reads it. A change lasts until you restore it or the game does; it is not saved.",
                Shown::Info(now),
                Run::Nothing,
            )];
            out.push(entry(
                "Restore Original Character",
                "The character you were before the first change, with what they carried. Does nothing if you are that character.",
                Shown::Info(if f.playing_as_another() { "changed".into() } else { "original".into() }),
                Run::RestoreCharacter,
            ));
            if all.is_empty() {
                out.push(waiting("No actors listed yet"));
                return out;
            }
            if dog(&all).is_some() {
                out.push(entry("Play as a Dog", "You become a dog: it runs, sprints and jumps with your controls. Weapons, clothes and vehicles wait until you restore.", Shown::Button, Run::Dog));
            }
            let count = |kind: Kind| all.iter().filter(|a| a.kind == kind).count();
            if count(Kind::Civilian) > 0 {
                out.push(entry("Random Civilian", "You become a civilian picked by chance.", Shown::Button, Run::Random(Kind::Civilian)));
            }
            if all.iter().any(|a| a.kind == Kind::Animal && !a.aquatic()) {
                out.push(entry("Random Animal", "You become a land animal or a bird picked by chance.", Shown::Button, Run::Random(Kind::Animal)));
            }
            let found = all.iter().filter(|a| has(&l.actor_search, &a.name, &a.model)).count();
            out.push(entry("Search", "Enter, type part of a name (\"dog\") or of a model's own name (\"cs_cal\"), Enter.", Shown::Typed(l.actor_search.clone()), Run::Type(Field::ActorSearch)));
            out.push(entry(
                "Results",
                "The actors whose name or model has what was typed.",
                Shown::Opens(Live::ActorSearch, if l.actor_search.trim().is_empty() { String::new() } else { found.to_string() }),
                Run::Open(Live::ActorSearch),
            ));
            for (i, kind) in Kind::ALL.into_iter().enumerate() {
                if count(kind) > 0 {
                    out.push(entry(kind.title(), "Every model of this kind the running game has.", Shown::Opens(Live::Actors(i as u8), count(kind).to_string()), Run::Open(Live::Actors(i as u8))));
                }
            }
            let favorites = p.favorites.iter().filter(|x| x.kind == FavKind::Actor).count();
            out.push(entry("Favorites", "The actors you marked with Tab or Y.", Shown::Opens(Live::ActorFavorites, favorites.to_string()), Run::Open(Live::ActorFavorites)));
            out.push(entry("Recently Used", "The actors you played as or spawned last.", Shown::Opens(Live::ActorRecent, p.recent.len().to_string()), Run::Open(Live::ActorRecent)));
            out.push(opens(Live::Packs, l.packs.found.iter().filter(|x| x.on && x.pack.is_ok()).count().to_string()));
            out.push(opens(Live::Character, ""));
            out
        }
        Live::Actors(kind) => {
            let kind = Kind::ALL[usize::from(kind).min(3)];
            let list = sorted(g.actors().into_iter().filter(|a| a.kind == kind).collect());
            if list.is_empty() {
                return vec![waiting("No actors listed yet")];
            }
            list.iter().map(|a| actor_entry(a, p)).collect()
        }
        Live::ActorSearch => {
            let list = sorted(g.actors().into_iter().filter(|a| has(&l.actor_search, &a.name, &a.model)).collect());
            if list.is_empty() {
                let label = if l.actor_search.trim().is_empty() { "Nothing typed yet".to_owned() } else { format!("Nothing has \"{}\"", l.actor_search.trim()) };
                return vec![entry(label, "Back, then Search: part of a name, or of a model's own name.", Shown::Info(String::new()), Run::Nothing)];
            }
            list.iter().map(|a| actor_entry(a, p)).collect()
        }
        Live::ActorRecent | Live::ActorFavorites => {
            let all = g.actors();
            let kept: Vec<&Fav> = if page == Live::ActorRecent { p.recent.iter().collect() } else { p.favorites.iter().filter(|x| x.kind == FavKind::Actor).collect() };
            // Only those the running game has.
            let list: Vec<Entry> = kept.iter().filter_map(|k| all.iter().find(|a| a.hash64 == k.key)).map(|a| actor_entry(a, p)).collect();
            if list.is_empty() {
                let label = if page == Live::ActorRecent { "None used yet" } else { "No favorite actors yet" };
                return vec![entry(label, "Play As lists the actors; Tab or Y on one marks it.", Shown::Info(String::new()), Run::Nothing)];
            }
            list
        }
        Live::Actor(hash64) => {
            let Some(a) = g.actors().into_iter().find(|a| a.hash64 == hash64) else {
                return vec![entry("Not in this game", "The running game does not have this model.", Shown::Info(String::new()), Run::Nothing)];
            };
            let kind = match a.kind {
                Kind::Animal if a.aquatic() => "Animal (water)",
                Kind::Animal => "Animal",
                kind => kind.title(),
            };
            let mut play = entry(
                format!("Play As {}", a.name),
                if a.kind == Kind::Animal {
                    "YOU become this animal, with the movement the engine has for it. Weapons, clothes and vehicles wait until you restore."
                } else {
                    "YOU become this character: the player's model changes. Restore Original Character undoes it."
                },
                Shown::Button,
                Run::PlayAs(hash64),
            );
            play.fav = Some(actor_fav(&a));
            let mut spawn = entry("Spawn Nearby", "A SEPARATE actor beside you; you stay who you are. Clean Up (World) removes it.", Shown::Button, Run::SpawnActor(hash64));
            spawn.fav = Some(actor_fav(&a));
            vec![
                play,
                spawn,
                entry("Model", "The model's own name in the game.", Shown::Info(if a.model.is_empty() { "-".into() } else { a.model.clone() }), Run::Nothing),
                entry("Kind", "What the game's model says it is.", Shown::Info(kind.into()), Run::Nothing),
                entry("Restore Original Character", "The character you were before the first change.", Shown::Button, Run::RestoreCharacter),
            ]
        }
        Live::Builds => {
            if p.builds.is_empty() {
                return vec![entry("No builds saved", "Vehicles, Save This Build keeps the vehicle you are in.", Shown::Info(String::new()), Run::Nothing)];
            }
            p.builds
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let what = match (b.paint.is_some(), b.maxed) {
                        (true, true) => "paint, upgrades",
                        (true, false) => "paint",
                        (false, true) => "upgrades",
                        (false, false) => "stock",
                    };
                    let mut e = entry(b.name.clone(), "Spawned beside you, you seated, then its paint and upgrades given. Left, twice: delete.", Shown::Info(what.into()), Run::Build(i));
                    e.key = b.hash64 ^ key_of(&b.name);
                    e
                })
                .collect()
        }
        Live::Fun => {
            let mut out = vec![
                entry("Low Gravity", "Everything falls slowly. Off: the world's own gravity.", Shown::Toggle(l.gravity == LOW_GRAVITY), Run::LowGravity),
                entry("Moon Jump", "Super jump with the moon's gravity. Off puts both back.", Shown::Toggle(l.moon), Run::Moon),
                toggle(g, "Super Speed", "Run much faster (Player & Movement's Fast Run).", hook::LOOP_SUPER_RUN),
                button("Ragdoll Now", "You go limp where you stand, and get up again.", Cmd::ForcePlayerRagdoll),
            ];
            if bound(&["fw_timer_time_scale"]) {
                out.push(entry("Slow Motion", "The game runs slowly. Off: its own speed.", Shown::Toggle(l.slow), Run::Slow));
            }
            out.extend([
                toggle(g, "Rainbow Cars", "Traffic's paint cycles through colours.", hook::LOOP_RAINBOW_TRAFFIC),
                toggle(g, "Rainbow Paint", "Your own vehicle's paint cycles.", hook::LOOP_VEH_RAINBOW),
                toggle(g, "Horn Boost", "Your vehicle surges while you sound the horn.", hook::LOOP_VEH_HORN_BOOST),
                button("Bounce Cars", "The vehicles around you are thrown up once.", Cmd::LaunchNearbyVehicles { radius: 40.0, upward: 6.0 }),
                toggle(g, "Car Jump", "While driving, Space or RB makes your vehicle jump.", hook::LOOP_VEH_CAR_JUMP),
                entry("Traffic Randomizer", "Vehicles that drive in are swapped for others by chance. Off: the game's own traffic.", Shown::Toggle(l.randomizer), Run::Randomizer),
                entry("Spawn Random Actor", "A civilian picked by chance, beside you. Clean Up Spawned removes it.", Shown::Button, Run::SpawnRandom),
                entry("Clean Up Spawned", "Removes the actors and props this menu spawned, and nothing else of the world.", Shown::Info(format!("{} spawned", f.actors + f.props)), Run::Cleanup),
                entry("Reset All Effects", "Every effect of this page off: gravity, jump, speed, paint and traffic as the game has them.", Shown::Button, Run::ResetFun),
            ]);
            out
        }
        Live::Packs => {
            let folder = l.packs.dir.as_ref().map_or_else(|| "none".to_owned(), |d| d.display().to_string());
            let mut out = vec![
                entry("Packs Folder", format!("{folder} (the same however the game is started; a runner update leaves it alone)."), Shown::Info(l.packs.found.len().to_string()), Run::Nothing),
                entry(
                    "Import Packs",
                    format!("Put a pack's folder in {}\\{} and press: it is checked, copied in, and listed. {}", folder, packs::IMPORT, l.packs.imported.join(" ")),
                    Shown::Button,
                    Run::PackImport,
                ),
                entry("Reload", "Reads the packs folder again.", Shown::Button, Run::PackReload),
                entry(
                    "Restore Original Character",
                    "The character you were, with every ability off and the pack's look undone.",
                    Shown::Info(l.packs.powers.pack().map_or_else(|| "original".to_owned(), str::to_owned)),
                    Run::RestoreCharacter,
                ),
            ];
            for (i, found) in l.packs.found.iter().enumerate() {
                let (name, about, state) = match &found.pack {
                    Ok(p) => (p.name.clone(), if p.about.is_empty() { format!("By {}.", p.author) } else { format!("{} By {}.", p.about, p.author) }, if found.on { "on" } else { "off" }),
                    Err(why) => (found.id.clone(), format!("Not usable: {why}"), "error"),
                };
                let mut e = entry(name, about, Shown::Opens(Live::Pack(i as u16), state.into()), Run::Open(Live::Pack(i as u16)));
                e.key = key_of(&found.id);
                out.push(e);
            }
            out
        }
        Live::Pack(at) => {
            let Some(found) = l.packs.found.get(usize::from(at)) else {
                return vec![entry("Not in the folder", "The packs folder changed; go back and Reload.", Shown::Info(String::new()), Run::Nothing)];
            };
            let pack = match &found.pack {
                Ok(p) => p,
                Err(why) => return vec![entry("Not usable", why.clone(), Shown::Info(found.id.clone()), Run::Nothing)],
            };
            let built_on = match &pack.base {
                Base::Rig(lead) => format!("{} (story lead)", lead.name()),
                Base::Actor(model) => model.clone(),
            };
            let mut out = vec![
                entry(format!("Play As {}", pack.name), "YOU become this character, and its abilities are armed (all off). Restore Original Character undoes it.", Shown::Button, Run::PackPlay(at)),
                entry("Spawn Nearby", "A SEPARATE actor of the pack's base model beside you, without the pack's look or abilities. Clean Up removes it.", Shown::Button, Run::PackSpawn(at)),
                entry("Enabled", "Off: the pack stays in the folder but cannot be played as.", Shown::Toggle(found.on), Run::PackOn(at)),
                entry("Restore Original Character", "The character you were, with every ability off.", Shown::Button, Run::RestoreCharacter),
                entry("Built On", "The story lead or the game's model the pack is built on.", Shown::Info(built_on), Run::Nothing),
            ];
            if matches!(pack.base, Base::Rig(_)) {
                for (o, name) in g.pack_outfits(&pack.folder).into_iter().enumerate() {
                    out.push(entry(format!("Look: {name}"), "Enter wears this look of the pack.", Shown::Button, Run::PackOutfit(at, o as u16)));
                }
            }
            let playing = l.packs.powers.pack() == Some(pack.id.as_str());
            let on = l.packs.powers.on();
            for a in &pack.abilities {
                let state = if playing && on.contains(&a.name.as_str()) { " (on)" } else { "" };
                let how = match a.mode {
                    packs::Mode::Toggle => "press to turn on, again for off",
                    packs::Mode::Hold => "on while held",
                    packs::Mode::Press => "once a press",
                };
                let cool = if a.cooldown.is_zero() { String::new() } else { format!(", {} s between uses", a.cooldown.as_secs_f32()) };
                out.push(entry(a.name.clone(), format!("{}: {how}{cool}. Works with the menu closed, while you play as this pack.", a.power.word()), Shown::Info(format!("{}{state}", a.binding())), Run::Nothing));
            }
            out.push(entry("Version", format!("By {}. Licence: {}.", pack.author, if pack.license.is_empty() { "not stated" } else { &pack.license }), Shown::Info(pack.version.clone()), Run::Nothing));
            out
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
                entry("Spawn Actor", "People and animals to spawn nearby: each actor has a Spawn Nearby button.", Shown::Opens(Live::PlayAs, String::new()), Run::Open(Live::PlayAs)),
                button("Spawn Prop", "A small prop picked by chance, where you look.", Cmd::SpawnRandomPropAtCrosshair),
                entry(
                    "Clean Up",
                    "Removes the actors and props this menu spawned, and nothing else of the world.",
                    Shown::Info(format!("{} spawned", f.actors + f.props)),
                    Run::Cleanup,
                ),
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
                    "On a vehicle, weapon, place, outfit or actor, Tab (Y on a pad) marks it; the same again takes the mark away.",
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
                        FavKind::Actor => "Enter opens it: Play As, or Spawn Nearby. Tab or Y takes it off this list.",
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
                info("Actors", g.actors().len().to_string(), "Character and animal models the engine found in the game."),
                info("Play As", if actors_bound() { "bound".into() } else { "unbound".into() }, "Whether the address table has what changing the player's model needs; unbound, the rows are left out."),
                {
                    let (value, about) = row_state(&f.session, "Wardrobe", &["strip_base_outfit_hash"]);
                    info("Remove All Clothing", value, &about)
                },
                {
                    let (value, about) = row_state(&f.session, "Wardrobe", &[]);
                    info("Restore Outfit", value, &about)
                },
                info("Packs", l.packs.found.len().to_string(), &l.packs.dir.as_ref().map_or_else(|| "No folder of yours was found for packs.".to_owned(), |d| format!("Community packs in {}.", d.display()))),
                info("Places", s.location_count.to_string(), "Named places to teleport to."),
                info("Toggles On", toggles_on(g, l).to_string(), "Toggles that are on."),
            ]
        }
    }
}

/// Where a row of `page` that needs the address-table entries `keys`
/// stands, and exactly why: the engine's start, the game build it found,
/// the binding, then the session.
fn row_state(session: &Session, page: &str, keys: &[&str]) -> (String, String) {
    let missing: Vec<&str> = keys.iter().copied().filter(|k| offset(k) == 0).collect();
    match session {
        Session::Off => ("engine off".into(), "The menu's engine is switched off (LARP_NO_MENU_ENGINE=1): no row over the game does anything.".into()),
        Session::NotStarted(why) => ("not started".into(), format!("The menu's engine has not started ({why}).")),
        _ if !missing.is_empty() => (
            "unbound".into(),
            format!("Left out of {page}: the address table for game build 1.0.2.1 has no {}.", missing.join(", ")),
        ),
        Session::Searching(note) => (
            "no game build".into(),
            format!("Listed on {page}, but the engine is not attached to the game: {}. It attaches only to game build 1.0.2.1; until then the row answers Unavailable.", if note.is_empty() { "still looking for the game's image" } else { note }),
        ),
        Session::Loading => ("standby".into(), format!("Listed on {page} and bound; the game is loading or paused, so it answers Not now.")),
        Session::Ready => ("ready".into(), format!("Listed on {page} and bound{}; the engine is attached and the game's tick runs.", if keys.is_empty() { String::new() } else { format!(" ({})", keys.join(", ")) })),
    }
}

/// What a category of parts offers, in order: its parts, after "None"
/// where nothing has to be fitted (nothing is, or it has one part only).
fn part_choices(s: &Slot) -> Vec<(u32, String)> {
    let none = (s.fitted == 0 || s.parts.len() == 1).then(|| (0, "None".to_owned()));
    none.into_iter().chain(s.parts.iter().cloned()).collect()
}

/// The pack at place `at` of the list, if it read.
fn pack_at(l: &Local, at: u16) -> Option<&packs::Pack> {
    l.packs.found.get(usize::from(at)).and_then(|f| f.pack.as_ref().ok())
}

fn weapon_entry(w: &Weapon) -> Entry {
    let mut e = entry(w.name.clone(), "Given to you with full ammo, and equipped. Tab or Y: favorite.", Shown::Button, Run::Weapon(w.hash32));
    e.key = u64::from(w.hash32);
    e.fav = Some(Fav { kind: FavKind::Weapon, key: u64::from(w.hash32), name: w.name.clone() });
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

/// Said of what is sent with nothing read back ([`Mark::Sent`]).
pub(super) const UNVERIFIED: &str = "sent, unverified";

fn said(mark: Mark, text: impl Into<String>) -> Done {
    Done::Said(Outcome { mark, text: text.into() })
}

/// A command with nothing to read back: sent, and said to be no more
/// ([`Mark::Sent`]). It is not left as QUEUED: nothing would ever settle
/// it, and the footer would say it waits for an answer that never comes.
fn sent(g: &mut dyn World, cmd: Cmd, label: &str) -> Done {
    if g.send(cmd) {
        said(Mark::Sent, format!("{label}: {UNVERIFIED}."))
    } else {
        said(
            Mark::Unavailable,
            format!("{label}: the game's queue is full; try again."),
        )
    }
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
    let list = entries(
        page,
        &View {
            g: &*cx.g,
            f: &f,
            l: cx.l,
            p: cx.p,
            a: &*cx.a,
        },
    );
    let Some(e) = list.get(index).filter(|e| e.key == key) else {
        return said(Mark::Unavailable, "The list changed; choose again.");
    };
    let by = if dir != 0 { dir } else { 1 };
    let (label, run) = (e.label.clone(), e.run.clone());
    // A row asked twice is asked anew once anything else is pressed.
    let armed = cx.l.armed.take();
    if let Run::Build(at) = run
        && dir < 0
    {
        let Some(name) = cx.p.builds.get(at).map(|b| b.name.clone()) else { return Done::Quiet };
        if armed != Some(key) {
            cx.l.armed = Some(key);
            return said(Mark::Unavailable, format!("Delete {name}? Left again deletes it; anything else cancels."));
        }
        cx.p.builds.remove(at);
        return said(Mark::Confirmed, format!("{name}: deleted."));
    }
    if let Run::Twice(cmd) = run {
        if !confirm {
            return Done::Quiet;
        }
        if let Some(why) = f.session.why_not() {
            return said(Mark::Unavailable, why);
        }
        if armed != Some(key) {
            cx.l.armed = Some(key);
            return said(Mark::Unavailable, format!("{label}? Press Enter again to do it; anything else cancels."));
        }
        return sent(cx.g, cmd, &label);
    }
    // An animal has no hands for these, and no clothes.
    if f.animal && confirm_or_step(&run) && human_only(page, &run) {
        return said(Mark::Unavailable, "Not while you play as an animal. Play As, Restore Original Character first.");
    }
    do_run(&label, run, &f, by, dir, confirm, cx)
}

/// Whether a row's run acts on the game (not a page opened or text typed).
fn confirm_or_step(run: &Run) -> bool {
    !matches!(
        run,
        Run::Nothing
            | Run::Open(_)
            | Run::Type(_)
            | Run::AllOff
            | Run::EnterAfter
            | Run::AmmoAmount
            | Run::GiveAmount
            | Run::DepositAmount
    )
}

/// Whether `run` on `page` is for a person: weapons, clothes and vehicles
/// wait while the player is an animal.
fn human_only(page: Live, run: &Run) -> bool {
    matches!(
        page,
        Live::Wardrobe
            | Live::Outfits
            | Live::Looks
            | Live::Weapons
            | Live::WeaponClasses
            | Live::WeaponsOf(_)
            | Live::WeaponSearch
            | Live::Vehicle
            | Live::VehicleClasses
            | Live::Vehicles(_)
            | Live::VehicleSearch
            | Live::Builds
            | Live::Parts
    ) || matches!(
        run,
        Run::OutfitStep
            | Run::Outfit(_)
            | Run::Item(_)
            | Run::RestoreOutfit
            | Run::SpawnChosen
            | Run::Spawn(_)
            | Run::Duplicate
            | Run::Weapon(_)
            | Run::GiveLoadout
            | Run::Build(_)
    ) || matches!(run, Run::Favorite(fav) if matches!(fav.kind, FavKind::Vehicle | FavKind::Weapon | FavKind::Outfit))
}

/// Puts `actor` first among those used lately.
fn used(p: &mut Prefs, actor: &Actor) {
    p.recent.retain(|x| x.key != actor.hash64);
    p.recent.insert(0, actor_fav(actor));
    p.recent.truncate(MOST_RECENT);
}

fn play_as(cx: &mut Ctx, actor: &Actor) -> Done {
    used(cx.p, actor);
    Done::Said(cx.a.play_as(cx.g, actor.hash64, &actor.name, actor.kind == Kind::Animal, actor.aquatic()))
}

/// Whether the address table has the game's own check that a character
/// has a weapon, which confirms a weapon given.
fn weapons_readable() -> bool {
    static BOUND: OnceLock<bool> = OnceLock::new();
    *BOUND.get_or_init(|| bound(&["has_ped_got_weapon"]))
}

/// Gives `w`: its ammo refilled once the game reads it in the inventory
/// (the give commits a tick or more later; a refill sent with it filled
/// the weapon in the hands before).
fn give(cx: &mut Ctx, w: &Weapon) -> Done {
    cx.l.given.retain(|x| x.key != u64::from(w.hash32));
    cx.l.given.push(Fav {
        kind: FavKind::Weapon,
        key: u64::from(w.hash32),
        name: w.name.clone(),
    });
    Done::Said(cx.a.give_weapons(
        cx.g,
        &[(w.hash32, w.give())],
        &w.name,
        false,
        weapons_readable(),
    ))
}

/// The effects of Glitches & Fun that are the menu's own, undone; how many were on.
fn reset_fun(g: &mut dyn World, l: &mut Local) -> usize {
    let mut n = 0;
    if l.gravity != NORMAL_GRAVITY {
        n += 1;
        l.gravity = NORMAL_GRAVITY;
        g.send(Cmd::SetWorldGravity(GRAVITY[NORMAL_GRAVITY].1));
    }
    if std::mem::take(&mut l.moon) {
        g.set_flag(Flag::Loop(hook::LOOP_SUPER_JUMP), false);
    }
    if std::mem::take(&mut l.slow) {
        n += 1;
        g.send(Cmd::SetTimeScale(1.0));
    }
    if std::mem::take(&mut l.randomizer) {
        n += 1;
        g.send(Cmd::SetRainbomizerTraffic { enabled: false, include_all: false });
    }
    n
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
                Field::ActorSearch => cx.l.actor_search.clone(),
                Field::WeaponSearch => cx.l.weapon_search.clone(),
            });
        }
        // The swap keeps its own settings and needs no attached engine.
        Run::Swap(what) => {
            return said(
                Mark::Sent,
                match what {
                    Swap::Enabled => {
                        let on = protag_swap::restore();
                        protag_swap::set_enabled(on);
                        format!("Character swap {}.", if on { "on" } else { "off" })
                    }
                    Swap::Places => format!(
                        "Trade places {}.",
                        if protag_swap::toggle_swap_places() {
                            "on"
                        } else {
                            "off"
                        }
                    ),
                    Swap::Reset => {
                        protag_swap::reset_both_to_default();
                        "Both leads are the story's own again.".into()
                    }
                },
            );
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
        Run::Step(Stepper::Character) => {
            return said(
                Mark::Sent,
                format!(
                    "{} plays as {}.",
                    LEADS[cx.l.lead.min(1)],
                    protag_swap::cycle_character(cx.l.lead, by)
                ),
            );
        }
        Run::Step(Stepper::Look) => {
            return said(
                Mark::Sent,
                match protag_swap::cycle_look(cx.l.lead, by) {
                    Some((look, of)) => format!("Look {} of {of}.", look + 1),
                    None => {
                        "Choose a character first: the lead's own looks are the story's.".into()
                    }
                },
            );
        }
        Run::DepositAmount => {
            let at = DEPOSITS.iter().position(|&d| d >= cx.p.deposit).unwrap_or(DEPOSITS.len() - 1);
            let at = if DEPOSITS[at] == cx.p.deposit || by < 0 { (at as i32 + by).clamp(0, DEPOSITS.len() as i32 - 1) as usize } else { at };
            cx.p.deposit = DEPOSITS[at];
            return Done::Quiet;
        }
        Run::Deposit if dir != 0 => return do_run(label, Run::DepositAmount, f, by, dir, false, cx),
        Run::BodyPreset if !confirm => {
            cx.l.body_preset = step(cx.l.body_preset, by, PRESETS.len());
            return Done::Quiet;
        }
        Run::AmmoAmount => {
            cx.l.ammo = step(cx.l.ammo, by, AMMO.len());
            return Done::Quiet;
        }
        Run::GiveAmount => {
            cx.l.give = step(cx.l.give, by, GIVE.len());
            return Done::Quiet;
        }
        Run::Item(_) if dir != 0 => return do_run(label, Run::GiveAmount, f, by, dir, false, cx),
        Run::AddAmmo if dir != 0 => return do_run(label, Run::AmmoAmount, f, by, dir, false, cx),
        Run::RemovePiece if dir != 0 => {
            cx.l.piece = step(cx.l.piece, dir, PIECES.len());
            return Done::Quiet;
        }
        Run::SaveLoadout => {
            if !confirm {
                return Done::Quiet;
            }
            if cx.l.given.is_empty() {
                return said(Mark::Unavailable, "Give the weapons you want from this menu first; they become the loadout.");
            }
            cx.p.loadout = cx.l.given.iter().rev().take(MOST_LOADOUT).rev().cloned().collect();
            return said(Mark::Confirmed, format!("Loadout saved: {} weapon{}.", cx.p.loadout.len(), if cx.p.loadout.len() == 1 { "" } else { "s" }));
        }
        Run::Favorite(fav) if fav.kind == FavKind::Actor => return if confirm { Done::Open(Live::Actor(fav.key)) } else { Done::Quiet },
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
            let text = if n == 0 {
                "No toggle was on.".to_owned()
            } else {
                format!(
                    "{n} toggle{} turned off: {UNVERIFIED}.",
                    if n == 1 { "" } else { "s" }
                )
            };
            return Done::AllOff(Outcome {
                mark: Mark::Sent,
                text,
            });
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
            said(
                Mark::Sent,
                format!("{label} {}: {UNVERIFIED}.", if on { "on" } else { "off" }),
            )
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
        Run::SaveLook if confirm => match cx.g.save_look(look_body(cx.a, f)) {
            Ok(name) => said(Mark::Confirmed, format!("Look saved as {name}.")),
            Err(e) => said(Mark::Failed, format!("Look not saved: {e}.")),
        },
        Run::Look(name) if confirm => match eng::load_and_apply_saved_look(&name, false) {
            Ok(_) => said(Mark::Sent, format!("{name}: {UNVERIFIED}.")),
            Err(e) => said(Mark::Unavailable, format!("{name}: {e}.")),
        },
        Run::SpawnChosen if confirm => match cx.p.vehicle.clone() {
            Some(v) => Done::Said(cx.a.spawn(cx.g, &v.name, v.key, true)),
            None => Done::Open(Live::VehicleClasses),
        },
        Run::Spawn(hash64) if confirm => {
            cx.p.vehicle = Some(Fav { kind: FavKind::Vehicle, key: hash64, name: label.to_owned() });
            spawn(cx, hash64, label)
        }
        Run::Duplicate if confirm => {
            let listed = cx.g.vehicles();
            Done::Said(cx.a.duplicate(cx.g, |model| listed.iter().find(|v| v.hash64 == model).map(|v| v.name.clone()), true))
        }
        Run::ClearWanted if confirm => {
            cx.l.wanted = 0;
            Done::Said(cx.a.clear_wanted(cx.g))
        }
        Run::Item(hash) if confirm => {
            let quantity = GIVE[cx.l.give];
            Done::Said(cx.a.give_item(cx.g, hash, quantity, label))
        }
        Run::BodyPreset => {
            let name = PRESETS[cx.l.body_preset];
            cx.l.rolls += 1;
            let body = preset(name, &cx.g.body_morphs(), f.ticks ^ cx.l.rolls);
            Done::Said(cx.a.change_body(cx.g, &format!("Preset {name}"), move |p| *p = body))
        }
        Run::BodyFat | Run::BodyMuscle if dir != 0 => {
            let fat = matches!(run, Run::BodyFat);
            let d = FAT_STEP * dir as f32;
            Done::Said(
                cx.a.change_body(cx.g, if fat { "Body Fat" } else { "Muscle" }, move |p| {
                    if fat {
                        p.fat = ((p.fat + d) * 10.0).round() / 10.0;
                        p.fat = p.fat.clamp(-1.0, 1.0);
                    } else {
                        p.muscle = ((p.muscle + d) * 10.0).round() / 10.0;
                        p.muscle = p.muscle.clamp(-0.5, 1.0);
                    }
                }),
            )
        }
        Run::Morph(hash) if dir != 0 => {
            let Some(m) = cx.g.body_morphs().into_iter().find(|m| m.hash == hash) else {
                return said(Mark::Unavailable, "This morph is not one the game lists.");
            };
            let d = MORPH_STEP * dir as f32;
            Done::Said(cx.a.change_body(cx.g, label, move |p| {
                let v = ((p.morph(hash) + d) / MORPH_STEP).round() * MORPH_STEP;
                p.set_morph(hash, v.clamp(m.min, m.max));
            }))
        }
        Run::BodyCopy if confirm => {
            let Some(lead) = f.lead else {
                return said(Mark::Unavailable, "Body editing is for Lucia and Jason.");
            };
            let other = if lead == Lead::Lucia {
                Lead::Jason
            } else {
                Lead::Lucia
            };
            let body = cx.a.body(other).clone();
            Done::Said(
                cx.a.change_body(cx.g, &format!("Copy from {}", other.name()), move |p| {
                    *p = body
                }),
            )
        }
        Run::BodySave if confirm => {
            let Some(lead) = f.lead.filter(|_| !f.animal) else {
                return said(Mark::Unavailable, "Body editing is for Lucia and Jason.");
            };
            cx.p.physiques[lead.at()] = cx.a.body(lead).text();
            said(
                Mark::Confirmed,
                format!(
                    "{}'s physique saved (written with the menu's settings).",
                    lead.name()
                ),
            )
        }
        Run::BodyLoad if confirm => {
            let Some(lead) = f.lead.filter(|_| !f.animal) else {
                return said(Mark::Unavailable, "Body editing is for Lucia and Jason.");
            };
            let Some(body) = Physique::parse(&cx.p.physiques[lead.at()]) else {
                return said(
                    Mark::Unavailable,
                    format!(
                        "No physique saved for {}: Save Physique first.",
                        lead.name()
                    ),
                );
            };
            // The file may have been written by hand: each morph is kept
            // to its own range, as the page's rows keep it.
            let mut body = body;
            for c in cx.g.body_morphs() {
                let v = body.morph(c.hash);
                body.set_morph(c.hash, v.clamp(c.min, c.max));
            }
            Done::Said(cx.a.change_body(cx.g, "Saved physique", move |p| *p = body))
        }
        Run::BodyRestore if confirm => {
            Done::Said(cx.a.change_body(cx.g, "Restore Default", |p| *p = Physique::default()))
        }
        Run::MaxUpgrades if confirm => {
            if f.vehicle == 0 {
                return said(Mark::Unavailable, "Max upgrades: get in a vehicle first.");
            }
            cx.a.note_custom(f.vehicle, |c| c.maxed = true);
            sent(cx.g, Cmd::MaxUpgradeVehicle, label)
        }
        Run::Customize if confirm => {
            if f.vehicle == 0 {
                return said(Mark::Unavailable, "Customize: get in a vehicle first.");
            }
            if !cx.g.send(Cmd::ScanVehicleLscMods) {
                return said(
                    Mark::Unavailable,
                    "Customize: the game's queue is full; try again.",
                );
            }
            Done::Open(Live::Parts)
        }
        Run::Part(cat) => {
            let Some(slot) = f
                .parts
                .slot(cat)
                .filter(|_| f.parts.vehicle == f.vehicle && f.vehicle != 0)
            else {
                return said(
                    Mark::Unavailable,
                    "This vehicle's parts have not been read yet; Read Parts Again.",
                );
            };
            let choices = part_choices(slot);
            // From the part being fitted, if one is: a second press steps
            // on from it, not to it again (the read is of before it).
            let now = cx.a.fitting(cat, f.vehicle).unwrap_or(slot.fitted);
            let to = match choices.iter().position(|c| c.0 == now) {
                Some(at) => step(at, by, choices.len()),
                None => 0,
            };
            let (part, name) = choices[to].clone();
            Done::Said(cx.a.part(cx.g, cat, part, &name))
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
            FavKind::Weapon => match cx.g.weapons().into_iter().find(|w| u64::from(w.hash32) == fav.key) {
                Some(w) => give(cx, &w),
                None => said(Mark::Unavailable, format!("{}: the game does not list this weapon now.", fav.name)),
            },
            FavKind::Actor => Done::Open(Live::Actor(fav.key)),
            FavKind::Place => match eng::locations().iter().find(|p| place_key(p) == fav.key) {
                Some(p) => sent(cx.g, Cmd::Teleport([p.x, p.y, p.z]), &fav.name),
                None => said(Mark::Unavailable, format!("{}: not among the places now.", fav.name)),
            },
        },
        Run::PlayAs(hash64) if confirm => match cx.g.actors().into_iter().find(|a| a.hash64 == hash64) {
            Some(actor) => play_as(cx, &actor),
            None => said(Mark::Unavailable, "The running game does not have this model."),
        },
        Run::SpawnActor(hash64) if confirm => match cx.g.actors().into_iter().find(|a| a.hash64 == hash64) {
            Some(actor) => {
                used(cx.p, &actor);
                Done::Said(cx.a.spawn_actor(cx.g, actor.hash64, &actor.name))
            }
            None => said(Mark::Unavailable, "The running game does not have this model."),
        },
        Run::RestoreCharacter if confirm => {
            let stopped = cx.l.packs.powers.stop(cx.g, Stopped::Restored);
            if std::mem::take(&mut cx.l.packs.look) && !f.playing_as_another() {
                // A pack's look on the lead themself: the engine's own clean restore.
                return match sent(cx.g, Cmd::RestoreOriginalCharacterClean { restore_default_outfit: true }, "Restore of the pack's look") {
                    Done::Said(o) => said(o.mark, format!("{} {}", stopped.unwrap_or_default(), o.text).trim().to_owned()),
                    other => other,
                };
            }
            match (cx.a.restore_character(cx.g), stopped) {
                (o, Some(stopped)) => said(o.mark, format!("{stopped} {}", o.text)),
                (o, None) => Done::Said(o),
            }
        }
        Run::SpawnRandom if confirm => {
            let list: Vec<Actor> = cx.g.actors().into_iter().filter(|a| a.kind == Kind::Civilian).collect();
            if list.is_empty() {
                return said(Mark::Unavailable, "The game lists no civilians yet.");
            }
            cx.l.rolls += 1;
            let actor = &list[pick(f.ticks ^ cx.l.rolls, list.len())];
            Done::Said(cx.a.spawn_actor(cx.g, actor.hash64, &actor.name))
        }
        Run::PackImport if confirm => {
            let Some(dir) = cx.l.packs.dir.clone() else { return said(Mark::Unavailable, "No packs folder could be found for this user.") };
            cx.l.packs.imported = packs::import(&dir);
            cx.l.packs.list();
            let lines = &cx.l.packs.imported;
            for line in lines {
                println!("menu           pack {line}");
            }
            let taken = lines.iter().filter(|l| l.contains(": imported")).count();
            match (lines.len(), taken) {
                (0, _) => said(Mark::Unavailable, format!("Nothing waits in {}.", dir.join(packs::IMPORT).display())),
                (n, t) if n == t => said(Mark::Confirmed, format!("{t} pack{} imported.", if t == 1 { "" } else { "s" })),
                (n, t) => said(Mark::Failed, format!("{t} imported, {} refused: {}", n - t, lines.iter().find(|l| !l.contains(": imported")).cloned().unwrap_or_default())),
            }
        }
        Run::PackReload if confirm => {
            cx.l.packs.list();
            said(Mark::Confirmed, format!("{} pack{} in the folder.", cx.l.packs.found.len(), if cx.l.packs.found.len() == 1 { "" } else { "s" }))
        }
        Run::PackOn(at) => {
            let (Some(dir), Some(found)) = (cx.l.packs.dir.clone(), cx.l.packs.found.get(usize::from(at))) else { return Done::Quiet };
            let (id, on) = (found.id.clone(), !found.on);
            if !on && cx.l.packs.powers.pack() == Some(id.as_str()) {
                cx.l.packs.powers.stop(cx.g, Stopped::AllOff);
            }
            match packs::set_on(&dir, &id, on) {
                Ok(()) => {
                    cx.l.packs.list();
                    said(Mark::Confirmed, format!("{id} {}.", if on { "enabled" } else { "disabled" }))
                }
                Err(e) => said(Mark::Failed, format!("Not kept: {e}.")),
            }
        }
        Run::PackPlay(at) | Run::PackOutfit(at, _) if confirm => {
            let Some(found) = cx.l.packs.found.get(usize::from(at)) else { return Done::Quiet };
            let Ok(pack) = found.pack.clone() else { return Done::Quiet };
            if !found.on {
                return said(Mark::Unavailable, format!("{} is disabled: turn Enabled on first.", pack.name));
            }
            if let Some(why) = f.session.why_not() {
                return said(Mark::Unavailable, why);
            }
            let outfit = if let Run::PackOutfit(_, o) = run { usize::from(o) } else { 0 };
            let outcome = match &pack.base {
                Base::Rig(_) => {
                    if f.vehicle != 0 {
                        return said(Mark::Unavailable, "Leave the vehicle first: a character is changed on foot.");
                    }
                    match cx.g.wear_pack(&pack.folder, outfit) {
                        Ok(label) => {
                            cx.l.packs.look = true;
                            Outcome {
                                mark: Mark::Sent,
                                text: format!("{label}: {UNVERIFIED}."),
                            }
                        }
                        Err(why) => return said(Mark::Failed, format!("{}: {why}.", pack.name)),
                    }
                }
                Base::Actor(model) => match cx.g.actors().into_iter().find(|a| a.model.eq_ignore_ascii_case(model)) {
                    Some(actor) => cx.a.play_as(cx.g, actor.hash64, &pack.name, actor.kind == Kind::Animal, actor.aquatic()),
                    None => return said(Mark::Unavailable, format!("{}: the running game has no model named {model}.", pack.name)),
                },
            };
            if matches!(outcome.mark, Mark::Working | Mark::Confirmed | Mark::Sent)
                && cx.l.packs.powers.pack() != Some(pack.id.as_str())
            {
                cx.l.packs.powers.start(&pack, cx.g, Instant::now());
            }
            Done::Said(outcome)
        }
        Run::PackSpawn(at) if confirm => {
            let Some(pack) = pack_at(cx.l, at).cloned() else { return Done::Quiet };
            let actor = match &pack.base {
                Base::Rig(lead) => {
                    let hash = eng::custom_chars::default_model_hash_for_mp_type(if *lead == Lead::Lucia { 1 } else { 0 });
                    cx.g.actors().into_iter().find(|a| a.hash64 == hash)
                }
                Base::Actor(model) => cx.g.actors().into_iter().find(|a| a.model.eq_ignore_ascii_case(model)),
            };
            match actor {
                Some(actor) => Done::Said(cx.a.spawn_actor(cx.g, actor.hash64, &pack.name)),
                None => said(Mark::Unavailable, format!("{}: the running game does not list its base model.", pack.name)),
            }
        }
        Run::Dog if confirm => match dog(&cx.g.actors()) {
            Some(actor) => play_as(cx, &actor),
            None => said(Mark::Unavailable, "The running game lists no dog."),
        },
        Run::Random(kind) if confirm => {
            let list = sorted(cx.g.actors().into_iter().filter(|a| a.kind == kind && !a.aquatic() && a.hash64 != f.model).collect());
            if list.is_empty() {
                return said(Mark::Unavailable, "The running game lists none of these.");
            }
            cx.l.rolls += 1;
            let actor = list[pick(f.ticks ^ cx.l.rolls.rotate_left(32), list.len())].clone();
            play_as(cx, &actor)
        }
        Run::Weapon(hash32) if confirm => match cx.g.weapons().into_iter().find(|w| w.hash32 == hash32) {
            Some(w) => give(cx, &w),
            None => said(Mark::Unavailable, "The game does not list this weapon now."),
        },
        Run::GiveLoadout if confirm => {
            if cx.p.loadout.is_empty() {
                return said(Mark::Unavailable, "No loadout saved yet: give weapons from this menu, then Save Loadout.");
            }
            let all = cx.g.weapons();
            let have: Vec<Weapon> = cx.p.loadout.iter().filter_map(|x| all.iter().find(|w| u64::from(w.hash32) == x.key).cloned()).collect();
            if have.is_empty() {
                return said(Mark::Unavailable, "The game lists none of the loadout's weapons now.");
            }
            let gives: Vec<(u32, Cmd)> = have.iter().map(|w| (w.hash32, w.give())).collect();
            let missing = cx.p.loadout.len() - have.len();
            let note = if missing == 0 {
                String::new()
            } else {
                format!(" ({missing} not in this game)")
            };
            Done::Said(cx.a.give_weapons(
                cx.g,
                &gives,
                &format!("Loadout of {}{note}", have.len()),
                true,
                weapons_readable(),
            ))
        }
        Run::AddAmmo if confirm => {
            let all = cx.g.weapons();
            let Some(w) = cx.l.given.last().and_then(|x| all.iter().find(|w| u64::from(w.hash32) == x.key)) else {
                return said(Mark::Unavailable, "Add Ammo is for a weapon this menu gave: give one first. Refill Equipped Weapon fills any.");
            };
            if w.ammo_item == 0 {
                return said(Mark::Unavailable, format!("{} has no ammo item in this game build; Refill Equipped Weapon fills it.", w.name));
            }
            let n = AMMO[cx.l.ammo];
            // An item of the inventory: confirmed when the inventory takes it.
            Done::Said(cx.a.give_item(cx.g, w.ammo_item, n, &format!("Ammo for {}", w.name)))
        }
        Run::RemovePiece if confirm => {
            cx.a.keep_outfit(f);
            let (name, group) = PIECES[cx.l.piece];
            sent(cx.g, Cmd::ClearWardrobeSlotGroup { group, nearest_npc: false }, &format!("{name} off"))
        }
        Run::Strip if confirm => {
            cx.a.keep_outfit(f);
            sent(cx.g, Cmd::StripPlayerClothes, "All removable clothing off")
        }
        Run::SaveBuild if confirm => {
            if f.vehicle == 0 || f.vehicle_model == 0 {
                return said(Mark::Unavailable, "Save This Build: get in the vehicle first.");
            }
            let Some(v) = cx.g.vehicles().into_iter().find(|v| v.hash64 == f.vehicle_model) else {
                return said(Mark::Unavailable, "This vehicle's model is not one the game lists for spawning; it is not saved.");
            };
            if cx.p.builds.len() >= MOST_BUILDS {
                return said(Mark::Unavailable, format!("{MOST_BUILDS} builds are kept; delete one first (Tab or Y on it)."));
            }
            let custom = cx.a.custom(f.vehicle);
            let n = cx.p.builds.iter().filter(|b| b.hash64 == v.hash64).count() + 1;
            let name = format!("{} #{n}", v.name);
            cx.p.builds.push(Build { name: name.clone(), hash64: v.hash64, paint: custom.paint, maxed: custom.maxed });
            let note = if custom.paint.is_none() && !custom.maxed { " Stock: paint and upgrades from outside this menu cannot be read." } else { "" };
            said(Mark::Confirmed, format!("Saved as {name}.{note}"))
        }
        Run::Build(at) if confirm => match cx.p.builds.get(at).cloned() {
            Some(b) if cx.g.vehicles().iter().any(|v| v.hash64 == b.hash64) => Done::Said(cx.a.spawn_build(cx.g, &b.name, b.hash64, Custom { paint: b.paint, maxed: b.maxed })),
            Some(b) => said(Mark::Unavailable, format!("{}: the game does not list this vehicle now.", b.name)),
            None => Done::Quiet,
        },
        Run::Cleanup if confirm => {
            cx.g.send(Cmd::SpoonerClearAll);
            sent(cx.g, Cmd::ClearBodyguards, "Clean Up of what this menu spawned")
        }
        Run::LowGravity => {
            if std::mem::take(&mut cx.l.moon) {
                cx.g.set_flag(Flag::Loop(hook::LOOP_SUPER_JUMP), false);
            }
            cx.l.gravity = if cx.l.gravity == LOW_GRAVITY { NORMAL_GRAVITY } else { LOW_GRAVITY };
            sent(cx.g, Cmd::SetWorldGravity(GRAVITY[cx.l.gravity].1), if cx.l.gravity == LOW_GRAVITY { "Low gravity on" } else { "Low gravity off" })
        }
        Run::Moon => {
            cx.l.moon = !cx.l.moon;
            cx.g.set_flag(Flag::Loop(hook::LOOP_SUPER_JUMP), cx.l.moon);
            cx.l.gravity = if cx.l.moon { MOON_GRAVITY } else { NORMAL_GRAVITY };
            sent(cx.g, Cmd::SetWorldGravity(GRAVITY[cx.l.gravity].1), if cx.l.moon { "Moon jump on" } else { "Moon jump off" })
        }
        Run::Slow => {
            cx.l.slow = !cx.l.slow;
            sent(cx.g, Cmd::SetTimeScale(if cx.l.slow { SLOW_MOTION } else { 1.0 }), if cx.l.slow { "Slow motion on" } else { "Slow motion off" })
        }
        Run::Randomizer => {
            cx.l.randomizer = !cx.l.randomizer;
            sent(cx.g, Cmd::SetRainbomizerTraffic { enabled: cx.l.randomizer, include_all: false }, if cx.l.randomizer { "Traffic randomizer on" } else { "Traffic randomizer off" })
        }
        Run::ResetFun if confirm => {
            let mut n = reset_fun(cx.g, cx.l);
            for bit in [hook::LOOP_RAINBOW_TRAFFIC, hook::LOOP_VEH_RAINBOW, hook::LOOP_VEH_HORN_BOOST, hook::LOOP_SUPER_RUN, hook::LOOP_VEH_CAR_JUMP] {
                if cx.g.flag(Flag::Loop(bit)) {
                    n += 1;
                    cx.g.set_flag(Flag::Loop(bit), false);
                }
            }
            said(
                Mark::Sent,
                if n == 0 {
                    "No effect was on.".to_owned()
                } else {
                    format!(
                        "{n} effect{} reset: {UNVERIFIED}.",
                        if n == 1 { "" } else { "s" }
                    )
                },
            )
        }
        Run::Do(cmd) if confirm => sent(cx.g, cmd, label),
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

/// The character's own height in the engine's centimetres (its scale 1.0:
/// a pack's 185 cm is 1.028 times it, `custom_chars::effective_override_scale`).
const NATIVE_HEIGHT_CM: u16 = 180;

/// The body a saved look carries, which the engine sets when the look is
/// worn: the fat and muscle this menu set for the lead played (neutral
/// when it set none), the native height and scale. The menu reads no
/// height; the 0 cm it passed before was kept as 120 cm, and wearing the
/// look shrank the character.
fn look_body(a: &Actions, f: &Facts) -> (f32, f32, u16, f32) {
    let body = f
        .lead
        .filter(|_| !f.animal)
        .map(|l| a.body(l).clone())
        .unwrap_or_default();
    (body.fat, body.muscle, NATIVE_HEIGHT_CM, 1.0)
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
                said(
                    Mark::Confirmed,
                    format!("Amount {}. Deposit to BuckMe Bank credits it.", dollars(n)),
                )
            }
            _ => said(Mark::Unavailable, format!("An amount from $1 to {}.", dollars(super::actions::MOST_DEPOSIT))),
        },
        Field::Search => {
            cx.l.search = text.trim().to_owned();
            if cx.l.search.is_empty() { Done::Quiet } else { Done::Open(Live::VehicleSearch) }
        }
        Field::ActorSearch => {
            cx.l.actor_search = text.trim().to_owned();
            if cx.l.actor_search.is_empty() { Done::Quiet } else { Done::Open(Live::ActorSearch) }
        }
        Field::WeaponSearch => {
            cx.l.weapon_search = text.trim().to_owned();
            if cx.l.weapon_search.is_empty() { Done::Quiet } else { Done::Open(Live::WeaponSearch) }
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
    let mut n = usize::from(l.packs.powers.stop(g, Stopped::AllOff).is_some());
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
    n + reset_fun(g, l)
}


/// What changes when a file of a pack's folder (or of a folder in it) is
/// added, removed or written: each file's path, size and time, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FolderStamp(Vec<(PathBuf, u64, Option<std::time::SystemTime>)>);

fn folder_stamp(folder: &Path) -> FolderStamp {
    let mut files = Vec::new();
    let mut dirs = vec![folder.to_owned()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                if dirs.len() < 64 {
                    dirs.push(e.path());
                }
            } else {
                files.push((e.path(), meta.len(), meta.modified().ok()));
            }
        }
    }
    files.sort();
    FolderStamp(files)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::actions::tests::Fake;
    use super::*;

    /// A pack's folder reads as unchanged until one of its files changes.
    #[test]
    fn folder_stamp_moves_only_when_a_file_does() {
        let d = std::env::temp_dir().join(format!("chocolate-stamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("outfits")).unwrap();
        std::fs::write(d.join("character.json"), "{}").unwrap();
        let a = folder_stamp(&d);
        assert_eq!(a, folder_stamp(&d));
        std::fs::write(d.join("outfits").join("one.json"), "{\"name\":\"x\"}").unwrap();
        let b = folder_stamp(&d);
        assert_ne!(a, b);
        std::fs::write(d.join("character.json"), "{ }").unwrap();
        assert_ne!(b, folder_stamp(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The made-up game with what the pages list.
    #[derive(Default)]
    pub(in super::super) struct Stage {
        pub game: Fake,
        pub flags: Vec<Flag>,
        /// What the abilities tuned, and the packs' looks worn.
        pub tuned: Vec<Tune>,
        pub worn: Vec<(PathBuf, usize)>,
        /// The bodies of the looks saved.
        pub saved: Vec<(f32, f32, u16, f32)>,
        pub vehicles: Vec<Vehicle>,
        pub outfits: Vec<(u32, String, String)>,
        pub actors: Vec<Actor>,
        pub weapons: Vec<Weapon>,
        pub items: Vec<Item>,
        pub morphs: Vec<Morph>,
        /// The pad the menu gave the engine last; none before the first.
        pub pad: Option<Pad>,
    }

    impl Stage {
        pub(in super::super) fn ready() -> Stage {
            let v = |name: &str, model: &str, class: &str, hash64| Vehicle { name: name.into(), model: model.into(), class: class.into(), hash64 };
            Stage {
                game: Fake::ready(),
                flags: Vec::new(),
                tuned: Vec::new(),
                worn: Vec::new(),
                saved: Vec::new(),
                vehicles: vec![v("Bravado Coupe", "bcoupe", "Sports", 0xC0), v("Vapid Truck", "vtruck", "Trucks", 0xC1), v("Dinka Bike", "dbike", "Bikes", 0xC2)],
                outfits: vec![(7, "Casual".into(), "F".into()), (21, "Beach".into(), "F".into()), (30, "Suit".into(), "M".into()), (40, "Raincoat".into(), "U".into())],
                actors: {
                    let a = |name: &str, model: &str, kind, hash64| Actor { name: name.into(), model: model.into(), kind, hash64 };
                    vec![
                        a("Lucia", "player_story000_00", Kind::Story, super::super::actions::tests::LUCIA),
                        a("Cal", "cs_cal", Kind::Story, 0xCA1),
                        a("Beach Walker", "a_f_beach_01", Kind::Civilian, 0xB01),
                        a("Jogger", "a_m_jog_01", Kind::Civilian, 0xB02),
                        a("Patrol Officer", "s_m_cop_01", Kind::Law, 0xC09),
                        a("Boxer Dog", "crm_dog_boxer_m_00", Kind::Animal, 0xD06),
                        a("Bald Eagle", "crb_eagle_bald_00", Kind::Animal, 0xEA6),
                        a("Bull Shark", "crf_shark_bull_00", Kind::Animal, 0x5A4),
                    ]
                },
                weapons: {
                    let w = |name: &str, model: &str, class: &str, hash32, ammo_item| Weapon { name: name.into(), model: model.into(), class: class.into(), hash32, award: hash32 + 1, ammo_award: hash32 + 2, ammo_item };
                    vec![w("Pistol", "w_pi_pistol", "Handguns", 0x51, 0xA51), w("Carbine", "w_ar_carbine", "Rifles", 0x52, 0xA52), w("Bat", "w_me_bat", "Melee", 0x53, 0)]
                },
                morphs: {
                    let m = |region: &str, name: &str, hash, min| Morph {
                        region: region.into(),
                        name: name.into(),
                        hash,
                        min,
                        max: 1.5,
                    };
                    vec![
                        m("Bust / Chest", "Breasts Size", 0x70B0_D600, -1.0),
                        m("Glutes / Buttocks", "Buttocks Size", 0x6771_D74B, -1.0),
                        m("Glutes / Buttocks", "Buttocks Weight", 0x7D60_5FDC, -1.0),
                        m("Glutes / Buttocks", "Buttocks Muscle", 0x1342_F586, -0.5),
                        m("Hips & Waist", "Hips Width", 0x15D0_A4A8, -1.0),
                        m("Legs", "Thighs Weight", 0x8AB1_6CDE, -1.0),
                        m("Arms", "Upper Arms / Biceps", 0x7F76_781D, -0.5),
                    ]
                },
                items: {
                    use super::super::actions::tests::{ADRENALINE, ZOMBIX};
                    let i = |name: &str, desc: &str, category: &str, hash| Item {
                        name: name.into(),
                        desc: desc.into(),
                        category: category.into(),
                        hash,
                    };
                    vec![
                        i("Zombix", "", "Food & Snacks", ZOMBIX),
                        i(
                            "Adrenaline",
                            "Overpowers Health, Stamina, and Focus temporarily.",
                            "Medical & Buffs",
                            ADRENALINE,
                        ),
                        i("Duffel Bag", "", "Tools", 0x7),
                    ]
                },
                pad: None,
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

        fn actors(&self) -> Vec<Actor> {
            self.actors.clone()
        }

        fn weapons(&self) -> Vec<Weapon> {
            self.weapons.clone()
        }

        fn items(&self) -> Vec<Item> {
            self.items.clone()
        }

        fn body_morphs(&self) -> Vec<Morph> {
            self.morphs.clone()
        }

        fn tune(&mut self, tune: Tune) {
            self.tuned.push(tune);
        }

        fn pack_outfits(&self, _folder: &Path) -> Vec<String> {
            vec!["Signature Look".into(), "Night".into()]
        }

        fn wear_pack(&mut self, folder: &Path, outfit: usize) -> Result<String, String> {
            self.worn.push((folder.to_owned(), outfit));
            Ok(format!("pack look {outfit}"))
        }

        fn save_look(&mut self, body: (f32, f32, u16, f32)) -> Result<String, String> {
            self.saved.push(body);
            Ok(format!("look {}", self.saved.len()))
        }

        fn pad(&mut self, pad: &Pad) {
            self.pad = Some(*pad);
        }
    }

    #[test]
    fn a_list_from_the_engine_is_read_once_in_its_time_and_again_after() {
        let t = Instant::now();
        let mut slot: Option<(Instant, Vec<u32>)> = None;
        let reads = std::cell::Cell::new(0);
        let read = |v: Vec<u32>| {
            reads.set(reads.get() + 1);
            v
        };
        assert_eq!(kept(&mut slot, t, || read(vec![1])), [1]);
        assert_eq!(
            kept(&mut slot, t + LISTS / 2, || read(vec![2])),
            [1],
            "kept"
        );
        assert_eq!(
            kept(&mut slot, t + LISTS, || read(vec![3])),
            [3],
            "read anew once old"
        );
        assert_eq!(reads.get(), 2);
        // An engine still scanning gives none: asked again at once.
        let mut empty: Option<(Instant, Vec<u32>)> = None;
        assert!(kept(&mut empty, t, Vec::new).is_empty());
        assert_eq!(kept(&mut empty, t, || vec![9]), [9]);
    }

    #[test]
    fn a_saved_look_carries_the_body_this_menu_set_at_the_characters_own_height() {
        let mut a = Actions::default();
        let mut f = Fake::ready().facts;
        assert_eq!(look_body(&a, &f), (0.0, 0.0, 180, 1.0));
        let mut g = Fake::ready();
        a.change_body(&mut g, "Body Fat", |p| p.fat = 0.5);
        assert_eq!(look_body(&a, &f), (0.5, 0.0, 180, 1.0));
        // Jason's is his own; an animal has none.
        f.lead = Some(Lead::Jason);
        assert_eq!(look_body(&a, &f), (0.0, 0.0, 180, 1.0));
        f.lead = Some(Lead::Lucia);
        f.animal = true;
        assert_eq!(look_body(&a, &f).0, 0.0);
        // The row itself keeps the look with that body: never the 0 cm the
        // engine kept as 120 cm.
        let mut b = Bench::new();
        let mut g = Fake::ready();
        b.a.change_body(&mut g, "Body Fat", |p| p.fat = 0.5);
        assert_eq!(
            said_mark(b.press(Live::Wardrobe, "Save Current Look", 0)),
            (Mark::Confirmed, "Look saved as look 1.".to_owned())
        );
        assert_eq!(b.stage.saved, [(0.5, 0.0, 180, 1.0)]);
    }

    #[test]
    fn rows_say_what_they_do_and_deleting_a_vehicle_is_asked_twice() {
        let mut b = Bench::new();
        // The engine's MaxAllPlayerStats raises no stat.
        assert!(!b.labels(Live::Player).iter().any(|l| l == "Max All Stats"));
        let row = b.row(Live::Player, "Refill & Clean (No Penalties)");
        assert!(
            row.about
                .contains("Stats such as Strength or Cardio are not changed")
        );
        assert_eq!(
            said_mark(b.press(Live::Player, "Refill & Clean (No Penalties)", 0)).0,
            Mark::Sent
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::MaxAllPlayerStats)
        ));
        b.stage.game.facts.vehicle = 0x4000;
        let before = b.stage.game.sent.len();
        assert!(
            text(b.press(Live::Vehicle, "Delete This Vehicle", 0))
                .starts_with("Delete This Vehicle? Press Enter again")
        );
        assert_eq!(b.stage.game.sent.len(), before);
        assert_eq!(
            said_mark(b.press(Live::Vehicle, "Delete This Vehicle", 0)),
            (
                Mark::Sent,
                "Delete This Vehicle: sent, unverified.".to_owned()
            )
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::DeleteCurrentVehicle)
        ));
    }

    #[test]
    fn a_part_stepped_twice_before_the_read_fits_the_one_after_the_one_being_fitted() {
        let mut b = Bench::new();
        b.stage.game = super::super::actions::tests::in_a_car();
        b.press(Live::Vehicle, "Customize", 0);
        b.stage.game.tick();
        let hood = "Hood / Bonnet";
        b.press(Live::Parts, hood, 1);
        b.press(Live::Parts, hood, 1);
        let fitted: Vec<u32> = b
            .stage
            .game
            .sent
            .iter()
            .filter_map(|c| match c {
                Cmd::ApplyVehicleLscItem { item_hash, .. } => Some(*item_hash),
                _ => None,
            })
            .collect();
        assert_eq!(
            fitted,
            [0xA2, 0xA3],
            "the second press steps on from the first"
        );
        let done = b.settle();
        assert_eq!(done.last().map(|o| o.mark), Some(Mark::Confirmed));
        assert_eq!(
            b.stage
                .game
                .facts
                .parts
                .slot(super::super::actions::tests::HOOD)
                .map(|s| s.fitted),
            Some(0xA3)
        );
    }

    #[test]
    fn the_bridge_takes_the_engines_bits_and_triggers_as_bytes() {
        use super::super::prefs::pad::{A, LS, RB, X};
        // The engine's masks (`hook.rs`: PAD_A 0x4, PAD_X 0x10, PAD_RB 0x800,
        // PAD_L3 0x1000) are GameInput's, which the menu reads.
        assert_eq!((A, X, RB, LS), (0x4, 0x10, 0x800, 0x1000));
        let pad = Pad {
            buttons: RB | LS,
            left_trigger: 1.0,
            right_trigger: 0.2,
            left_x: -0.5,
            left_y: 0.9,
            right_x: 1.0,
            right_y: 1.0,
        };
        assert_eq!(bridge(&pad), (0x1800, 255, 51, -0.5, 0.9));
        let out_of_range = Pad {
            left_trigger: -1.0,
            right_trigger: 7.0,
            ..Pad::default()
        };
        assert_eq!(bridge(&out_of_range), (0, 0, 255, 0.0, 0.0));
    }

    #[test]
    fn a_pad_is_not_written_to_an_engine_not_started() {
        // The tests never start the engine: the bridge stays as it was.
        assert!(started().get().is_none());
        Real::default().pad(&Pad {
            buttons: 0x800,
            right_trigger: 1.0,
            left_y: 1.0,
            ..Pad::default()
        });
        let b = &eng::menu::BRIDGE;
        use std::sync::atomic::Ordering::Relaxed;
        assert_eq!(b.pad_buttons.load(Relaxed), 0);
        assert_eq!(b.pad_rt_u8.load(Relaxed), 0);
        assert_eq!(b.pad_ly_bits.load(Relaxed), 0);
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

        fn row(&mut self, page: Live, label: &str) -> Entry {
            self.rows(page).into_iter().find(|e| e.label == label).unwrap_or_else(|| panic!("no row {label}"))
        }

        fn labels(&mut self, page: Live) -> Vec<String> {
            self.rows(page).into_iter().map(|e| e.label).collect()
        }

        fn rows(&mut self, page: Live) -> Vec<Entry> {
            let f = self.stage.facts();
            entries(
                page,
                &View {
                    g: &self.stage,
                    f: &f,
                    l: &self.l,
                    p: &self.p,
                    a: &self.a,
                },
            )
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
                out.extend(
                    self.a
                        .poll(&mut self.stage, super::super::actions::tests::at())
                        .into_iter()
                        .map(|(_, o)| o),
                );
                if !self.a.working() {
                    break;
                }
            }
            out
        }
    }

    /// What a press said, with its mark.
    fn said_mark(d: Done) -> (Mark, String) {
        match d {
            Done::Said(o) | Done::AllOff(o) => (o.mark, o.text),
            _ => panic!("nothing said"),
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
    fn body_and_physique_edits_lucia_and_jason_apart_with_the_games_morphs() {
        const GLUTES: u32 = 0x6771_D74B;
        const HIPS: u32 = 0x15D0_A4A8;
        let mut b = Bench::new();
        // Opened from the Wardrobe; the lower body listed first.
        assert_eq!(
            b.row(Live::Wardrobe, "Body & Physique").show,
            Shown::Opens(Live::Body, String::new())
        );
        let labels = b.labels(Live::Body);
        assert_eq!(
            labels[..6],
            [
                "Character",
                "Preset",
                "Body Fat",
                "Muscle",
                "Buttocks Size",
                "Buttocks Weight"
            ]
        );
        assert_eq!(
            b.row(Live::Body, "Character").show,
            Shown::Info("Lucia".into())
        );
        // Max Lower Body: the game's maximum on the glutes, hips and thighs.
        while b.row(Live::Body, "Preset").show != Shown::Choice("Max Lower Body".into()) {
            b.press(Live::Body, "Preset", 1);
        }
        assert!(
            b.stage.game.sent.is_empty(),
            "choosing a preset gives nothing"
        );
        let (mark, text) = said_mark(b.press(Live::Body, "Preset", 0));
        assert_eq!(mark, Mark::Sent, "no read-back of a shape: never APPLIED");
        assert!(text.contains("Lucia's body"), "{text}");
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SetGranularBodyMorph { expr_hash: GLUTES, value, nearest_npc: false } if *value == 1.5)));
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SetGranularBodyMorph { expr_hash: HIPS, value, nearest_npc: false } if *value == 1.5)));
        assert_eq!(
            b.row(Live::Body, "Buttocks Size").show,
            Shown::Choice("+1.50".into())
        );
        assert_eq!(
            b.row(Live::Body, "Character").show,
            Shown::Info("Lucia (changed)".into())
        );
        // Left and Right: a step of 0.25, kept within the game's range.
        b.press(Live::Body, "Buttocks Size", 1);
        assert_eq!(
            b.row(Live::Body, "Buttocks Size").show,
            Shown::Choice("+1.50".into()),
            "at its most"
        );
        b.press(Live::Body, "Buttocks Size", -1);
        assert_eq!(
            b.row(Live::Body, "Buttocks Size").show,
            Shown::Choice("+1.25".into())
        );
        // Saved for Lucia; Jason is another body, the game's own.
        assert_eq!(
            said_mark(b.press(Live::Body, "Save Physique", 0)).0,
            Mark::Confirmed
        );
        assert!(
            b.p.physiques[0].contains("6771D74B=1.25"),
            "{}",
            b.p.physiques[0]
        );
        b.stage.game.sent.clear();
        b.stage.game.facts.lead = Some(Lead::Jason);
        let switched = b.settle();
        assert!(
            switched.iter().any(|o| o.text.contains("Now Jason")),
            "{switched:?}"
        );
        assert!(
            b.stage
                .game
                .sent
                .iter()
                .any(|c| matches!(c, Cmd::ResetAllGranularBodyMorphs { nearest_npc: false }))
        );
        assert!(
            !b.stage
                .game
                .sent
                .iter()
                .any(|c| matches!(c, Cmd::SetGranularBodyMorph { .. })),
            "Lucia's morphs are not Jason's"
        );
        assert_eq!(
            b.row(Live::Body, "Buttocks Size").show,
            Shown::Choice("+0.00".into())
        );
        assert_eq!(
            said_mark(b.press(Live::Body, "Load Saved Physique", 0)).0,
            Mark::Unavailable,
            "nothing saved for Jason"
        );
        // Copy from Lucia, then back to the game's own.
        b.press(Live::Body, "Copy From Lucia", 0);
        assert_eq!(
            b.row(Live::Body, "Buttocks Size").show,
            Shown::Choice("+1.25".into())
        );
        b.press(Live::Body, "Restore Default", 0);
        assert_eq!(
            b.row(Live::Body, "Character").show,
            Shown::Info("Jason".into())
        );
        // Back to Lucia: hers is given again; Load gives the saved one.
        b.stage.game.sent.clear();
        b.stage.game.facts.lead = Some(Lead::Lucia);
        b.settle();
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SetGranularBodyMorph { expr_hash: GLUTES, value, nearest_npc: false } if *value == 1.25)));
        assert_eq!(
            said_mark(b.press(Live::Body, "Load Saved Physique", 0)).0,
            Mark::Sent
        );
        // As an animal, or another character: refused.
        b.stage.game.facts.animal = true;
        assert_eq!(
            said_mark(b.press(Live::Body, "Buttocks Size", 1)).0,
            Mark::Unavailable
        );
        b.stage.game.facts.animal = false;
        b.stage.game.facts.lead = None;
        assert_eq!(
            said_mark(b.press(Live::Body, "Hips Width", 1)).0,
            Mark::Unavailable
        );
        // A saved physique written by hand: a morph past its own range is
        // brought into it (Buttocks Muscle goes no lower than -0.5).
        const GLUTES_MUSCLE: u32 = 0x1342_F586;
        b.stage.game.facts.lead = Some(Lead::Lucia);
        b.p.physiques[Lead::Lucia.at()] = format!("0,0;{GLUTES_MUSCLE:08X}=-1");
        b.press(Live::Body, "Load Saved Physique", 0);
        assert_eq!(b.a.body(Lead::Lucia).morph(GLUTES_MUSCLE), -0.5);
        // While a lead's physique is not the game's own the game is watched
        // (for the story's switch); with both the game's own, it is not.
        assert!(b.a.watching());
        b.press(Live::Body, "Restore Default", 0);
        b.settle();
        assert!(b.a.body(Lead::Jason).is_default());
        assert!(
            !b.a.watching(),
            "nothing to give on a switch: nothing watched"
        );
    }

    #[test]
    fn every_preset_stays_in_the_games_ranges() {
        let morphs = Stage::ready().morphs;
        for name in PRESETS {
            let p = preset(name, &morphs, 7);
            assert!(
                (-1.0..=1.0).contains(&p.fat) && (-0.5..=1.0).contains(&p.muscle),
                "{name}: {p:?}"
            );
            for &(h, v) in &p.morphs {
                let m = morphs.iter().find(|m| m.hash == h).expect("a listed morph");
                assert!(v >= m.min && v <= m.max, "{name}: {} {v}", m.name);
            }
            // What the settings file keeps reads back the same.
            let back = Physique::parse(&p.text()).expect("parses");
            assert_eq!(back.morphs.len(), p.morphs.len(), "{name}");
        }
        assert!(preset("Default", &morphs, 0).is_default());
        assert_ne!(preset("Random", &morphs, 1), preset("Random", &morphs, 2));
    }

    #[test]
    fn health_and_consumables_gives_items_by_the_amount_chosen() {
        use super::super::actions::tests::{ADRENALINE, ZOMBIX};
        let mut b = Bench::new();
        b.stage.game.facts.health = Some((150.0, 200.0));
        // Health read back; medical items before food; other groups left out.
        assert_eq!(
            b.row(Live::Consumables, "Health").show,
            Shown::Info("150 / 200".into())
        );
        assert_eq!(
            b.labels(Live::Consumables),
            [
                "Health",
                "Heal",
                "Refill Stamina & Cores",
                "Amount",
                "Adrenaline",
                "Zombix"
            ]
        );
        // Right on an item, or on Amount: how many a press gives (1, 5, 10, 25).
        assert_eq!(
            b.row(Live::Consumables, "Amount").show,
            Shown::Choice("5".into())
        );
        b.press(Live::Consumables, "Zombix", 1);
        assert_eq!(
            b.row(Live::Consumables, "Amount").show,
            Shown::Choice("10".into())
        );
        assert!(b.stage.game.sent.is_empty(), "choosing gives nothing");
        // Enter gives that many, confirmed by the inventory taking it.
        assert_eq!(
            said_mark(b.press(Live::Consumables, "Zombix", 0)).0,
            Mark::Working
        );
        assert!(matches!(
            b.stage.game.sent[..],
            [Cmd::GiveInventoryItem {
                item_hash32: ZOMBIX,
                quantity: 10
            }]
        ));
        assert_eq!(
            b.settle().last().map(|o| o.text.clone()),
            Some("Zombix: given (10 asked); the game's inventory took it. How many you hold is not read.".into())
        );
        b.press(Live::Consumables, "Adrenaline", 0);
        assert!(matches!(
            b.stage.game.sent[1..],
            [Cmd::GiveInventoryItem {
                item_hash32: ADRENALINE,
                quantity: 10
            }]
        ));
        b.settle();
        // Not as an animal, and nothing before the world.
        b.stage.game.facts.animal = true;
        assert_eq!(
            said_mark(b.press(Live::Consumables, "Zombix", 0)).0,
            Mark::Unavailable
        );
        // Heal and Refill are for any character: an animal too.
        assert_eq!(
            said_mark(b.press(Live::Consumables, "Heal", 0)).0,
            Mark::Sent
        );
        b.stage.game.facts.animal = false;
        b.stage.game.facts.session = Session::Loading;
        assert_eq!(
            b.row(Live::Consumables, "Health").show,
            Shown::Info("-".into())
        );
        assert_eq!(
            said_mark(b.press(Live::Consumables, "Adrenaline", 0)).0,
            Mark::Unavailable
        );
    }

    #[test]
    fn customize_reads_the_parts_and_left_and_right_fit_them() {
        use super::super::actions::tests::{HOOD, TYRES, in_a_car};
        let mut b = Bench::new();
        // On foot: nothing is read.
        assert_eq!(
            said_mark(b.press(Live::Vehicle, "Customize", 0)).0,
            Mark::Unavailable
        );
        assert_eq!(b.labels(Live::Parts), ["Not in a vehicle"]);
        b.stage.game = in_a_car();
        // Opening it asks the game for the parts; the page waits for them.
        b.stage.game.facts.parts = Parts::default();
        assert_eq!(text(b.press(Live::Vehicle, "Customize", 0)), "opens Parts");
        assert!(matches!(b.stage.game.sent[..], [Cmd::ScanVehicleLscMods]));
        assert_eq!(
            b.labels(Live::Parts),
            ["Reading the parts...", "Read Parts Again"]
        );
        b.stage.game.tick();
        assert_eq!(
            b.labels(Live::Parts),
            ["Hood / Bonnet", "Tyres", "Read Parts Again"]
        );
        assert_eq!(
            b.row(Live::Vehicle, "Customize").show,
            Shown::Opens(Live::Parts, "2".into())
        );
        assert_eq!(
            b.row(Live::Parts, "Hood / Bonnet").show,
            Shown::Choice("Stock Hood".into())
        );
        // Right: the next part, fitted and read back.
        b.stage.game.sent.clear();
        assert_eq!(
            said_mark(b.press(Live::Parts, "Hood / Bonnet", 1)).0,
            Mark::Working
        );
        assert!(matches!(
            b.stage.game.sent[..],
            [
                Cmd::ApplyVehicleLscItem {
                    cat_hash: HOOD,
                    item_hash: 0xA2
                },
                Cmd::ScanVehicleLscMods
            ]
        ));
        assert_eq!(b.settle().last().map(|o| o.mark), Some(Mark::Confirmed));
        assert_eq!(
            b.row(Live::Parts, "Hood / Bonnet").show,
            Shown::Choice("Carbon Hood".into())
        );
        // Left from the first part of a category that needs one: the last.
        b.stage.game.sent.clear();
        b.press(Live::Parts, "Tyres", -1);
        assert!(matches!(
            b.stage.game.sent[..],
            [
                Cmd::ApplyVehicleLscItem {
                    cat_hash: TYRES,
                    item_hash: 0xB2
                },
                _
            ]
        ));
        b.settle();
        // A category with one part offers None too.
        let spoiler = Slot {
            cat: 7,
            name: "Spoiler".into(),
            parts: vec![(0x51, "Ducktail".into())],
            fitted: 0x51,
        };
        assert_eq!(
            part_choices(&spoiler),
            [(0, "None".to_owned()), (0x51, "Ducktail".to_owned())]
        );
        // Played as an animal: not changed.
        b.stage.game.facts.animal = true;
        assert_eq!(
            said_mark(b.press(Live::Parts, "Hood / Bonnet", 1)).0,
            Mark::Unavailable
        );
    }

    #[test]
    fn the_first_page_has_the_six_actions_then_the_pages() {
        let mut b = Bench::new();
        let labels: Vec<String> = b.rows(Live::Home).into_iter().map(|e| e.label).collect();
        assert_eq!(
            labels,
            [
                "Add to BuckMe Bank",
                "Change Outfit",
                "Play As",
                "Spawn & Enter",
                "Duplicate & Enter",
                "Clear Wanted Level",
                "Player & Movement",
                "Health & Consumables",
                "Money & Banking",
                "Wardrobe",
                "Vehicles",
                "Weapons & Ammo",
                "Teleport",
                "World & Weather",
                "Glitches & Fun",
                "Favorites",
                "All Toggles Off",
            ]
        );
        let rows = b.rows(Live::Home);
        assert_eq!(rows[0].show, Shown::Choice("+$100,000".into()));
        assert!(rows[0].about.contains("Bank $1,000; pocket $250."), "{}", rows[0].about);
        assert_eq!(rows[1].show, Shown::Choice("Casual".into()), "the outfit read from the game");
        assert_eq!(rows[2].show, Shown::Opens(Live::PlayAs, "Lucia".into()), "who is played");
        assert_eq!(rows[4].show, Shown::Info("on foot".into()));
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
        b.press(Live::Wardrobe, "Restore Original Outfit", 0);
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
        assert_eq!(b.row(Live::Home, "Spawn & Enter").show, Shown::Choice("Vapid Truck".into()));
        b.press(Live::Home, "Spawn & Enter", 1);
        assert_eq!(b.p.vehicle.as_ref().unwrap().name, "Bravado Coupe");
        // In the truck: it is what is duplicated, and it is named.
        b.stage.game.facts.vehicle_model = 0xC1;
        assert_eq!(b.row(Live::Home, "Duplicate & Enter").show, Shown::Info("Vapid Truck".into()));
        b.press(Live::Vehicle, "Paint", 1);
        assert_eq!(text(b.press(Live::Home, "Duplicate & Enter", 0)), "Vapid Truck: spawning...");
        let done = b.settle();
        assert!(done[0].text.starts_with("Copy of Vapid Truck: spawned, and you are in it. The paint"), "{}", done[0].text);
        // The lists can leave you on foot; Spawn & Enter never does.
        b.press(Live::Vehicle, "Enter After Spawning", 0);
        assert!(!b.p.enter);
        b.press(Live::Vehicles(1), "Bravado Coupe", 0);
        assert_eq!(b.settle()[0].text, "Bravado Coupe: spawned beside you.");
        b.press(Live::Home, "Spawn & Enter", 0);
        assert_eq!(b.settle()[0].text, "Bravado Coupe: spawned, and you are in it.");
    }

    #[test]
    fn favorites_are_marked_listed_and_run() {
        let mut b = Bench::new();
        let fav = b.rows(Live::Vehicles(1)).remove(0).fav.expect("a vehicle can be a favorite");
        assert_eq!(fav.name, "Bravado Coupe");
        assert_eq!(favorite(&fav, &mut b.p), "Bravado Coupe: a favorite now.");
        assert_eq!(b.rows(Live::Vehicles(1))[0].show, Shown::Info("*".into()));
        assert_eq!(b.row(Live::Home, "Favorites").show, Shown::Opens(Live::Favorites, "1".into()));
        assert_eq!(text(b.press(Live::Favorites, "Bravado Coupe", 0)), "Bravado Coupe: spawning...");
        b.settle();
        // One the game no longer lists is said to be unavailable.
        b.stage.vehicles.clear();
        assert!(text(b.press(Live::Favorites, "Bravado Coupe", 0)).contains("does not list this vehicle"));
        assert_eq!(favorite(&fav, &mut b.p), "Bravado Coupe: no longer a favorite.");
        assert_eq!(b.rows(Live::Favorites)[0].label, "No favorites yet");
    }

    #[test]
    fn glitches_and_fun_has_the_sandbox_and_reset_undoes_all_of_it() {
        let mut b = Bench::new();
        assert_eq!(
            b.labels(Live::Fun),
            ["Low Gravity", "Moon Jump", "Super Speed", "Ragdoll Now", "Slow Motion", "Rainbow Cars", "Rainbow Paint", "Horn Boost", "Bounce Cars", "Car Jump", "Traffic Randomizer", "Spawn Random Actor", "Clean Up Spawned", "Reset All Effects"]
        );
        assert_eq!(
            text(b.press(Live::Fun, "Super Speed", 0)),
            "Super Speed on: sent, unverified."
        );
        assert_eq!(
            text(b.press(Live::Fun, "Car Jump", 0)),
            "Car Jump on: sent, unverified."
        );
        // The same flag as Player & Movement's row: one effect, two places.
        assert_eq!(b.row(Live::Player, "Fast Run").show, Shown::Toggle(true));
        b.press(Live::Fun, "Moon Jump", 0);
        b.press(Live::Fun, "Traffic Randomizer", 0);
        assert_eq!(
            text(b.press(Live::Fun, "Reset All Effects", 0)),
            "4 effects reset: sent, unverified."
        );
        assert!(b.stage.flags.is_empty() && b.l.gravity == NORMAL_GRAVITY && !b.l.randomizer);
        // A civilian, tracked for the clean-up; the player stays who they are.
        let said = text(b.press(Live::Fun, "Spawn Random Actor", 0));
        assert!(said.starts_with("Beach Walker") || said.starts_with("Jogger"), "{said}");
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SpawnPedEx { add_to_spooner: true, .. })));
        assert!(!b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SetPlayerSkinHash64(_))));
        b.press(Live::Fun, "Clean Up Spawned", 0);
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::ClearBodyguards)));
        // Car Jump is one of the toggles All Toggles Off turns off.
        b.press(Live::Fun, "Car Jump", 0);
        assert_eq!(all_off(&mut b.stage, &mut b.l), 1);
    }

    #[test]
    fn engine_status_says_exactly_why_a_wardrobe_row_is_or_is_not_there() {
        let keys = ["strip_base_outfit_hash"];
        assert_eq!(
            row_state(&Session::Ready, "Wardrobe", &keys),
            ("ready".into(), "Listed on Wardrobe and bound (strip_base_outfit_hash); the engine is attached and the game's tick runs.".into())
        );
        assert_eq!(row_state(&Session::Loading, "Wardrobe", &keys).0, "standby");
        let (value, why) = row_state(&Session::Searching("title image not recognised".into()), "Wardrobe", &keys);
        assert_eq!(value, "no game build");
        assert!(why.contains("title image not recognised") && why.contains("game build 1.0.2.1"), "{why}");
        assert_eq!(row_state(&Session::Off, "Wardrobe", &keys).0, "engine off");
        assert_eq!(row_state(&Session::NotStarted("no folder".into()), "Wardrobe", &keys), ("not started".into(), "The menu's engine has not started (no folder).".into()));
        // A binding the table lacks: the row is left out, and that is said first.
        assert_eq!(
            row_state(&Session::Ready, "Wardrobe", &["strip_base_outfit_hash", "no_such_binding"]),
            ("unbound".into(), "Left out of Wardrobe: the address table for game build 1.0.2.1 has no no_such_binding.".into())
        );
        // The table of this build has the strip's binding, so the row is listed.
        let mut b = Bench::new();
        assert!(
            b.labels(Live::Wardrobe)
                .contains(&"Remove All Clothing".to_owned())
        );
        assert_eq!(
            text(b.press(Live::Wardrobe, "Remove All Clothing", 0)),
            "All removable clothing off: sent, unverified."
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::StripPlayerClothes)
        ));
        b.press(Live::Wardrobe, "Restore Original Outfit", 0);
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::RestoreDefaultOutfit)));
    }

    /// A packs folder with the sample pack in it, listed.
    fn with_sample_pack(b: &mut Bench, name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("chocolate-pack-pages-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("nova-flare")).unwrap();
        std::fs::write(dir.join("nova-flare").join(packs::FILE), packs::tests::SAMPLE).unwrap();
        b.l.packs.dir = Some(dir.clone());
        b.l.packs.list();
        dir
    }

    #[test]
    fn a_community_pack_is_played_as_armed_restored_and_switched_off() {
        let mut b = Bench::new();
        let dir = with_sample_pack(&mut b, "play");
        assert_eq!(b.row(Live::PlayAs, "Community Packs").show, Shown::Opens(Live::Packs, "1".into()));
        assert_eq!(b.labels(Live::Packs), ["Packs Folder", "Import Packs", "Reload", "Restore Original Character", "Nova Flare"]);
        assert_eq!(
            b.labels(Live::Pack(0)),
            ["Play As Nova Flare", "Spawn Nearby", "Enabled", "Restore Original Character", "Built On", "Look: Signature Look", "Look: Night", "Flight", "Hover", "Super Speed", "Super Strength", "Energy Beam", "Version"]
        );
        assert_eq!(b.row(Live::Pack(0), "Flight").show, Shown::Info("F / LB+A".into()));
        // Played as: the engine's loader is given the pack's folder, the abilities are armed and off.
        assert_eq!(
            text(b.press(Live::Pack(0), "Play As Nova Flare", 0)),
            "pack look 0: sent, unverified."
        );
        assert_eq!(b.stage.worn, [(dir.join("nova-flare"), 0)]);
        assert_eq!(b.l.packs.powers.pack(), Some("nova-flare"));
        assert!(b.l.packs.powers.on().is_empty() && b.stage.flags.is_empty());
        let f = b.stage.facts();
        b.l.packs.powers.step(&[b'F'], 0, &f, Instant::now(), &mut b.stage);
        assert_eq!(b.row(Live::Pack(0), "Flight").show, Shown::Info("F / LB+A (on)".into()));
        // Another look of the pack keeps the abilities as they are.
        b.press(Live::Pack(0), "Look: Night", 0);
        assert_eq!(b.stage.worn.last(), Some(&(dir.join("nova-flare"), 1)));
        assert_eq!(b.l.packs.powers.on(), ["Flight"]);
        // Restore: powers off, and the look undone by the engine's clean restore.
        let said = text(b.press(Live::Packs, "Restore Original Character", 0));
        assert_eq!(
            said,
            "Nova Flare: powers off (the original character is back), 1 stopped. Restore of the pack's look: sent, unverified."
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::RestoreOriginalCharacterClean {
                restore_default_outfit: true
            })
        ));
        assert!(b.stage.flags.is_empty() && b.l.packs.powers.pack().is_none());
        // Disabled: kept in the folder, not played; All Toggles Off stops a pack's powers too.
        assert_eq!(text(b.press(Live::Pack(0), "Enabled", 0)), "nova-flare disabled.");
        assert_eq!(text(b.press(Live::Pack(0), "Play As Nova Flare", 0)), "Nova Flare is disabled: turn Enabled on first.");
        b.press(Live::Pack(0), "Enabled", 0);
        b.press(Live::Pack(0), "Play As Nova Flare", 0);
        assert_eq!(all_off(&mut b.stage, &mut b.l), 1);
        assert!(b.l.packs.powers.pack().is_none());
        // Not in a game that is loading.
        b.stage.game.facts.session = Session::Loading;
        assert!(text(b.press(Live::Pack(0), "Play As Nova Flare", 0)).starts_with("Not now"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn packs_are_imported_from_the_menu_and_a_broken_one_is_listed_with_why() {
        let mut b = Bench::new();
        let dir = with_sample_pack(&mut b, "import");
        assert_eq!(text(b.press(Live::Packs, "Import Packs", 0)), format!("Nothing waits in {}.", dir.join(packs::IMPORT).display()));
        let waiting = dir.join(packs::IMPORT).join("broken");
        std::fs::create_dir_all(&waiting).unwrap();
        std::fs::write(waiting.join(packs::FILE), "{}").unwrap();
        assert_eq!(text(b.press(Live::Packs, "Import Packs", 0)), "0 imported, 1 refused: broken: refused: schema_version: missing (1)");
        std::fs::create_dir_all(dir.join("broken")).unwrap();
        std::fs::write(dir.join("broken").join(packs::FILE), "{}").unwrap();
        assert_eq!(text(b.press(Live::Packs, "Reload", 0)), "2 packs in the folder.");
        assert_eq!(b.row(Live::Packs, "broken").show, Shown::Opens(Live::Pack(0), "error".into()));
        assert_eq!(b.labels(Live::Pack(0)), ["Not usable"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggles_go_on_and_all_off_turns_them_off() {
        let mut b = Bench::new();
        assert_eq!(
            text(b.press(Live::Player, "Never Wanted", 0)),
            "Never Wanted on: sent, unverified."
        );
        // A flag set is sent, not read back: never APPLIED.
        let god = said_mark(b.press(Live::Player, "God Mode", 0));
        assert_ne!(god.0, Mark::Confirmed);
        assert_eq!(
            god,
            (Mark::Sent, "God Mode on: sent, unverified.".to_owned())
        );
        b.press(Live::World, "Freeze Clock", 0);
        assert_eq!(b.row(Live::Home, "All Toggles Off").show, Shown::Info("3 on".into()));
        assert_eq!(
            said_mark(b.press(Live::Home, "All Toggles Off", 0)),
            (
                Mark::Sent,
                "3 toggles turned off: sent, unverified.".to_owned()
            )
        );
        assert!(b.stage.flags.is_empty() && !b.l.clock_frozen);
        assert!(b.stage.game.sent.iter().any(|c| matches!(c, Cmd::SetPlayerGodMode(false))));
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::SetClockPaused(false))));
        assert_eq!(
            said_mark(b.press(Live::Home, "All Toggles Off", 0)),
            (Mark::Sent, "No toggle was on.".to_owned())
        );
        // Never Wanted is apart from the one-press clear.
        b.stage.game.level = 2;
        b.stage.game.facts.wanted = Some(2);
        assert_eq!(b.row(Live::Home, "Clear Wanted Level").show, Shown::Info("2 stars".into()));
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
                (Live::Home, "Spawn & Enter"),
                (Live::Home, "Duplicate & Enter"),
                (Live::Home, "Clear Wanted Level"),
                (Live::PlayAs, "Play as a Dog"),
                (Live::PlayAs, "Restore Original Character"),
                (Live::Actor(0xCA1), "Spawn Nearby"),
                (Live::Weapons, "Refill All Weapons"),
                (Live::Weapons, "Remove All Weapons"),
                (Live::Wardrobe, "Remove All Clothing"),
                (Live::Fun, "Slow Motion"),
                (Live::World, "Clean Up"),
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
    fn play_as_lists_the_games_actors_by_kind_and_search() {
        let mut b = Bench::new();
        assert_eq!(
            b.labels(Live::PlayAs),
            [
                "Playing As",
                "Restore Original Character",
                "Play as a Dog",
                "Random Civilian",
                "Random Animal",
                "Search",
                "Results",
                "Story Characters",
                "Civilians",
                "Law Enforcement",
                "Animals",
                "Favorites",
                "Recently Used",
                "Community Packs",
                "Story Lead Swap",
            ]
        );
        assert_eq!(b.row(Live::PlayAs, "Animals").show, Shown::Opens(Live::Actors(3), "3".into()));
        assert_eq!(b.labels(Live::Actors(0)), ["Cal", "Lucia"]);
        assert_eq!(b.labels(Live::Actors(2)), ["Patrol Officer"]);
        // By the name shown, or by the model's own, however its parts are joined.
        let cx = &mut Ctx { g: &mut b.stage, l: &mut b.l, p: &mut b.p, a: &mut b.a };
        assert_eq!(text(typed(Field::ActorSearch, "dog", cx)), "opens ActorSearch");
        assert_eq!(b.labels(Live::ActorSearch), ["Boxer Dog"]);
        b.l.actor_search = "cs cal".into();
        assert_eq!(b.labels(Live::ActorSearch), ["Cal"]);
        b.l.actor_search = "CRB_".into();
        assert_eq!(b.labels(Live::ActorSearch), ["Bald Eagle"]);
        // An actor's page tells the two actions apart.
        assert_eq!(b.labels(Live::Actor(0xCA1)), ["Play As Cal", "Spawn Nearby", "Model", "Kind", "Restore Original Character"]);
        assert_eq!(text(b.press(Live::Actors(0), "Cal", 0)), "opens Actor(3233)");
        // A game that lists no actors, or no dog, offers neither.
        b.stage.actors.retain(|a| !a.dog());
        assert!(!b.labels(Live::PlayAs).contains(&"Play as a Dog".to_owned()));
        b.stage.actors.clear();
        assert_eq!(b.labels(Live::PlayAs), ["Playing As", "Restore Original Character", "No actors listed yet"]);
        assert_eq!(b.labels(Live::Actor(0xCA1)), ["Not in this game"]);
    }

    #[test]
    fn a_dog_and_back_and_what_waits_meanwhile() {
        let mut b = Bench::new();
        assert_eq!(text(b.press(Live::PlayAs, "Restore Original Character", 0)), "You are the original character already; nothing to restore.");
        assert_eq!(text(b.press(Live::PlayAs, "Play as a Dog", 0)), "Boxer Dog: loading the model...");
        assert!(b.settle()[0].text.starts_with("You play as Boxer Dog"));
        assert_eq!(b.row(Live::PlayAs, "Playing As").show, Shown::Info("Boxer Dog".into()));
        assert_eq!(b.row(Live::PlayAs, "Restore Original Character").show, Shown::Info("changed".into()));
        assert_eq!(b.p.recent.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Boxer Dog"]);
        // Weapons, clothes and vehicles wait; the rest does not.
        let sent = b.stage.game.sent.len();
        for (page, label) in [
            (Live::Home, "Change Outfit"),
            (Live::Home, "Spawn & Enter"),
            (Live::Home, "Duplicate & Enter"),
            (Live::Weapons, "Refill All Weapons"),
            (Live::WeaponsOf(0), "Pistol"),
            (Live::Wardrobe, "Remove All Clothing"),
            (Live::Vehicle, "Repair"),
        ] {
            assert!(text(b.press(page, label, 0)).starts_with("Not while you play as an animal"), "{label}");
        }
        assert_eq!(
            b.stage.game.sent.len(),
            sent,
            "and nothing was sent for them"
        );
        assert_eq!(
            text(b.press(Live::Player, "Heal", 0)),
            "Heal: sent, unverified."
        );
        assert_eq!(
            text(b.press(Live::Weapons, "Give Weapon", 0)),
            "opens WeaponClasses",
            "a page still opens"
        );
        // Another character on top: the way back is still the first.
        b.press(Live::Actor(0xCA1), "Play As Cal", 0);
        b.settle();
        assert_eq!(b.p.recent.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Cal", "Boxer Dog"]);
        assert_eq!(text(b.press(Live::Actor(0xCA1), "Restore Original Character", 0)), "Restoring the original character...");
        assert_eq!(b.settle()[0].text, "Original character restored (the game reads the model back).");
        assert_eq!(b.row(Live::PlayAs, "Playing As").show, Shown::Info("Lucia".into()));
        assert_eq!(text(b.press(Live::Home, "Change Outfit", 0)), "Raincoat: putting it on...", "clothes again");
    }

    #[test]
    fn random_picks_are_of_the_kind_and_spawn_nearby_leaves_the_player() {
        let mut b = Bench::new();
        for _ in 0..6 {
            b.press(Live::PlayAs, "Random Animal", 0);
            b.settle();
            let model = b.stage.game.facts.model;
            assert!([0xD06, 0xEA6].contains(&model), "a land animal or a bird, never the shark: {model:#x}");
        }
        b.press(Live::PlayAs, "Random Civilian", 0);
        b.settle();
        assert!([0xB01, 0xB02].contains(&b.stage.game.facts.model));
        b.press(Live::PlayAs, "Restore Original Character", 0);
        b.settle();
        let who = b.stage.game.facts.model;
        assert_eq!(text(b.press(Live::Actor(0xC09), "Spawn Nearby", 0)), "Patrol Officer: spawning nearby...");
        assert!(b.settle()[0].text.starts_with("Patrol Officer: spawned nearby."));
        assert_eq!((b.stage.game.facts.model, b.stage.game.facts.actors), (who, 1));
        assert_eq!(b.row(Live::World, "Clean Up").show, Shown::Info("1 spawned".into()));
        b.press(Live::World, "Clean Up", 0);
        assert!(matches!(b.stage.game.sent[b.stage.game.sent.len() - 2..], [Cmd::SpoonerClearAll, Cmd::ClearBodyguards]));
        // An actor marked is a favorite that opens its page.
        let fav = b.row(Live::Actors(3), "Boxer Dog").fav.expect("an actor can be a favorite");
        favorite(&fav, &mut b.p);
        assert_eq!(b.labels(Live::ActorFavorites), ["Boxer Dog"]);
        assert_eq!(text(b.press(Live::Favorites, "Boxer Dog", 0)), "opens Actor(3334)");
    }

    #[test]
    fn weapons_are_searched_given_saved_as_a_loadout_and_cleared_only_when_asked_twice() {
        let mut b = Bench::new();
        b.l.weapon_search = "ar carb".into();
        assert_eq!(b.labels(Live::WeaponSearch), ["Carbine"]);
        assert!(
            text(b.press(Live::Weapons, "Add Ammo", 0))
                .starts_with("Add Ammo is for a weapon this menu gave")
        );
        assert!(
            text(b.press(Live::Weapons, "Save Loadout", 0))
                .starts_with("Give the weapons you want")
        );
        assert_eq!(
            said_mark(b.press(Live::WeaponSearch, "Carbine", 0)),
            (Mark::Working, "Carbine: giving...".to_owned())
        );
        // Given; its ammo is refilled once the game reads it in the inventory.
        assert!(matches!(
            b.stage.game.sent[..],
            [Cmd::GiveWeapon {
                hash32: 0x52,
                award_hash32: 0x53,
                ammo_award_hash32: 0x54,
                equip: true
            }]
        ));
        let done = b.settle();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].mark, Mark::Confirmed);
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::InstantRefillWeaponAmmo)
        ));
        b.press(Live::Weapons, "Add Ammo", 1);
        assert_eq!(b.row(Live::Weapons, "Ammo Amount").show, Shown::Choice("250".into()));
        // Its ammo is an item of the inventory: confirmed when it takes it.
        assert_eq!(
            said_mark(b.press(Live::Weapons, "Add Ammo", 0)),
            (Mark::Working, "Ammo for Carbine: giving 250...".to_owned())
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::GiveInventoryItem {
                item_hash32: 0xA52,
                quantity: 250
            })
        ));
        assert_eq!(b.settle()[0].mark, Mark::Confirmed);
        b.press(Live::WeaponsOf(1), "Bat", 0);
        b.settle();
        assert!(text(b.press(Live::Weapons, "Add Ammo", 0)).starts_with("Bat has no ammo item"));
        assert_eq!(text(b.press(Live::Weapons, "Save Loadout", 0)), "Loadout saved: 2 weapons.");
        let before = b.stage.game.sent.len();
        assert_eq!(
            text(b.press(Live::Weapons, "Give Saved Loadout", 0)),
            "Loadout of 2: giving..."
        );
        assert!(matches!(
            b.stage.game.sent[before..],
            [
                Cmd::GiveWeapon { hash32: 0x52, .. },
                Cmd::GiveWeapon { hash32: 0x53, .. }
            ]
        ));
        assert_eq!(b.settle()[0].mark, Mark::Confirmed);
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::RefillAllAmmo)));
        // The two toggles are each their own.
        b.press(Live::Weapons, "Unlimited Ammo", 0);
        assert_eq!(b.stage.flags, [Flag::Loop(hook::LOOP_INF_AMMO)]);
        b.press(Live::Weapons, "No Reload", 0);
        b.press(Live::Weapons, "Unlimited Ammo", 0);
        assert_eq!(b.stage.flags, [Flag::Loop(hook::LOOP_NO_RELOAD)]);
        // Clearing everything is asked twice, and anything else between cancels.
        let before = b.stage.game.sent.len();
        assert!(text(b.press(Live::Weapons, "Remove All Weapons", 0)).starts_with("Remove All Weapons? Press Enter again"));
        b.press(Live::Weapons, "Ammo Amount", 1);
        assert!(text(b.press(Live::Weapons, "Remove All Weapons", 0)).starts_with("Remove All Weapons? Press Enter again"));
        assert_eq!(b.stage.game.sent.len(), before);
        assert_eq!(
            text(b.press(Live::Weapons, "Remove All Weapons", 0)),
            "Remove All Weapons: sent, unverified."
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::RemoveAllWeapons)
        ));
    }

    #[test]
    fn clothes_come_off_and_the_outfit_before_is_the_one_restored() {
        let mut b = Bench::new();
        b.press(Live::Wardrobe, "Remove Item", 1);
        assert_eq!(
            b.row(Live::Wardrobe, "Remove Item").show,
            Shown::Choice("Glasses".into())
        );
        assert!(
            b.stage.game.sent.is_empty(),
            "choosing a piece removes nothing"
        );
        assert_eq!(
            text(b.press(Live::Wardrobe, "Remove Item", 0)),
            "Glasses off: sent, unverified."
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::ClearWardrobeSlotGroup {
                group: 1,
                nearest_npc: false
            })
        ));
        assert_eq!(
            text(b.press(Live::Wardrobe, "Remove All Clothing", 0)),
            "All removable clothing off: sent, unverified."
        );
        assert!(matches!(
            b.stage.game.sent.last(),
            Some(Cmd::StripPlayerClothes)
        ));
        // The game reads another outfit meanwhile; the first is what comes back.
        b.stage.game.facts.outfit = 21;
        b.press(Live::Wardrobe, "Restore Original Outfit", 0);
        b.stage.game.facts.outfit = 7;
        assert_eq!(b.settle()[0].text, "Original outfit restored (the game reads it back).");
    }

    #[test]
    fn a_build_is_saved_spawned_and_deleted_only_when_asked_twice() {
        let mut b = Bench::new();
        assert!(text(b.press(Live::Vehicle, "Save This Build", 0)).starts_with("Save This Build: get in"));
        b.press(Live::Vehicles(1), "Bravado Coupe", 0);
        b.settle();
        b.stage.game.facts.vehicle_model = 0xC0;
        b.press(Live::Vehicle, "Paint", 1);
        b.press(Live::Vehicle, "Max Upgrades", 0);
        assert_eq!(text(b.press(Live::Vehicle, "Save This Build", 0)), "Saved as Bravado Coupe #1.");
        assert_eq!(b.p.builds, [Build { name: "Bravado Coupe #1".into(), hash64: 0xC0, paint: Some(PAINTS[1].1), maxed: true }]);
        assert_eq!(b.row(Live::Builds, "Bravado Coupe #1").show, Shown::Info("paint, upgrades".into()));
        let first = b.stage.game.facts.vehicle;
        assert_eq!(text(b.press(Live::Builds, "Bravado Coupe #1", 0)), "Bravado Coupe #1: spawning...");
        assert_eq!(b.settle()[0].text, "Bravado Coupe #1: spawned, and you are in it. Its saved paint and upgrades were queued.");
        assert_ne!(b.stage.game.facts.vehicle, first);
        assert!(text(b.press(Live::Builds, "Bravado Coupe #1", -1)).starts_with("Delete Bravado Coupe #1? Left again"));
        assert_eq!(b.p.builds.len(), 1);
        assert_eq!(text(b.press(Live::Builds, "Bravado Coupe #1", -1)), "Bravado Coupe #1: deleted.");
        assert_eq!(b.labels(Live::Builds), ["No builds saved"]);
    }

    #[test]
    fn effects_go_on_and_reset_all_effects_undoes_each() {
        let mut b = Bench::new();
        b.press(Live::Fun, "Moon Jump", 0);
        assert_eq!(b.stage.flags, [Flag::Loop(hook::LOOP_SUPER_JUMP)]);
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::SetWorldGravity(g)) if *g < 0.2));
        b.press(Live::Fun, "Low Gravity", 0);
        assert_eq!(b.row(Live::Fun, "Low Gravity").show, Shown::Toggle(true));
        assert_eq!(b.row(Live::Fun, "Moon Jump").show, Shown::Toggle(false), "one gravity at a time");
        b.press(Live::Fun, "Slow Motion", 0);
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::SetTimeScale(s)) if *s < 1.0));
        b.press(Live::Fun, "Traffic Randomizer", 0);
        b.press(Live::Fun, "Rainbow Cars", 0);
        b.press(Live::Fun, "Horn Boost", 0);
        assert_eq!(
            text(b.press(Live::Fun, "Bounce Cars", 0)),
            "Bounce Cars: sent, unverified."
        );
        let before = b.stage.game.sent.len();
        assert_eq!(
            said_mark(b.press(Live::Fun, "Reset All Effects", 0)),
            (Mark::Sent, "5 effects reset: sent, unverified.".to_owned())
        );
        let undone = &b.stage.game.sent[before..];
        assert!(matches!(undone, [Cmd::SetWorldGravity(g), Cmd::SetTimeScale(s), Cmd::SetRainbomizerTraffic { enabled: false, .. }] if *g == 1.0 && *s == 1.0), "{undone:?}");
        assert!(!b.stage.flags.iter().any(|f| matches!(f, Flag::Loop(bit) if [hook::LOOP_RAINBOW_TRAFFIC, hook::LOOP_VEH_HORN_BOOST].contains(bit))));
        assert_eq!(text(b.press(Live::Fun, "Reset All Effects", 0)), "No effect was on.");
        // All Toggles Off undoes them as well.
        b.press(Live::Fun, "Slow Motion", 0);
        b.press(Live::Home, "All Toggles Off", 0);
        assert!(matches!(b.stage.game.sent.last(), Some(Cmd::SetTimeScale(s)) if *s == 1.0));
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
