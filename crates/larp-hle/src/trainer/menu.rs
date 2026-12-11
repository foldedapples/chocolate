//! Chocolate Menu's pages, its input and its panel.
//!
//! Driven by the keyboard (arrows, Enter, Escape or Backspace, Page Up and
//! Page Down, digits while a number is typed) or a pad (d-pad or left
//! stick, A, B, LB and RB). Up and Down move, Left and Right change the
//! value of a row, A or Enter selects, B or Escape goes back a page and
//! closes the menu from its first.

use std::time::{Duration, Instant};

use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use super::cheats::{self, Effect, Kind, Num, Type};
use super::engine::{self, Live};
use super::finder::{self, Finder, What};
use super::memory::{self, Compare, Found, Search};
use super::prefs::{self, COMBOS, KEYS, SPEEDS};
use super::{State, VERSION, clock, state};

/// The menu's actions, as bits of what is held.
const UP: u32 = 1;
const DOWN: u32 = 2;
const LEFT: u32 = 4;
const RIGHT: u32 = 8;
const CONFIRM: u32 = 0x10;
const BACK: u32 = 0x20;
const PREV: u32 = 0x40;
const NEXT: u32 = 0x80;
const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;

const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(80);
/// While open, the panel is made anew this often (values, a search's
/// progress) when it changed.
const REFRESH: Duration = Duration::from_millis(250);

const COLUMNS: u16 = 46;
const VISIBLE: usize = 14;
/// The longest value shown on a row.
const MOST_VALUE: usize = 18;
/// The most search results listed.
const LISTED: usize = 500;

const CHOCOLATE: [u8; 3] = [214, 160, 112];
/// The menu's name over Chocolate's banner.
const CREAM: [u8; 3] = [255, 238, 214];
const ON: [u8; 3] = [86, 214, 120];
const OFF: [u8; 3] = [222, 82, 82];
const UNUSABLE: [u8; 3] = [84, 90, 102];
const DOT: &str = "\u{25CF}";
const OPENS: &str = "\u{25B8}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    /// A page of the live engine's.
    Live(Live),
    /// The pages of `cheats.toml`, and the cash finder.
    Custom,
    Money,
    Time,
    Cheats(cheats::Page),
    Mods,
    Runtimes,
    Memory,
    Results,
    Address,
    Frozen,
    Viewer,
    Settings,
    Problems,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Main => "Main menu",
            Page::Live(l) => l.title(),
            Page::Custom => "Custom cheats",
            Page::Money => "Cash finder",
            Page::Time => "Game speed & clock",
            Page::Cheats(cheats::Page::Player) => "Player",
            Page::Cheats(cheats::Page::Clothing) => "Clothing",
            Page::Cheats(cheats::Page::Character) => "Character",
            Page::Cheats(cheats::Page::Teleport) => "Teleport",
            Page::Mods => "Mods",
            Page::Runtimes => "Runtimes",
            Page::Cheats(cheats::Page::Vehicle) => "Vehicles",
            Page::Cheats(cheats::Page::World) => "World & weather",
            Page::Cheats(cheats::Page::Fun) => "Fun & glitches",
            Page::Cheats(cheats::Page::Weapons) => "Weapons",
            Page::Cheats(cheats::Page::Misc) => "Other",
            Page::Memory => "Memory tools",
            Page::Results => "Search results",
            Page::Address => "Address",
            Page::Frozen => "Frozen addresses",
            Page::Viewer => "Memory viewer",
            Page::Settings => "Settings",
            Page::Problems => "Cheat file",
        }
    }
}

/// What a row does.
#[derive(Debug, Clone, PartialEq)]
enum Id {
    Go(Page),
    /// A row of a live page: its place and its key.
    Live(Live, usize, u64),
    Cheat(usize),
    Speed,
    /// A game speed of the Fun page: on at it, off back to 1x.
    Preset(f64),
    /// The finders' rows ([`finder`]).
    FindValue(What),
    FindSearch(What),
    FindSet(What),
    FindTo(What, i64),
    FindAdd(What, i64),
    FindHour,
    FindLock(What),
    FindClear(What),
    OpenKey,
    Combo,
    Side,
    KeepSpeed,
    /// One of the layer's options, by its key in the settings file.
    Layer(&'static str),
    Perf,
    Reload,
    Save,
    Load,
    AllOff,
    /// The Runtimes page: one runtime (repair it), all, hash again.
    Runtime(&'static str),
    RuntimesAll,
    RuntimesRefresh,
    ScanType,
    ScanValue,
    FirstScan,
    NextScan,
    Clear,
    Hit(usize),
    AddressValue,
    AddressFreeze,
    AddressView,
    Unfreeze(String),
    UnfreezeAll,
    ViewAt,
    Info,
}

/// What a row shows on its right.
#[derive(Debug, Clone, PartialEq)]
enum Show {
    Nothing,
    /// On or off; dimmed if it cannot be used.
    Dot { on: bool, usable: bool },
    Text(String, Tone),
    /// A value Left and Right change.
    Choice(String),
    /// A value typed (Enter).
    Entry(String),
    /// A page that opens.
    Opens(String),
}

#[derive(Debug, Clone)]
struct Item {
    label: String,
    show: Show,
    id: Id,
    about: String,
    dim: bool,
}

fn item(label: impl Into<String>, show: Show, id: Id, about: impl Into<String>) -> Item {
    Item { label: label.into(), show, id, about: about.into(), dim: false }
}

/// A number being typed: for which row, the text, whether in hex.
#[derive(Debug, Clone, PartialEq)]
struct Edit {
    id: Id,
    text: String,
    hex: bool,
}

pub(super) struct Menu {
    open: bool,
    /// The pages opened, the first page below them.
    stack: Vec<Page>,
    /// Per page: the row the cursor is on and the first row shown.
    places: Vec<(Page, usize, usize)>,
    held: u32,
    keys_held: Vec<u8>,
    /// The opening key or combination was held at the last poll.
    key_held: bool,
    combo_held: bool,
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    note: String,
    edit: Option<Edit>,
    drawn: Option<(Panel, Instant)>,
    // The memory tool.
    scan_type: usize,
    scan_text: String,
    compare: usize,
    found: Option<Found>,
    search: Option<Search>,
    address: u64,
    viewer: u64,
    cash: Finder,
    hour: Finder,
    /// What the live pages' stepping rows are at.
    local: engine::Local,
}

impl Default for Menu {
    fn default() -> Menu {
        Menu {
            open: false,
            stack: Vec::new(),
            places: Vec::new(),
            held: 0,
            keys_held: Vec::new(),
            key_held: false,
            combo_held: false,
            repeat: None,
            swallow: false,
            note: String::new(),
            edit: None,
            drawn: None,
            // i32 first.
            scan_type: 5,
            scan_text: "100".into(),
            compare: 0,
            found: None,
            search: None,
            address: 0,
            viewer: 0,
            cash: Finder::new(What::Cash),
            hour: Finder::new(What::Hour),
            local: engine::Local::default(),
        }
    }
}

impl Menu {
    fn page(&self) -> Page {
        self.stack.last().copied().unwrap_or(Page::Main)
    }

    fn place(&mut self, page: Page) -> &mut (Page, usize, usize) {
        if let Some(i) = self.places.iter().position(|p| p.0 == page) {
            return &mut self.places[i];
        }
        self.places.push((page, 0, 0));
        self.places.last_mut().expect("pushed")
    }

    fn scan_ty(&self) -> Type {
        Type::NUMBERS[self.scan_type]
    }

    fn finder(&mut self, what: What) -> &mut Finder {
        match what {
            What::Cash => &mut self.cash,
            What::Hour => &mut self.hour,
        }
    }
}

/// A pad as the menu reads it: GameInput's button bits and the left
/// stick (up positive).
#[derive(Debug, Clone, Copy, Default)]
pub struct Pad {
    pub buttons: u32,
    pub left_x: f32,
    pub left_y: f32,
}

/// What the title is not to get from a poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Taken {
    /// Nothing at all: pads at rest, no keys.
    pub all: bool,
    /// The key that opens the menu, never given to the title.
    pub key: u8,
}

/// The menu's share of a poll of the input: the virtual keys held, the
/// pads, and whether anything is pressed at all.
pub fn input(keys: &[u8], pads: &[Pad], anything: bool) -> Taken {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return Taken::default() };
    let key = s.prefs.virtual_key();
    let mut taken = Taken { all: false, key };
    let key_now = keys.contains(&key);
    let combo = s.prefs.combo_bits();
    let combo_now = combo != 0 && pads.iter().any(|p| p.buttons & combo == combo);
    let toggled = (key_now && !s.menu.key_held) || (combo_now && !s.menu.combo_held);
    s.menu.key_held = key_now;
    s.menu.combo_held = combo_now;
    let held = held(keys, pads);
    let typed: Vec<u8> = keys.iter().copied().filter(|k| !s.menu.keys_held.contains(k)).collect();
    s.menu.keys_held = keys.to_vec();
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if toggled {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            s.menu.repeat = None;
            s.menu.drawn = None;
            // The live engine starts with the menu's first opening: a
            // run with the menu shut is a run without it.
            #[cfg(not(test))]
            engine::start(s.dir.as_deref());
            engine::menu_open(true);
            draw(s);
        }
        taken.all = s.menu.open || s.menu.swallow;
        return taken;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            taken.all = true;
            return taken;
        }
        s.menu.swallow = false;
        return taken;
    }
    taken.all = true;
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    let mut changed = false;
    if s.menu.edit.is_some() && !typed.is_empty() {
        changed |= type_keys(s, &typed);
    }
    if act != 0 {
        act_on(s, act);
        changed = true;
    }
    if s.menu.open {
        let due = s.menu.drawn.as_ref().is_none_or(|(_, at)| now.duration_since(*at) >= REFRESH);
        if changed || due {
            draw(s);
        }
    }
    taken
}

/// The actions held on the keyboard and the pads.
fn held(keys: &[u8], pads: &[Pad]) -> u32 {
    use prefs::pad;
    // Arrows, Enter, Escape, Backspace, Page Up, Page Down.
    const KEYS: [(u8, u32); 8] =
        [(0x26, UP), (0x28, DOWN), (0x25, LEFT), (0x27, RIGHT), (0x0D, CONFIRM), (0x1B, BACK), (0x21, PREV), (0x22, NEXT)];
    const BUTTONS: [(u32, u32); 8] = [
        (pad::UP, UP),
        (pad::DOWN, DOWN),
        (pad::LEFT, LEFT),
        (pad::RIGHT, RIGHT),
        (pad::A, CONFIRM),
        (pad::B, BACK),
        (pad::LB, PREV),
        (pad::RB, NEXT),
    ];
    let mut held = KEYS.iter().filter(|(vk, _)| keys.contains(vk)).fold(0, |all, (_, a)| all | a);
    for p in pads {
        held |= BUTTONS.iter().filter(|(bit, _)| p.buttons & bit != 0).fold(0, |all, (_, a)| all | a);
        for (on, a) in [(p.left_y > 0.5, UP), (p.left_y < -0.5, DOWN), (p.left_x < -0.5, LEFT), (p.left_x > 0.5, RIGHT)] {
            if on {
                held |= a;
            }
        }
    }
    held
}

/// Keys typed into the number being edited; true if it changed.
fn type_keys(s: &mut State, typed: &[u8]) -> bool {
    let Some(edit) = s.menu.edit.as_mut() else { return false };
    let mut changed = false;
    for &vk in typed {
        let c = match vk {
            0x30..=0x39 => Some((b'0' + vk - 0x30) as char),
            0x60..=0x69 => Some((b'0' + vk - 0x60) as char),
            0xBD | 0x6D => Some('-'),
            0xBE | 0x6E => Some('.'),
            0x41..=0x46 if edit.hex => Some((b'A' + vk - 0x41) as char),
            0x08 => {
                edit.text.pop();
                changed = true;
                None
            }
            _ => None,
        };
        if let Some(c) = c
            && edit.text.len() < 24
        {
            edit.text.push(c);
            changed = true;
        }
    }
    changed
}

fn close(s: &mut State) {
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.repeat = None;
    s.menu.swallow = true;
    s.menu.drawn = None;
    engine::menu_open(false);
    overlay::hide_side();
}

/// The rows of the page shown, as the state stands.
fn items(s: &mut State) -> Vec<Item> {
    let page = s.menu.page();
    match page {
        Page::Main => {
            let mut out: Vec<Item> = if engine::allowed() {
                Live::MAIN.iter().map(|&l| item(l.title(), Show::Opens(String::new()), Id::Go(Page::Live(l)), l.about())).collect()
            } else {
                Vec::new()
            };
            out.push(item(Page::Time.title(), Show::Opens(String::new()), Id::Go(Page::Time), "Slow motion to fast forward, and the in-game clock found in memory."));
            let set_up = s.file.cheats.iter().filter(|c| c.enabled).count();
            out.push(item(
                Page::Custom.title(),
                Show::Opens(format!("{set_up}/{}", s.file.cheats.len())),
                Id::Go(Page::Custom),
                "Your own entries from cheats.toml, and the cash finder that needs no addresses.",
            ));
            let mods = super::mods();
            let loaded = mods.iter().filter(|m| m.state == super::ModState::Loaded).count();
            out.push(item("Mods", Show::Opens(loaded.to_string()), Id::Go(Page::Mods), "The .dll and .asi mods loaded from the mods folders, and where to put them."));
            out.push(item("Runtimes", Show::Opens(String::new()), Id::Go(Page::Runtimes), "DLSS, FSR, Streamline, the Direct3D 12 runtime and SDL3: what is installed, what this run loaded, install or repair."));
            out.push(item("Memory tools", Show::Opens(String::new()), Id::Go(Page::Memory), "Search the game's memory for a value, write and freeze it."));
            out.push(item("Settings", Show::Opens(String::new()), Id::Go(Page::Settings), "Keys, frame-rate cap, upscaler, saving."));
            out
        }
        Page::Live(l) => {
            let on_line = engine::state_line().1;
            engine::entries(l, &s.menu.local)
                .into_iter()
                .enumerate()
                .map(|(i, e)| {
                    let show = match e.show {
                        engine::Shown::Button => Show::Nothing,
                        engine::Shown::Toggle(on) => Show::Dot { on, usable: on_line },
                        engine::Shown::Choice(t) => Show::Choice(t),
                        engine::Shown::Opens(_, t) => Show::Opens(t),
                        engine::Shown::Info(t) => Show::Text(t, Tone::Value),
                    };
                    item(e.label, show, Id::Live(l, i, e.key), e.about)
                })
                .collect()
        }
        Page::Custom => {
            let mut out = vec![item(Page::Money.title(), Show::Opens(String::new()), Id::Go(Page::Money), "Find your cash in memory, then set it, add to it or lock it.")];
            for p in cheats::Page::ALL {
                let all = s.file.cheats.iter().filter(|c| c.page == p).count();
                if p == cheats::Page::Misc && all == 0 {
                    continue;
                }
                let set_up = s.file.cheats.iter().filter(|c| c.page == p && c.enabled).count();
                let label = Page::Cheats(p).title();
                out.push(item(label, Show::Opens(format!("{set_up}/{all}")), Id::Go(Page::Cheats(p)), format!("{set_up} of {all} entries set up in cheats.toml.")));
            }
            out
        }
        Page::Cheats(p) => {
            let mut out = Vec::new();
            if p == cheats::Page::Fun {
                for (name, speed, about) in FUN_SPEEDS {
                    let on = (clock::speed() - speed).abs() < 1e-6;
                    out.push(item(name, Show::Dot { on, usable: true }, Id::Preset(speed), about));
                }
            }
            for i in 0..s.file.cheats.len() {
                if s.file.cheats[i].page != p {
                    continue;
                }
                out.push(cheat_item(s, i));
            }
            if out.is_empty() {
                out.push(item("Nothing here in cheats.toml", Show::Nothing, Id::Info, "Add entries with this page to cheats.toml."));
            }
            out
        }
        Page::Money => finder_items(s, What::Cash),
        Page::Mods => mods_items(),
        Page::Runtimes => runtime_items(),
        Page::Time => {
            let mut out = vec![speed_item()];
            out.extend(finder_items(s, What::Hour));
            out
        }
        Page::Memory => {
            let m = &s.menu;
            let mut out = vec![
                item("Value type", Show::Choice(m.scan_ty().key().into()), Id::ScanType, "The type the search reads memory as."),
                item("Value", Show::Entry(m.scan_text.clone()), Id::ScanValue, "Enter, then type a number; Left and Right step it."),
                item("New search", Show::Nothing, Id::FirstScan, "Every place in the game's writable memory holding the value."),
            ];
            let running = m.search.as_ref().is_some_and(|x| x.progress.running.load(std::sync::atomic::Ordering::Acquire));
            if let Some(f) = &m.found {
                out.push(item(
                    "Narrow search",
                    Show::Choice(Compare::ALL[m.compare].text().into()),
                    Id::NextScan,
                    "Keep the places whose value now is the value typed, changed, the same, up or down.",
                ));
                out.push(item(
                    "Results",
                    Show::Opens(format!("{}{}", f.hits.len(), if f.capped { "+" } else { "" })),
                    Id::Go(Page::Results),
                    format!("After {} search{}.", f.scans, if f.scans == 1 { "" } else { "es" }),
                ));
                out.push(item("Clear the search", Show::Nothing, Id::Clear, ""));
            } else if running {
                out.push(item("Searching...", Show::Text(progress(m), Tone::Later), Id::Info, ""));
            }
            let frozen = memory::frozen_list().len();
            out.push(item("Frozen addresses", Show::Opens(frozen.to_string()), Id::Go(Page::Frozen), "Written again 100 times a second."));
            out.push(item("Memory viewer", Show::Opens(String::new()), Id::Go(Page::Viewer), "The bytes at an address."));
            out
        }
        Page::Results => {
            let Some(f) = &s.menu.found else { return vec![item("No search yet", Show::Nothing, Id::Info, "")] };
            let ty = f.ty.unwrap_or(Type::I32);
            let hits: Vec<(u64, Num)> = f.hits.iter().take(LISTED).copied().collect();
            let mut out: Vec<Item> = hits
                .iter()
                .enumerate()
                .map(|(n, &(at, was))| {
                    let now = super::read_typed(at, ty).map_or("?".to_owned(), |v| v.to_string());
                    let frozen = memory::frozen_list().iter().any(|x| x.at == at);
                    item(
                        format!("{at:012X}{}", if frozen { " *" } else { "" }),
                        Show::Text(now, Tone::Value),
                        Id::Hit(n),
                        format!("Was {was} at the last search. A/Enter: write, freeze, view."),
                    )
                })
                .collect();
            if out.is_empty() {
                out.push(item("Nothing found", Show::Nothing, Id::Info, "Search again with another value."));
            } else if f.hits.len() > LISTED {
                out.push(item(format!("... and {} more: narrow the search", f.hits.len() - LISTED), Show::Nothing, Id::Info, ""));
            }
            out
        }
        Page::Address => {
            let (at, ty) = (s.menu.address, s.menu.scan_ty());
            let value = super::read_typed(at, ty).map_or("?".to_owned(), |v| v.to_string());
            let frozen = memory::frozen_list().iter().any(|f| f.owner == owner(at));
            vec![
                item(format!("{at:012X}"), Show::Text(ty.key().into(), Tone::Dim), Id::Info, ""),
                item("Value", Show::Entry(value), Id::AddressValue, "Enter, type a number, Enter: written there."),
                item("Freeze at this value", Show::Dot { on: frozen, usable: true }, Id::AddressFreeze, "Written again 100 times a second."),
                item("View memory here", Show::Opens(String::new()), Id::AddressView, ""),
            ]
        }
        Page::Frozen => {
            let list = memory::frozen_list();
            let mut out: Vec<Item> = list
                .iter()
                .map(|f| {
                    let name = match f.owner.strip_prefix("mem:") {
                        Some(_) => format!("{:012X}", f.at),
                        None => s.file.cheats.iter().find(|c| c.id == f.owner).map_or(f.owner.clone(), |c| c.name.clone()),
                    };
                    let bytes: Vec<String> = f.bytes.iter().take(8).map(|b| format!("{b:02X}")).collect();
                    item(name, Show::Text(bytes.join(" "), Tone::Value), Id::Unfreeze(f.owner.clone()), "A/Enter: unfreeze.")
                })
                .collect();
            if out.is_empty() {
                out.push(item("Nothing frozen", Show::Nothing, Id::Info, ""));
            } else {
                out.push(item("Unfreeze all", Show::Nothing, Id::UnfreezeAll, ""));
            }
            let fails = memory::FREEZE_FAILS.load(std::sync::atomic::Ordering::Relaxed);
            if fails > 0 {
                out.push(item(format!("{fails} writes failed (freed memory?)"), Show::Nothing, Id::Info, ""));
            }
            out
        }
        Page::Viewer => vec![item(
            "Address",
            Show::Entry(format!("{:012X}", s.menu.viewer)),
            Id::ViewAt,
            "Enter: type an address (hex). Up/Down a row, LB/RB a page.",
        )],
        Page::Settings => {
            let p = &s.prefs;
            let layer = |key: &'static str, fallback: &str| -> Item {
                match crate::settings::option(key) {
                    Some(o) => {
                        let show = if o.fixed { Show::Text(o.value, Tone::Fixed) } else { Show::Choice(o.value) };
                        item(o.label, show, Id::Layer(key), o.when)
                    }
                    None => item(fallback, Show::Text("-".into(), Tone::Dim), Id::Info, "Not there in this run."),
                }
            };
            let mut out = vec![
                item("Open key", Show::Choice(p.key_name().into()), Id::OpenKey, "The key that opens and closes this menu."),
                item("Pad combination", Show::Choice(p.combo_name().into()), Id::Combo, "Buttons held together to open it on a pad."),
                item("Menu side", Show::Choice(if p.right { "right" } else { "left" }.into()), Id::Side, ""),
                layer("frame_rate", "Frame-rate cap"),
                layer("upscaler", "Upscaler"),
                item("Performance panel", Show::Dot { on: larp_gpu::overlay::perf::shown(), usable: true }, Id::Perf, "The F9 panel: frame rate, frame times, memory."),
                item("Keep game speed at start", Show::Dot { on: p.keep_speed, usable: true }, Id::KeepSpeed, "Start at the game speed saved with the settings."),
                item("Save menu settings", Show::Nothing, Id::Save, "To chocolate-menu.toml beside the layer's settings."),
                item("Load saved settings", Show::Nothing, Id::Load, ""),
                item("Reload cheat file", Show::Nothing, Id::Reload, "Reads cheats.toml again; everything is turned off first."),
                item("Cheat file", Show::Opens(s.file.problems.len().to_string()), Id::Go(Page::Problems), "What the cheat file says, and its mistakes."),
                item("Turn everything off", Show::Nothing, Id::AllOff, "Every cheat off, nothing frozen, game speed 1x."),
                item(Live::Engine.title(), Show::Opens(if engine::state_line().1 { "live" } else { "standby" }.into()), Id::Go(Page::Live(Live::Engine)), Live::Engine.about()),
            ];
            if s.prefs != s.saved {
                out[7].show = Show::Text("unsaved".into(), Tone::Later);
            }
            out
        }
        Page::Problems => {
            let mut out = vec![item(s.file_note.clone(), Show::Nothing, Id::Info, "")];
            if !s.file.build.is_empty() || !s.file.game.is_empty() {
                out.push(item(format!("For {} {}", s.file.game, s.file.build), Show::Nothing, Id::Info, "[meta] of cheats.toml."));
            }
            for p in &s.file.problems {
                out.push(item(p.clone(), Show::Nothing, Id::Info, p.clone()));
            }
            out
        }
    }
}

fn cheat_item(s: &mut State, i: usize) -> Item {
    let c = s.file.cheats[i].clone();
    let about = if c.enabled {
        // A number entry says what the game holds now, where it can.
        match (c.kind, super::read_value(s, i)) {
            (Kind::Value, Some(now)) => format!("{} In the game now: {now}.", c.about).trim_start().to_owned(),
            _ => c.about.clone(),
        }
    } else if c.about.is_empty() {
        "Not set up: cheats.toml needs its address from the game.".into()
    } else {
        format!("{} Not set up yet.", c.about)
    };
    let show = match (c.kind, c.enabled) {
        (Kind::Toggle, usable) => Show::Dot { on: s.live[i].on, usable },
        (Kind::Button, true) => Show::Text("run".into(), Tone::Dim),
        (Kind::Value, true) => Show::Choice(s.live[i].value.map_or("?".into(), |v| v.to_string())),
        (_, false) => Show::Text("not set up".into(), Tone::Rgb(UNUSABLE)),
    };
    Item { label: c.name, show, id: Id::Cheat(i), about, dim: !c.enabled }
}

fn progress(m: &Menu) -> String {
    let Some(x) = &m.search else { return String::new() };
    let (done, total) = (x.progress.done.load(std::sync::atomic::Ordering::Relaxed), x.progress.total.load(std::sync::atomic::Ordering::Relaxed));
    match (done * 100).checked_div(total) {
        Some(percent) => format!("{percent}%"),
        None => "starting".into(),
    }
}

fn owner(at: u64) -> String {
    format!("mem:{at:x}")
}

/// Acts on the actions pressed (or repeated).
fn act_on(s: &mut State, act: u32) {
    s.menu.note.clear();
    collect_search(s);
    let page = s.menu.page();
    let list = items(s);
    let (_, cursor, _) = *s.menu.place(page);
    let at = cursor.min(list.len().saturating_sub(1));
    let Some(row) = list.get(at).cloned() else { return };
    if let Some(edit) = s.menu.edit.clone() {
        if act & CONFIRM != 0 {
            s.menu.edit = None;
            commit(s, &edit);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        } else if act & (LEFT | RIGHT) != 0 && !edit.hex {
            let by = if act & LEFT != 0 { -1.0 } else { 1.0 };
            let v: f64 = edit.text.parse().unwrap_or(0.0) + by;
            s.menu.edit = Some(Edit { text: Num::Float(v).to_string(), ..edit });
        }
        return;
    }
    if page == Page::Viewer && act & (UP | DOWN | PREV | NEXT) != 0 {
        let step: i64 = match act {
            a if a & UP != 0 => -8,
            a if a & DOWN != 0 => 8,
            a if a & PREV != 0 => -0x80,
            _ => 0x80,
        };
        s.menu.viewer = s.menu.viewer.wrapping_add_signed(step);
        return;
    }
    let n = list.len();
    if act & (UP | DOWN | PREV | NEXT) != 0 {
        let to = match act {
            a if a & UP != 0 => (at + n - 1) % n,
            a if a & DOWN != 0 => (at + 1) % n,
            a if a & PREV != 0 => at.saturating_sub(VISIBLE),
            _ => (at + VISIBLE).min(n - 1),
        };
        let place = s.menu.place(page);
        place.1 = to;
        if to < place.2 {
            place.2 = to;
        } else if to >= place.2 + VISIBLE {
            place.2 = to + 1 - VISIBLE;
        }
        return;
    }
    if act & BACK != 0 {
        if s.menu.stack.pop().is_none() {
            close(s);
        }
        return;
    }
    let dir = if act & LEFT != 0 { -1 } else if act & RIGHT != 0 { 1 } else { 0 };
    let confirm = act & CONFIRM != 0;
    if dir == 0 && !confirm {
        return;
    }
    do_row(s, &row, dir, confirm);
}

/// Steps `i` by `by` through `n` choices, wrapping.
fn step(i: usize, by: i32, n: usize) -> usize {
    (i as i64 + i64::from(by)).rem_euclid(n as i64) as usize
}

fn do_row(s: &mut State, row: &Item, dir: i32, confirm: bool) {
    // A row with choices moves forward on A/Enter too.
    let by = if dir != 0 { dir } else { 1 };
    match &row.id {
        Id::Go(Page::Runtimes) if confirm => {
            super::rtpage::refresh();
            s.menu.stack.push(Page::Runtimes);
        }
        Id::Go(p) if confirm => s.menu.stack.push(*p),
        Id::Runtime(id) if confirm => s.menu.note = super::rtpage::installer(Some(id)),
        Id::RuntimesAll if confirm => s.menu.note = super::rtpage::installer(None),
        Id::RuntimesRefresh if confirm => {
            super::rtpage::refresh();
            s.menu.note = "Checking the files again.".into();
        }
        Id::Live(page, index, key) => match engine::run(*page, *index, *key, dir, confirm, &mut s.menu.local) {
            engine::Done::Note(note) => s.menu.note = note,
            engine::Done::Open(p) => s.menu.stack.push(Page::Live(p)),
        },
        Id::Cheat(i) => cheat_row(s, *i, dir, confirm),
        Id::Preset(speed) => {
            let to = if (clock::speed() - speed).abs() < 1e-6 { 1.0 } else { *speed };
            clock::set_speed(to);
            s.prefs.speed = to;
            s.menu.note = format!("Game speed {}x.", prefs::format_speed(to));
        }
        Id::FindValue(w) if confirm => {
            let text = s.menu.finder(*w).text.clone();
            s.menu.edit = Some(Edit { id: row.id.clone(), text, hex: false });
        }
        Id::FindValue(w) => {
            let f = s.menu.finder(*w);
            let (lo, hi) = w.bounds();
            let n = f.typed().unwrap_or(lo).saturating_add(i64::from(dir)).clamp(lo, hi);
            f.text = n.to_string();
        }
        Id::FindSearch(w) if confirm => s.menu.note = s.menu.finder(*w).search(),
        Id::FindSet(w) if confirm => {
            let text = s.menu.finder(*w).now().map_or(String::new(), |n| n.to_string());
            s.menu.edit = Some(Edit { id: row.id.clone(), text, hex: false });
        }
        Id::FindTo(w, n) if confirm => s.menu.note = s.menu.finder(*w).set(*n),
        Id::FindAdd(w, n) if confirm => s.menu.note = s.menu.finder(*w).add(*n),
        Id::FindHour => {
            let f = s.menu.finder(What::Hour);
            s.menu.note = match f.now() {
                Some(now) => f.set((now + i64::from(by)).rem_euclid(24)),
                None => "Find the hour first.".into(),
            };
        }
        Id::FindLock(w) => s.menu.note = s.menu.finder(*w).toggle_lock(),
        Id::FindClear(w) if confirm => {
            s.menu.finder(*w).clear();
            s.menu.note = "Cleared: type the number the game shows and search.".into();
        }
        Id::Speed => {
            let now = clock::speed();
            let at = SPEEDS.iter().position(|&v| (v - now).abs() < 1e-6).unwrap_or(4);
            let to = (at as i32 + by).clamp(0, SPEEDS.len() as i32 - 1) as usize;
            clock::set_speed(SPEEDS[to]);
            s.prefs.speed = SPEEDS[to];
            s.menu.note = format!("Game speed {}x.", prefs::format_speed(SPEEDS[to]));
        }
        Id::OpenKey => s.prefs.key = step(s.prefs.key, by, KEYS.len()),
        Id::Combo => s.prefs.combo = step(s.prefs.combo, by, COMBOS.len()),
        Id::Side => s.prefs.right = !s.prefs.right,
        Id::KeepSpeed => s.prefs.keep_speed = !s.prefs.keep_speed,
        Id::Layer(key) => {
            s.menu.note = crate::settings::step_option(key, by).unwrap_or_else(|| "Not there in this run.".into());
        }
        Id::Perf => larp_gpu::overlay::perf::toggle(),
        Id::Save if confirm => s.menu.note = super::save_prefs(s),
        Id::Load if confirm => {
            let note = super::load_prefs(s);
            s.menu.note = format!("Loaded: {note}.");
        }
        Id::Reload if confirm => {
            super::read_cheats(s);
            s.menu.note = s.file_note.clone();
        }
        Id::AllOff if confirm => {
            super::all_off(s);
            engine::all_off(&mut s.menu.local);
            s.prefs.speed = 1.0;
            s.menu.note = "Everything off.".into();
        }
        Id::ScanType => {
            if s.menu.found.is_some() {
                s.menu.note = "Clear the search to change the type.".into();
            } else {
                s.menu.scan_type = step(s.menu.scan_type, by, Type::NUMBERS.len());
            }
        }
        Id::ScanValue if confirm => s.menu.edit = Some(Edit { id: Id::ScanValue, text: s.menu.scan_text.clone(), hex: false }),
        Id::ScanValue => {
            let v: f64 = s.menu.scan_text.parse().unwrap_or(0.0) + f64::from(dir);
            s.menu.scan_text = Num::Float(v).to_string();
        }
        Id::FirstScan if confirm => start_search(s, None),
        Id::NextScan if dir != 0 => s.menu.compare = step(s.menu.compare, dir, Compare::ALL.len()),
        Id::NextScan if confirm => start_search(s, Some(Compare::ALL[s.menu.compare])),
        Id::Clear if confirm => {
            s.menu.found = None;
            s.menu.note = "Search cleared.".into();
        }
        Id::Hit(n) if confirm => {
            if let Some(&(at, _)) = s.menu.found.as_ref().and_then(|f| f.hits.get(*n)) {
                s.menu.address = at;
                s.menu.stack.push(Page::Address);
            }
        }
        Id::AddressValue if confirm => {
            let now = super::read_typed(s.menu.address, s.menu.scan_ty()).map_or(String::new(), |v| v.to_string());
            s.menu.edit = Some(Edit { id: Id::AddressValue, text: now, hex: false });
        }
        Id::AddressFreeze => {
            let at = s.menu.address;
            let size = s.menu.scan_ty().size();
            if memory::frozen_list().iter().any(|f| f.owner == owner(at)) {
                memory::unfreeze(&owner(at));
                s.menu.note = format!("{at:X} unfrozen.");
            } else {
                let mut b = vec![0u8; size];
                s.menu.note = if memory::read(at, &mut b) && memory::freeze(&owner(at), at, b) {
                    format!("{at:X} frozen.")
                } else {
                    format!("{at:X} cannot be read or written.")
                };
            }
        }
        Id::AddressView if confirm => {
            s.menu.viewer = s.menu.address & !7;
            s.menu.stack.push(Page::Viewer);
        }
        Id::Unfreeze(owner) if confirm => {
            // A cheat's is switched off (its bytes written back).
            match s.file.cheats.iter().position(|c| c.id == *owner) {
                Some(i) if s.live[i].on => s.menu.note = super::act(s, i, false),
                _ => memory::unfreeze(owner),
            }
        }
        Id::UnfreezeAll if confirm => {
            for i in 0..s.live.len() {
                if s.live[i].on && matches!(s.file.cheats[i].effect, Effect::Write { freeze: true, .. }) {
                    super::act(s, i, false);
                }
            }
            memory::unfreeze_all();
            s.menu.note = "Nothing frozen.".into();
        }
        Id::ViewAt if confirm => s.menu.edit = Some(Edit { id: Id::ViewAt, text: String::new(), hex: true }),
        _ => {}
    }
}

fn cheat_row(s: &mut State, i: usize, dir: i32, confirm: bool) {
    let c = s.file.cheats[i].clone();
    if !c.enabled {
        s.menu.note = format!("{}: not set up yet (cheats.toml).", c.name);
        return;
    }
    match (c.kind, &c.effect) {
        (Kind::Toggle, _) => {
            let on = !s.live[i].on;
            s.menu.note = super::act(s, i, on);
        }
        (Kind::Button, _) if confirm => s.menu.note = super::act(s, i, true),
        (Kind::Value, Effect::Number { min, max, step, ty, .. }) => {
            let now = s.live[i].value.unwrap_or(*min);
            let next = if dir == 0 {
                now
            } else if ty.float() || matches!(step, Num::Float(_)) {
                Num::Float((now.float() + f64::from(dir) * step.float()).clamp(min.float(), max.float()))
            } else {
                let (n, st) = (match now { Num::Int(i) => i, Num::Float(f) => f as i64 }, match step { Num::Int(i) => *i, Num::Float(f) => *f as i64 });
                let lo = match min { Num::Int(i) => *i, Num::Float(f) => *f as i64 };
                let hi = match max { Num::Int(i) => *i, Num::Float(f) => *f as i64 };
                Num::Int(n.saturating_add(i64::from(dir).saturating_mul(st)).clamp(lo, hi))
            };
            s.live[i].value = Some(next);
            s.menu.note = super::act(s, i, true);
        }
        _ => {}
    }
}

/// A typed number given to its row.
fn commit(s: &mut State, edit: &Edit) {
    match edit.id {
        Id::ScanValue => s.menu.scan_text = edit.text.clone(),
        Id::FindValue(w) => s.menu.finder(w).text = edit.text.clone(),
        Id::FindSet(w) => {
            let n = number(&edit.text).map(|n| match n {
                Num::Int(i) => i,
                Num::Float(f) => f as i64,
            });
            s.menu.note = match n {
                Some(n) => s.menu.finder(w).set(n),
                None => "Not a number.".into(),
            };
        }
        Id::ViewAt => match u64::from_str_radix(edit.text.trim(), 16) {
            Ok(a) => s.menu.viewer = a & !7,
            Err(_) => s.menu.note = "Not an address (hex digits).".into(),
        },
        Id::AddressValue => {
            let (at, ty) = (s.menu.address, s.menu.scan_ty());
            let Some(bytes) = number(&edit.text).and_then(|n| ty.encode(n)) else {
                s.menu.note = format!("Not a value of {}.", ty.key());
                return;
            };
            let frozen = memory::frozen_list().iter().any(|f| f.owner == owner(at));
            let ok = if frozen { memory::freeze(&owner(at), at, bytes) } else { memory::write(at, &bytes) };
            s.menu.note = if ok { format!("Written at {at:X}.") } else { format!("{at:X} cannot be written.") };
        }
        _ => {}
    }
}

/// Text typed as a number: an integer if it has no point.
fn number(text: &str) -> Option<Num> {
    let t = text.trim();
    t.parse::<i64>().map(Num::Int).ok().or_else(|| t.parse::<f64>().ok().filter(|f| f.is_finite()).map(Num::Float))
}

fn start_search(s: &mut State, compare: Option<Compare>) {
    if s.menu.search.as_ref().is_some_and(|x| x.progress.running.load(std::sync::atomic::Ordering::Acquire)) {
        s.menu.note = "A search is running.".into();
        return;
    }
    let ty = s.menu.scan_ty();
    let Some(target) = number(&s.menu.scan_text).filter(|n| ty.encode(*n).is_some()) else {
        s.menu.note = format!("The value is not a {}.", ty.key());
        return;
    };
    let found = if compare.is_some() { s.menu.found.take() } else { None };
    s.menu.found = None;
    s.menu.search = Some(Search::start(found, ty, compare, target));
    s.menu.note = "Searching...".into();
}

/// A finished search's result, taken.
fn collect_search(s: &mut State) {
    for what in [What::Cash, What::Hour] {
        if let Some(note) = s.menu.finder(what).collect() {
            s.menu.note = note;
        }
    }
    let done = s.menu.search.as_ref().is_some_and(|x| !x.progress.running.load(std::sync::atomic::Ordering::Acquire));
    if !done {
        return;
    }
    let search = s.menu.search.take().expect("there");
    if let Some(f) = search.result.lock().unwrap_or_else(|e| e.into_inner()).take() {
        s.menu.note = format!("{} found{}.", f.hits.len(), if f.capped { " (the first 2,000,000)" } else { "" });
        s.menu.found = Some(f);
    }
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

/// Words of `text` in lines of at most `width` characters.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

/// The panel for the menu as it stands.
fn panel(s: &mut State) -> Panel {
    collect_search(s);
    let page = s.menu.page();
    let list = items(s);
    let (_, cursor, top) = *s.menu.place(page);
    let at = cursor.min(list.len().saturating_sub(1));
    let top = if at < top { at } else if at >= top + VISIBLE { at + 1 - VISIBLE } else { top };
    let mut rows = vec![
        banner_row(s),
        title_row(page),
    ];
    // As many rows as the list has, up to VISIBLE (the viewer's are its
    // bytes).
    let shown = if page == Page::Viewer { VISIBLE } else { list.len().clamp(1, VISIBLE) };
    for slot in 0..shown {
        let Some(it) = list.get(top + slot) else {
            if page == Page::Viewer && slot >= 1 {
                rows.push(hex_row(s.menu.viewer.wrapping_add(((slot - 1) * 8) as u64)));
            } else {
                rows.push(row(Band::Plain, Vec::new()));
            }
            continue;
        };
        let selected = top + slot == at;
        let label_tone = if it.dim { Tone::Rgb(UNUSABLE) } else if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(1, it.label.clone(), label_tone)];
        let editing = s.menu.edit.as_ref().filter(|e| selected && e.id == it.id);
        let right = |text: &str| COLUMNS.saturating_sub(text.chars().count() as u16 + 1);
        // A value leaves the label room: a long one is cut.
        let fit = |t: &str| {
            if t.chars().count() > MOST_VALUE { t.chars().take(MOST_VALUE - 1).collect::<String>() + "~" } else { t.to_owned() }
        };
        match (&it.show, editing) {
            (_, Some(e)) => {
                let t = format!("[{}_]", e.text);
                spans.push(span(right(&t), t, Tone::Value));
            }
            (Show::Nothing, None) => {}
            (Show::Dot { on, usable }, None) => {
                let colour = if !usable { UNUSABLE } else if *on { ON } else { OFF };
                spans.push(span(COLUMNS - 2, DOT, Tone::Rgb(colour)));
            }
            (Show::Text(t, tone), None) => {
                let t = fit(t);
                spans.push(span(right(&t), t, *tone));
            }
            (Show::Choice(t), None) => {
                let t = if selected { format!("< {} >", fit(t)) } else { fit(t) };
                spans.push(span(right(&t), t, Tone::Value));
            }
            (Show::Entry(t), None) => {
                let t = format!("[{}]", fit(t));
                spans.push(span(right(&t), t, Tone::Value));
            }
            (Show::Opens(t), None) => {
                let t = if t.is_empty() { OPENS.to_owned() } else { format!("{t} {OPENS}") };
                spans.push(span(right(&t), t, Tone::Dim));
            }
        }
        // The label stops short of the value.
        if spans.len() > 1 {
            let room = spans[1].column.saturating_sub(2) as usize;
            if spans[0].text.chars().count() > room {
                spans[0].text = spans[0].text.chars().take(room.saturating_sub(1)).collect::<String>() + "~";
            }
        }
        rows.push(row(if selected { Band::Selected } else { Band::Plain }, spans));
    }
    rows.push(row(Band::Rule, Vec::new()));
    let about = if !s.menu.note.is_empty() {
        (s.menu.note.clone(), Tone::Later)
    } else if s.menu.edit.is_some() {
        ("Type a number; Backspace erases; Enter sets; Esc cancels.".into(), Tone::Dim)
    } else {
        (list.get(at).map(|i| i.about.clone()).unwrap_or_default(), Tone::Dim)
    };
    let mut lines = wrap(&about.0, (COLUMNS - 2) as usize);
    lines.resize(2, String::new());
    for line in lines.into_iter().take(2) {
        rows.push(row(Band::Plain, vec![span(1, line, about.1)]));
    }
    rows.push(row(Band::Rule, Vec::new()));
    let count = format!("{}/{}", at + 1, list.len());
    rows.push(row(
        Band::Plain,
        vec![
            span(1, format!("v{VERSION}  {} menu  A select  B back", s.prefs.key_name()), Tone::Dim),
            span(COLUMNS.saturating_sub(count.len() as u16 + 1), count, Tone::Dim),
        ],
    ));
    Panel { columns: COLUMNS, rows }
}

/// The page's name, and on the right where the live engine is: a green
/// LIVE once it is attached to the game, the menu's story-mode mark before.
fn title_row(page: Page) -> Row {
    let (badge, tone) = match engine::state_line() {
        (_, true) => (format!("{DOT} LIVE"), Tone::Rgb(ON)),
        _ => ("story mode".to_owned(), Tone::Dim),
    };
    let title: String = page.title().chars().take(COLUMNS as usize - 14).collect();
    row(Band::Title, vec![span(1, title, Tone::Heading), span(COLUMNS - 1 - badge.chars().count() as u16, badge, tone)])
}

/// The picture at the top: the player's alone, or Chocolate's with the
/// menu's name over it.
fn banner_row(s: &State) -> Row {
    let height = overlay::image_height(COLUMNS, &s.banner);
    let spans = if s.own_banner {
        Vec::new()
    } else {
        vec![span(1, "Chocolate", Tone::Rgb(CREAM)), span(20, "MENU", Tone::Rgb(CHOCOLATE))]
    };
    row(Band::Image { image: s.banner.clone(), height }, spans)
}

/// The Mods page: what loaded, what did not, and where mods go.
fn mods_items() -> Vec<Item> {
    let mut out = Vec::new();
    for m in super::mods() {
        let (show, about) = match &m.state {
            super::ModState::Loaded => (Show::Dot { on: true, usable: true }, format!("Loaded from {}.", m.path)),
            super::ModState::Failed(code) => {
                (Show::Text(format!("error {code}"), Tone::Rgb(OFF)), format!("{} did not load (Windows error {code}): the game runs without it.", m.path))
            }
            super::ModState::LeftToHost(host) => (Show::Text("by host".into(), Tone::Dim), format!("Loaded by {host}, which loads the .asi files beside it.")),
        };
        out.push(item(m.name.clone(), show, Id::Info, about));
    }
    if out.is_empty() {
        out.push(item("No mods loaded", Show::Nothing, Id::Info, "Put .dll or .asi mods in the folder below, then start the game again."));
    }
    let folders = super::mod_folders();
    let first = folders.first().cloned().unwrap_or_else(|| r"%LOCALAPPDATA%\chocolate\mods".into());
    out.push(item("Where mods go", Show::Nothing, Id::Info, format!("{first} (read at start; LARP_NO_MODS=1 turns mods off).")));
    for f in folders.iter().skip(1) {
        out.push(item(format!("  also {f}"), Show::Nothing, Id::Info, f.clone()));
    }
    out
}

/// The Runtimes page: each runtime's state, then the installer's rows.
fn runtime_items() -> Vec<Item> {
    let Some(lines) = super::rtpage::current() else {
        return vec![item("Checking the files...", Show::Nothing, Id::Info, "Each file's SHA-256 is compared with the pinned one; the big libraries take a moment.")];
    };
    let mut out: Vec<Item> = lines
        .into_iter()
        .map(|l| {
            let tone = match l.state {
                "Installed" => Tone::Rgb(ON),
                "Version mismatch" => Tone::Rgb(OFF),
                "Unsupported" => Tone::Rgb(UNUSABLE),
                _ => Tone::Later,
            };
            let state = if l.loaded { format!("{} {DOT}", l.state) } else { l.state.to_owned() };
            let about = if l.installable { format!("{} A/Enter: install or repair it.", l.about) } else { l.about };
            let id = if l.installable { Id::Runtime(l.id) } else { Id::Info };
            Item { label: l.label.to_owned(), show: Show::Text(state, tone), id, about, dim: l.state == "Unsupported" }
        })
        .collect();
    out.push(item("Download all compatible", Show::Nothing, Id::RuntimesAll, "Opens the installer in its own window: everything this card and Chocolate can use, without the optional ones. Each file's SHA-256 is checked before it is put in place."));
    out.push(item("Check the files again", Show::Nothing, Id::RuntimesRefresh, "After the installer has run. A dot after the state means this run has the library loaded."));
    out
}

/// The Time page's game speed.
fn speed_item() -> Item {
    let about = if clock::called() {
        "How fast the game's clocks run: slow motion to fast forward. Waits stay in real time."
    } else {
        "How fast the game's clocks run. The game has not read them yet."
    };
    item("Game speed", Show::Choice(format!("{}x", prefs::format_speed(clock::speed()))), Id::Speed, about)
}

/// The Fun page's game speeds: name, speed, what it says.
const FUN_SPEEDS: [(&str, f64, &str); 4] = [
    ("Bullet time (0.25x)", 0.25, "Everything slows down. Select again for normal speed."),
    ("Super slow motion (0.1x)", 0.1, "Almost frozen. Select again for normal speed."),
    ("Fast forward (2x)", 2.0, "Everything runs twice as fast. Select again for normal speed."),
    ("Turbo world (4x)", 4.0, "Four times as fast: chaos. Select again for normal speed."),
];

/// The rows of a finder's page (Money, or Time's clock).
fn finder_items(s: &mut State, what: What) -> Vec<Item> {
    let f = s.menu.finder(what);
    let mut out = Vec::new();
    let (value_label, value_about) = match what {
        What::Cash => ("Cash the game shows", "Enter, type your cash exactly as the game shows it, Enter."),
        What::Hour => ("Hour the game shows", "Enter, type the clock's hour (0 to 23, 24-hour), Enter."),
    };
    out.push(item(value_label, Show::Entry(f.text.clone()), Id::FindValue(what), value_about));
    let places = f.places();
    if f.running() {
        out.push(item("Searching...", Show::Text(format!("{}%", f.percent()), Tone::Later), Id::Info, "The game keeps running meanwhile."));
    } else {
        match f.hits() {
            None | Some(0) => {
                let label = match what {
                    What::Cash => "Find my cash",
                    What::Hour => "Find the clock",
                };
                out.push(item(label, Show::Nothing, Id::FindSearch(what), "Searches the game's memory for the number typed above."));
            }
            Some(n) if places.is_none() => {
                out.push(item("Narrow to the new number", Show::Text(format!("{} left", finder::grouped(n as i64)), Tone::Value), Id::FindSearch(what), finder::advice(what, n)));
            }
            Some(_) => {}
        }
    }
    if let Some(places) = &places {
        let now = f.now();
        let locked = f.locked();
        match what {
            What::Cash => {
                let shown = now.map_or("?".into(), |n| format!("${}", finder::grouped(n)));
                out.push(item("Cash", Show::Entry(shown), Id::FindSet(what), format!("Found at {} place{}. Enter to type an amount.", places.len(), if places.len() == 1 { "" } else { "s" })));
                for (label, n) in [("+ $10,000", 10_000), ("+ $100,000", 100_000), ("+ $1,000,000", 1_000_000), ("+ $10,000,000", 10_000_000)] {
                    out.push(item(label, Show::Nothing, Id::FindAdd(what, n), "Added to your cash now."));
                }
                out.push(item("Max cash", Show::Nothing, Id::FindTo(what, i64::from(i32::MAX)), "$2,147,483,647: the most it holds."));
                out.push(item("Lock cash", Show::Dot { on: locked, usable: true }, Id::FindLock(what), "Spend all you like: the cash stays where it is."));
            }
            What::Hour => {
                let shown = now.map_or("?".into(), |n| format!("{n:02}:00"));
                out.push(item("Hour", Show::Choice(shown), Id::FindHour, "Left and Right turn the clock an hour."));
                for (label, n) in [("Sunrise (06:00)", 6), ("Noon (12:00)", 12), ("Sunset (19:00)", 19), ("Midnight (00:00)", 0)] {
                    out.push(item(label, Show::Nothing, Id::FindTo(what, n), ""));
                }
                out.push(item("Freeze time", Show::Dot { on: locked, usable: true }, Id::FindLock(what), "The clock stays at this hour."));
            }
        }
    }
    if f.found.is_some() && !f.running() {
        out.push(item("Start over", Show::Nothing, Id::FindClear(what), "Forgets what was found (each game start needs a new search)."));
    }
    out
}

/// A row of the viewer: the address, eight bytes, and them as text.
fn hex_row(at: u64) -> Row {
    let mut b = [0u8; 8];
    if !memory::read(at, &mut b) {
        return row(Band::Plain, vec![span(1, format!("{at:012X}"), Tone::Dim), span(14, "?? ?? ?? ?? ?? ?? ?? ??", Tone::Dim)]);
    }
    let hex: Vec<String> = b.iter().map(|x| format!("{x:02X}")).collect();
    let text: String = b.iter().map(|&x| if (0x20..0x7F).contains(&x) { x as char } else { '.' }).collect();
    row(Band::Plain, vec![span(1, format!("{at:012X}"), Tone::Dim), span(14, hex.join(" "), Tone::Value), span(38, text, Tone::Text)])
}

/// Shows the panel, unless it is the one shown.
fn draw(s: &mut State) {
    let p = panel(s);
    if s.menu.drawn.as_ref().is_some_and(|(d, _)| *d == p) {
        if let Some((_, at)) = s.menu.drawn.as_mut() {
            *at = Instant::now();
        }
        return;
    }
    overlay::show_at_side(p.clone(), s.prefs.right);
    s.menu.drawn = Some((p, Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> State {
        let mut s = State::new();
        s.file = cheats::parse(cheats::TEMPLATE).unwrap();
        s.live = vec![super::super::Live::default(); s.file.cheats.len()];
        s
    }

    fn texts(p: &Panel) -> Vec<String> {
        p.rows.iter().map(|r| r.spans.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("|")).collect()
    }

    #[test]
    fn main_page_lists_the_pages() {
        let mut s = test_state();
        let p = panel(&mut s);
        let t = texts(&p);
        assert_eq!(t[0], "Chocolate|MENU");
        // Chocolate's banner, with the name over it.
        assert!(matches!(&p.rows[0].band, Band::Image { image, .. } if image.width == 552));
        assert!(t[1].starts_with("Main menu"));
        for name in ["Player & powers", "Money & cash", "Vehicles", "Weapons", "World, time & weather", "Teleport", "Character swap", "Clothing", "Game speed & clock", "Custom cheats", "Mods", "Runtimes", "Memory tools", "Settings"] {
            assert!(t.iter().any(|r| r.starts_with(name)), "{name}: {t:?}");
        }
        assert!(!t.iter().any(|r| r.starts_with("Other")), "no misc entries, no page");
        assert!(t.last().unwrap().ends_with("1/14"), "{t:?}");
        assert_eq!(items(&mut s).len(), VISIBLE, "the main page is shown whole");
        assert!(t[1].ends_with("story mode"), "no engine in a test: {t:?}");
        // The cheat file's pages are one page down.
        s.menu.stack.push(Page::Custom);
        let t = texts(&panel(&mut s));
        for name in ["Cash finder", "Player", "Clothing", "Character", "Teleport", "Vehicles", "World & weather", "Weapons", "Fun & glitches"] {
            assert!(t.iter().any(|r| r.starts_with(name)), "{name}: {t:?}");
        }
        // Every span fits the panel.
        for r in &p.rows {
            for sp in &r.spans {
                assert!(sp.column as usize + sp.text.chars().count() <= COLUMNS as usize, "{sp:?}");
            }
        }
    }

    #[test]
    fn moving_opening_and_going_back() {
        let mut s = test_state();
        s.menu.open = true;
        act_on(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Live(Live::Player));
        // Not started in a test: the page says so, and a press does nothing.
        let t = texts(&panel(&mut s));
        assert!(t[2].starts_with("Live engine|"), "{t:?}");
        act_on(&mut s, CONFIRM);
        assert!(s.menu.note.is_empty());
        act_on(&mut s, BACK);
        s.menu.stack = vec![Page::Custom];
        act_on(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Money);
        act_on(&mut s, BACK);
        act_on(&mut s, DOWN);
        act_on(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Cheats(cheats::Page::Player));
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.starts_with("God mode|") && r.ends_with(DOT)), "{t:?}");
        // A placeholder says so and does nothing.
        act_on(&mut s, CONFIRM);
        assert!(s.menu.note.contains("not set up"));
        act_on(&mut s, UP);
        let (_, cursor, _) = *s.menu.place(Page::Cheats(cheats::Page::Player));
        assert_eq!(cursor, 8, "wrapped to the last");
        act_on(&mut s, BACK);
        assert_eq!(s.menu.page(), Page::Custom);
        act_on(&mut s, BACK);
        assert_eq!(s.menu.page(), Page::Main);
        act_on(&mut s, BACK);
        assert!(!s.menu.open);
    }

    #[test]
    fn world_page_sets_game_speed_and_settings_change() {
        let mut s = test_state();
        s.menu.stack.push(Page::Time);
        let t = texts(&panel(&mut s));
        assert!(t[2].starts_with("Game speed|"), "{t:?}");
        s.menu.stack = vec![Page::Settings];
        act_on(&mut s, RIGHT);
        assert_eq!(s.prefs.key_name(), "F12");
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.starts_with("Save menu settings|unsaved")), "{t:?}");
        act_on(&mut s, LEFT);
        assert_eq!(s.prefs.key_name(), "F11");
    }

    #[test]
    fn values_and_labels_do_not_overlap() {
        let mut s = test_state();
        s.file.cheats[0].name = "A very long name of a cheat that goes on and on".into();
        s.menu.stack.push(Page::Cheats(cheats::Page::Player));
        for page in [Page::Main, Page::Runtimes, Page::Custom, Page::Live(Live::Player), Page::Live(Live::Engine), Page::Money, Page::Time, Page::Mods, Page::Cheats(cheats::Page::Clothing), Page::Cheats(cheats::Page::Fun), Page::Cheats(cheats::Page::Player), Page::Settings, Page::Memory, Page::Frozen, Page::Viewer] {
            s.menu.stack = vec![page];
            let p = panel(&mut s);
            for r in &p.rows {
                let mut end = 0;
                for sp in &r.spans {
                    if matches!(r.band, Band::Head | Band::Image { .. }) {
                        continue;
                    }
                    assert!(sp.column as usize >= end, "{page:?}: {:?} overlaps", r.spans);
                    end = sp.column as usize + sp.text.chars().count();
                    assert!(end <= COLUMNS as usize, "{page:?}: {sp:?}");
                }
            }
        }
    }

    #[test]
    fn money_and_time_pages_find_before_they_set() {
        let mut s = test_state();
        s.menu.stack = vec![Page::Money];
        let t = texts(&panel(&mut s));
        assert!(t[2].starts_with("Cash the game shows|"), "{t:?}");
        assert!(t[3].starts_with("Find my cash"), "{t:?}");
        assert!(!t.iter().any(|r| r.starts_with("Max cash")), "nothing to set before it is found");
        // Found at two places: the setting rows appear.
        s.menu.cash.found = Some(Found { ty: Some(Type::I32), hits: vec![(0x1000, Num::Int(5)), (0x2000, Num::Int(5))], capped: false, scans: 2 });
        let t = texts(&panel(&mut s));
        for name in ["Cash|", "+ $1,000,000", "Max cash", "Lock cash|", "Start over"] {
            assert!(t.iter().any(|r| r.starts_with(name)), "{name}: {t:?}");
        }
        // Too many places: narrow first.
        s.menu.cash.found = Some(Found { ty: Some(Type::I32), hits: vec![(0x1000, Num::Int(5)); 40], capped: false, scans: 1 });
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.starts_with("Narrow to the new number|40 left")), "{t:?}");
        // Fun page: a game speed is on, then off again.
        let _rate = clock::TEST_RATE.lock().unwrap_or_else(|e| e.into_inner());
        s.menu.stack = vec![Page::Cheats(cheats::Page::Fun)];
        act_on(&mut s, CONFIRM);
        assert_eq!(clock::speed(), 0.25);
        act_on(&mut s, CONFIRM);
        assert_eq!(clock::speed(), 1.0);
    }

    #[test]
    fn mods_page_lists_what_loaded_and_where_mods_go() {
        let mut s = test_state();
        s.menu.stack = vec![Page::Mods];
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.starts_with("Where mods go")), "{t:?}");
        super::super::note_mod_folders(vec![r"C:\Users\me\AppData\Local\chocolate\mods".into(), r"C:\Games\mods".into()]);
        super::super::note_mod("WorldSmith", r"C:\Games\mods\WorldSmith.asi", super::super::ModState::Loaded);
        super::super::note_mod("Broken", r"C:\Games\mods\Broken.dll", super::super::ModState::Failed(193));
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.starts_with("WorldSmith|")), "{t:?}");
        assert!(t.iter().any(|r| r.starts_with("Broken|error 193")), "{t:?}");
        assert!(t.iter().any(|r| r.starts_with(r"  also C:\Games\mods")), "{t:?}");
    }

    #[test]
    fn typing_a_number() {
        let mut s = test_state();
        s.menu.stack.push(Page::Memory);
        act_on(&mut s, DOWN);
        act_on(&mut s, CONFIRM);
        assert!(s.menu.edit.is_some());
        // Backspace three times, then "4", "2", "." and "5".
        assert!(type_keys(&mut s, &[0x08, 0x08, 0x08, 0x34, 0x62, 0xBE, 0x35]));
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.ends_with("[42.5_]")), "{t:?}");
        act_on(&mut s, CONFIRM);
        assert_eq!(s.menu.scan_text, "42.5");
        assert_eq!(number("42.5"), Some(Num::Float(42.5)));
        assert_eq!(number("-7"), Some(Num::Int(-7)));
        assert_eq!(number("x"), None);
    }

    #[test]
    fn a_search_from_the_menu() {
        // The value is put somewhere the whole-process search finds it.
        let haystack = [0x5EED_5EEDu32 ^ 0x1357_9BDF; 16];
        let mut s = test_state();
        s.menu.scan_type = 4; // u32
        s.menu.scan_text = (0x5EED_5EEDu32 ^ 0x1357_9BDF).to_string();
        start_search(&mut s, None);
        let x = s.menu.search.as_ref().unwrap();
        for _ in 0..2000 {
            if !x.progress.running.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        collect_search(&mut s);
        let f = s.menu.found.as_ref().expect("done");
        let start = haystack.as_ptr() as u64;
        let ours = f.hits.iter().filter(|(a, _)| (start..start + 64).contains(a)).count();
        assert_eq!(ours, 16);
    }

    /// The pictures of the docs (`docs/images/chocolate-menu/`): each page
    /// drawn by the overlay's own code into `<name>.rgb` (and its size in
    /// `<name>.txt`) in the folder `CHOCOLATE_MENU_PREVIEW` names, which
    /// `tools/menu-preview/compose.py` puts on a background. Some of the
    /// template's placeholders are shown as set up and on, to show what a
    /// filled-in file looks like; nothing is written to memory.
    #[test]
    #[ignore = "makes the docs' pictures: CHOCOLATE_MENU_PREVIEW=<folder>"]
    fn previews() {
        let Ok(dir) = std::env::var("CHOCOLATE_MENU_PREVIEW") else { return };
        let _rate = clock::TEST_RATE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::path::PathBuf::from(dir);
        let settings = dir.join("settings-preview");
        std::fs::create_dir_all(&settings).unwrap();
        crate::settings::load(settings.join("settings.ini"));
        let mut s = test_state();
        let set_up = ["player.god_mode", "player.never_wanted", "player.wanted_level", "player.super_jump", "player.fast_run",
            "player.no_ragdoll", "player.refill_health", "player.story_cash", "vehicle.god_mode", "vehicle.repair", "vehicle.boost",
            "world.hour", "world.freeze_clock", "weapons.infinite_ammo", "weapons.no_reload"];
        let on = ["player.god_mode", "player.never_wanted", "player.super_jump", "vehicle.god_mode", "world.freeze_clock", "weapons.infinite_ammo"];
        let values = [("player.wanted_level", 0i64), ("player.story_cash", 250_000), ("world.hour", 21)];
        for (i, c) in s.file.cheats.iter_mut().enumerate() {
            if set_up.contains(&c.id.as_str()) {
                c.enabled = true;
            }
            s.live[i].on = on.contains(&c.id.as_str());
            if let Some((_, v)) = values.iter().find(|(id, _)| *id == c.id) {
                s.live[i].value = Some(Num::Int(*v));
            }
        }
        let shots: [(&str, Page, usize, &str); 8] = [
            ("main", Page::Main, 0, ""),
            ("player", Page::Cheats(cheats::Page::Player), 4, ""),
            ("vehicle", Page::Cheats(cheats::Page::Vehicle), 1, "Repair vehicle: done."),
            ("world-time", Page::Time, 0, "Game speed 0.5x."),
            ("weapons", Page::Cheats(cheats::Page::Weapons), 0, ""),
            ("settings", Page::Settings, 3, ""),
            ("memory", Page::Memory, 3, ""),
            ("placeholders", Page::Cheats(cheats::Page::Player), 0, ""),
        ];
        for (name, page, cursor, note) in shots {
            if name == "placeholders" {
                s = test_state();
            }
            if name == "world-time" {
                clock::set_speed(0.5);
            }
            if name == "memory" {
                s.menu.found = Some(Found { ty: Some(Type::I32), hits: vec![(0x1000, Num::Int(100)); 37], capped: false, scans: 2 });
                s.menu.compare = 4;
            }
            s.menu.stack = if page == Page::Main { Vec::new() } else { vec![page] };
            s.menu.place(page).1 = cursor;
            s.menu.note = note.into();
            let p = panel(&mut s);
            let (w, h, pixels) = overlay::preview(&p, 1.0);
            let bytes: Vec<u8> = pixels.iter().flatten().copied().collect();
            std::fs::write(dir.join(format!("{name}.rgb")), bytes).unwrap();
            std::fs::write(dir.join(format!("{name}.txt")), format!("{w} {h}")).unwrap();
            clock::set_speed(1.0);
        }
    }

    #[test]
    fn opens_and_closes_with_its_key_and_combo() {
        *state() = Some(test_state());
        let pad = |b: u32| Pad { buttons: b, ..Pad::default() };
        let t = input(&[0x7A], &[], true);
        assert!(t.all && t.key == 0x7A);
        assert!(state().as_ref().unwrap().menu.open);
        // Held: no second toggle; let go, then the arrows are the menu's.
        assert!(input(&[0x7A], &[], true).all);
        assert!(input(&[0x28], &[], true).all);
        assert!(input(&[], &[], false).all);
        let t = input(&[0x7A], &[], true);
        assert!(t.all, "swallowed until let go");
        assert!(!state().as_ref().unwrap().menu.open);
        assert!(input(&[0x7A], &[], true).all);
        assert!(!input(&[], &[], false).all);
        // RB + Left on a pad.
        assert!(!input(&[], &[pad(prefs::pad::RB)], true).all);
        assert!(input(&[], &[pad(prefs::pad::RB | prefs::pad::LEFT)], true).all);
        assert!(state().as_ref().unwrap().menu.open);
        *state() = None;
    }
}
