//! Chocolate Menu's pages, its input and its panel.
//!
//! Driven by the keyboard (arrows or the number pad's 8 2 4 6, Enter or
//! the pad's 5, Escape or Backspace, Page Up and Page Down, Tab) or a pad
//! (d-pad or left stick, A, B, LB and RB, Y). Up and Down move, Left and
//! Right change the value of a row, A or Enter selects, Tab or Y marks a
//! favorite, B or Escape goes back a page and closes the menu from its
//! first.

use std::time::{Duration, Instant};

use larp_gpu::overlay::{self, Tone, side};

use super::actions::{Actions, Facts, Mark, Outcome, Session};
use super::engine::{self, Field, Live, World};
use super::pads::{self, Chord, Held};
use super::prefs::{self, BUTTONS, Fav, KEYS, SPEEDS};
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
const FAVORITE: u32 = 0x100;
const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;

const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(80);
/// While open, the panel is made anew this often (values read from the
/// game, an action's answer) when it changed.
const REFRESH: Duration = Duration::from_millis(250);
/// How long the game's state read for the abilities is used.
const POWER_FACTS: Duration = Duration::from_millis(50);
/// The game is looked at this often while only watched (playing as
/// another character, a body the menu changed); an action just sent is
/// looked for at every poll of the input for a moment
/// (`Actions::brisk`), so that it settles at the game's next tick, not at
/// the next tenth of a second.
const POLL: Duration = Duration::from_millis(100);

/// The most rows of a page in view: the list scrolls past that.
const VISIBLE: usize = 18;
/// Rows kept in view past the cursor while the list scrolls.
const AHEAD: usize = 2;
/// The most typed into a row.
const MOST_TYPED: usize = 24;

/// The header's name and the footer's words.
const TITLE: &str = "CHOCOLATE";
const FOOTER: &str = "OFFLINE \u{2022} STORY MODE";
const GOLD: [u8; 3] = [244, 196, 128];
const ON: [u8; 3] = [98, 214, 120];
const OFF: [u8; 3] = [226, 88, 80];
const AMBER: [u8; 3] = [236, 176, 96];
const UNUSABLE: [u8; 3] = [132, 116, 102];
/// A value at a row's right, and the line of help under the list.
const VALUE: [u8; 3] = [255, 232, 196];
const HELP: [u8; 3] = [176, 158, 140];
/// In the tests' lines: an on/off dot, a row that opens a page.
#[cfg(test)]
const DOT: &str = "\u{25CF}";
#[cfg(test)]
const OPENS: &str = "\u{25B8}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    /// The first page: the one-press actions and the pages.
    Main,
    /// A page over the game.
    Live(Live),
    Mods,
    Runtimes,
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Main => "Main Menu",
            Page::Live(l) => l.title(),
            Page::Mods => "Mods",
            Page::Runtimes => "Runtimes",
            Page::Settings => "Settings",
        }
    }
}

/// What a row does.
#[derive(Debug, Clone, PartialEq)]
enum Id {
    Go(Page),
    /// A row of a page over the game: the page, its place and its key.
    Live(Live, usize, u64),
    Speed,
    OpenKey,
    Shortcut,
    /// One of the shortcut's two buttons: the first, or the second.
    Button(bool),
    Side,
    KeepSpeed,
    /// One of the layer's options, by its key in the settings file.
    Layer(&'static str),
    Perf,
    /// The Runtimes page: one runtime (repair it), all, hash again.
    Runtime(&'static str),
    RuntimesAll,
    RuntimesRefresh,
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
    Opens(String, side::Icon),
}

#[derive(Debug, Clone)]
struct Item {
    label: String,
    show: Show,
    id: Id,
    about: String,
    dim: bool,
    /// What Tab or Y marks as a favorite.
    fav: Option<Fav>,
}

fn item(label: impl Into<String>, show: Show, id: Id, about: impl Into<String>) -> Item {
    Item { label: label.into(), show, id, about: about.into(), dim: false, fav: None }
}

/// A value being typed: for which field, and the text.
#[derive(Debug, Clone, PartialEq)]
struct Edit {
    field: Field,
    text: String,
}

pub(super) struct Menu {
    open: bool,
    /// The pages opened, the first page below them.
    stack: Vec<Page>,
    /// Per page: the row the cursor is on and the first row shown.
    places: Vec<(Page, usize, usize)>,
    held: u32,
    keys_held: Vec<u8>,
    /// The opening key was held at the last poll.
    key_held: bool,
    /// The pad shortcut, per host slot.
    chords: [Chord; PADS],
    /// A pad held the shortcut at the last poll.
    chord_held: bool,
    /// When the shortcut last opened or closed the menu.
    chord_at: Option<Instant>,
    /// Closed in this poll: what is held is to be kept from the title.
    closing: bool,
    /// Per host slot, what was held when the menu closed and still is.
    after: [Held; PADS],
    /// The keys held when the menu closed and since.
    keys_after: Vec<u8>,
    /// The device used last, for the names of the buttons.
    prompts: Prompts,
    /// The pad used last was a PlayStation one.
    playstation: bool,
    repeat: Option<(u32, Instant)>,
    /// What the last press, or the game's answer to it, came to.
    note: Option<Outcome>,
    edit: Option<Edit>,
    drawn: Option<(side::Menu, Instant)>,
    /// What the stepping rows of the pages over the game are at.
    local: engine::Local,
    /// The actions awaiting the game's answer.
    actions: Actions,
    polled: Option<Instant>,
    /// When the game was last asked, with the menu open, to read what the
    /// pages show ([`engine::PROBE`]).
    probed: Option<Instant>,
    /// The row pressed last whose action awaits the game's answer: it
    /// shows so at once, until the answer comes.
    pressed: Option<(Live, u64)>,
    /// The game's state as the abilities last read it, and when.
    power_facts: Option<(Instant, super::actions::Facts)>,
    /// The game: the engine's, or a test's.
    world: Box<dyn World + Send>,
    /// The outcome logged last, and how many have been.
    logged: Option<Logged>,
    logs: u64,
}

/// One outcome as it is logged (`play.log`): the action, the footer's
/// word for what came of it, and the menu's line saying why.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Logged {
    pub action: String,
    pub outcome: Mark,
    pub reason: String,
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
            chords: [Chord::default(); PADS],
            chord_held: false,
            chord_at: None,
            closing: false,
            after: [Held::default(); PADS],
            keys_after: Vec::new(),
            prompts: Prompts::Keyboard,
            playstation: false,
            repeat: None,
            note: None,
            edit: None,
            drawn: None,
            local: engine::Local::default(),
            actions: Actions::default(),
            polled: None,
            probed: None,
            pressed: None,
            power_facts: None,
            world: Box::new(engine::Real::default()),
            logged: None,
            logs: 0,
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

    fn say(&mut self, action: &str, mark: Mark, text: impl Into<String>) {
        let text = text.into();
        if text.is_empty() {
            self.note = None;
        } else {
            self.tell(action, Outcome { mark, text });
        }
    }

    /// Shows what `action` came to, and logs it: once for each outcome,
    /// whatever it is.
    fn tell(&mut self, action: &str, o: Outcome) {
        let logged = Logged {
            action: action.to_owned(),
            outcome: o.mark,
            reason: o.text.clone(),
        };
        println!(
            "menu           {} {}: {}",
            logged.outcome.word(),
            logged.action,
            logged.reason
        );
        self.logs += 1;
        self.logged = Some(logged);
        self.note = Some(o);
    }
}

pub use super::pads::Pad;

/// The host's pad slots.
pub const PADS: usize = 4;

/// The device whose names the menu shows for its buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Prompts {
    #[default]
    Keyboard,
    Xbox,
    PlayStation,
}

/// What the title is not to get from a poll, besides what was taken out
/// of the pads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Taken {
    /// Nothing at all: pads at rest, no keys, no mouse.
    pub all: bool,
    /// The key that opens the menu, never given to the title.
    pub key: u8,
    /// Keys held since the menu closed: not the title's until let go.
    pub keys: Vec<u8>,
}

/// The menu's share of a poll of the input: the virtual keys held, the
/// pads by host slot, and the device used last. The pads are left as the
/// title is to see them: at rest while the menu is open, without the
/// shortcut's two buttons when it was pressed, without what has been held
/// since the menu closed.
pub fn input(keys: &[u8], pads: &mut [Option<Pad>; PADS], prompts: Prompts) -> Taken {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return Taken::default() };
    let taken = poll(s, keys, pads, prompts, Instant::now());
    OPEN.store(s.menu.open, std::sync::atomic::Ordering::Relaxed);
    taken
}

/// The menu is open (and has the input). For readers on other threads
/// (the touchpad's, the map's): no lock is taken.
pub fn is_open() -> bool {
    OPEN.load(std::sync::atomic::Ordering::Relaxed)
}

static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn poll(s: &mut State, keys: &[u8], pads: &mut [Option<Pad>; PADS], prompts: Prompts, now: Instant) -> Taken {
    let key = s.prefs.virtual_key();
    let mut taken = Taken { all: false, key, keys: Vec::new() };
    let key_now = keys.contains(&key);
    // The shortcut, on each pad: its two buttons are neither the title's
    // nor the menu's when pressed together.
    let pair = s.prefs.pair();
    let mut fired = false;
    for (slot, pad) in pads.iter_mut().enumerate() {
        match pad {
            Some(pad) => {
                let (buttons, now_fired) = s.menu.chords[slot].step(pair, pad.buttons, now);
                pad.buttons = buttons;
                fired |= now_fired;
            }
            // Gone: a pad that comes back starts anew.
            None => (s.menu.chords[slot], s.menu.after[slot]) = (Chord::default(), Held::default()),
        }
    }
    // Once for a pad listed twice, and not again while it is held.
    let chord = fired && !s.menu.chord_held && s.menu.chord_at.is_none_or(|at| now.duration_since(at) >= pads::AGAIN);
    s.menu.chord_held = s.menu.chords.iter().any(Chord::fired);
    if chord {
        s.menu.chord_at = Some(now);
    }
    let toggled = (key_now && !s.menu.key_held) || chord;
    s.menu.key_held = key_now;
    let seen: Vec<Pad> = pads.iter().flatten().copied().collect();
    let held = held(keys, &seen, s.menu.edit.is_some());
    let typed: Vec<u8> = keys.iter().copied().filter(|k| !s.menu.keys_held.contains(k)).collect();
    s.menu.keys_held = keys.to_vec();
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if prompts != s.menu.prompts {
        s.menu.prompts = prompts;
        s.menu.drawn = None;
        if prompts != Prompts::Keyboard {
            s.menu.playstation = prompts == Prompts::PlayStation;
        }
    }
    // An action's answer is looked for whether the menu shows or not, so
    // that one sent just before it closed is known when it opens again.
    let mut changed = false;
    let due = s.menu.actions.brisk(now)
        || s.menu
            .polled
            .is_none_or(|at| now.saturating_duration_since(at) >= POLL);
    if s.menu.actions.watching() && due {
        s.menu.polled = Some(now);
        changed = answers(s, now);
    }
    if toggled && s.menu.open {
        close(s);
    } else if toggled {
        s.menu.open = true;
        s.menu.repeat = None;
        s.menu.drawn = None;
        // The engine starts with the menu's first opening: a run with
        // the menu shut is a run without it.
        #[cfg(not(test))]
        engine::start(s.dir.as_deref());
        engine::menu_open(true);
        draw(s);
    } else if s.menu.open {
        let act = pressed | repeated(&mut s.menu.repeat, pressed, held, now);
        if s.menu.edit.is_some() && !typed.is_empty() {
            changed |= type_keys(s, &typed);
        }
        if act != 0 {
            act_on(s, act);
            changed = true;
        }
        if s.menu.open
            && s.menu
                .probed
                .is_none_or(|at| now.saturating_duration_since(at) >= engine::PROBE)
        {
            probe(s, now);
        }
        if s.menu.open {
            let due = s.menu.drawn.as_ref().is_none_or(|(_, at)| now.duration_since(*at) >= REFRESH);
            if changed || due {
                draw(s);
            }
        }
    }
    if std::mem::take(&mut s.menu.closing) {
        // Closed in this poll: what is held now stays at rest for the
        // title, each control until it is let go.
        for (slot, pad) in pads.iter().enumerate() {
            s.menu.after[slot] = pad.as_ref().map(Held::of).unwrap_or_default();
        }
        s.menu.keys_after = keys.to_vec();
    }
    if s.menu.open {
        // The title's pads are there, and at rest.
        for pad in pads.iter_mut().flatten() {
            *pad = Pad::default();
        }
        // The engine's own reads of the pad see it at rest too: the
        // menu's buttons are not its Car Jump or Horn Boost.
        s.menu.world.pad(&Pad::default());
        taken.all = true;
        return taken;
    }
    for (slot, pad) in pads.iter_mut().enumerate() {
        if let Some(pad) = pad {
            s.menu.after[slot].apply(pad);
        }
    }
    // The engine reads the pad as the title gets it (RB for Car Jump, L3
    // for Horn Boost, the stick and A for Fast Run, an animal's moves).
    let merged = Pad::merged(pads);
    s.menu.world.pad(&merged);
    s.menu.keys_after.retain(|k| keys.contains(k));
    taken.keys = s.menu.keys_after.clone();
    // The abilities of the pack played as: their keys are theirs, not the
    // game's, and are read here with the menu closed.
    if s.menu.local.packs.powers.pack().is_some() {
        let facts = match &s.menu.power_facts {
            Some((at, f)) if now.duration_since(*at) < POWER_FACTS => f.clone(),
            _ => {
                let f = s.menu.world.facts();
                s.menu.power_facts = Some((now, f.clone()));
                f
            }
        };
        let buttons = merged.buttons;
        let mine = s.menu.local.packs.powers.keys();
        let held: Vec<u8> = keys.iter().copied().filter(|k| mine.contains(k) && !taken.keys.contains(k)).collect();
        if let Some(text) = s.menu.local.packs.powers.step(&held, buttons, &facts, now, s.menu.world.as_mut()) {
            // An ability sets engine flags: nothing is read back.
            s.menu.tell(
                "Pack ability",
                Outcome {
                    mark: Mark::Sent,
                    text,
                },
            );
        }
        taken.keys.extend(mine);
    }
    taken
}

/// The packs folder, told at the start: listed at once, so that the
/// menu's first opening shows what is there.
pub(super) fn packs_folder(s: &mut State, dir: Option<std::path::PathBuf>) {
    s.menu.local.packs.dir = dir;
    s.menu.local.packs.list();
}

/// How many packs the folder holds, and how many of them read.
pub(super) fn packs_found(s: &State) -> (usize, usize) {
    let found = &s.menu.local.packs.found;
    (found.len(), found.iter().filter(|f| f.pack.is_ok()).count())
}

/// The mark and words for a step of a layer option: sent when the file
/// was written (the write itself is not read back), unavailable when it
/// was refused.
fn layer_said(stepped: Result<String, String>) -> (Mark, String) {
    match stepped {
        Ok(said) => (Mark::Sent, said),
        Err(why) => (Mark::Unavailable, why),
    }
}

/// With the menu open, the game is asked to read anew what the pages show
/// (the outfit worn, the wanted state, the cash: one command, which reads
/// the cash too), in a session that is ready. Closed, nothing is asked
/// but what an action under way needs.
fn probe(s: &mut State, now: Instant) {
    s.menu.probed = Some(now);
    if s.menu.world.facts().session == Session::Ready {
        s.menu
            .world
            .send(m0_trainer_engine::MainThreadCmd::ProbeRefreshDiag {
                check_weapon_hash: 0,
            });
    }
}

/// The game's answers to the actions under way, taken; true if there
/// was one.
fn answers(s: &mut State, now: Instant) -> bool {
    let done = s.menu.actions.poll(s.menu.world.as_mut(), now);
    if !s.menu.actions.working() {
        s.menu.pressed = None;
    }
    let any = !done.is_empty();
    for (action, o) in done {
        s.menu.tell(&action, o);
    }
    any
}

/// The actions held on the keyboard and the pads. While a value is typed
/// the keys that type it are not actions (the number pad's digits,
/// Backspace).
fn held(keys: &[u8], pads: &[Pad], typing: bool) -> u32 {
    use prefs::pad;
    // Arrows, Enter, Escape, Page Up, Page Down, Tab.
    const KEYS: [(u8, u32); 9] =
        [(0x26, UP), (0x28, DOWN), (0x25, LEFT), (0x27, RIGHT), (0x0D, CONFIRM), (0x1B, BACK), (0x21, PREV), (0x22, NEXT), (0x09, FAVORITE)];
    // The number pad's 8 2 4 6, 5 and 0; Backspace.
    const MORE: [(u8, u32); 7] = [(0x68, UP), (0x62, DOWN), (0x64, LEFT), (0x66, RIGHT), (0x65, CONFIRM), (0x60, BACK), (0x08, BACK)];
    const BUTTONS: [(u32, u32); 9] = [
        (pad::UP, UP),
        (pad::DOWN, DOWN),
        (pad::LEFT, LEFT),
        (pad::RIGHT, RIGHT),
        (pad::A, CONFIRM),
        (pad::B, BACK),
        (pad::LB, PREV),
        (pad::RB, NEXT),
        (pad::Y, FAVORITE),
    ];
    let of = |table: &[(u8, u32)]| table.iter().filter(|(vk, _)| keys.contains(vk)).fold(0, |all, (_, a)| all | a);
    let mut held = of(&KEYS);
    if !typing {
        held |= of(&MORE);
    }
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

/// Hold-to-scroll: a direction held moves again after [`REPEAT_AFTER`],
/// then every [`REPEAT_EVERY`], until it is let go. What repeats at `now`.
fn repeated(repeat: &mut Option<(u32, Instant)>, pressed: u32, held: u32, now: Instant) -> u32 {
    match *repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            *repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
            0
        }
        Some((d, _)) if held & d == 0 => {
            *repeat = None;
            0
        }
        Some((d, at)) if now >= at => {
            *repeat = Some((d, now + REPEAT_EVERY));
            d
        }
        _ => 0,
    }
}

/// Keys typed into the value being edited; true if it changed.
fn type_keys(s: &mut State, typed: &[u8]) -> bool {
    let Some(edit) = s.menu.edit.as_mut() else { return false };
    let text = edit.field != Field::Amount;
    let mut changed = false;
    for &vk in typed {
        let c = match vk {
            0x30..=0x39 => Some((b'0' + vk - 0x30) as char),
            0x60..=0x69 => Some((b'0' + vk - 0x60) as char),
            0x41..=0x5A if text => Some((b'a' + vk - 0x41) as char),
            0x20 if text => Some(' '),
            0xBD | 0x6D if text => Some('-'),
            0x08 => {
                edit.text.pop();
                changed = true;
                None
            }
            _ => None,
        };
        if let Some(c) = c
            && edit.text.len() < MOST_TYPED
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
    s.menu.closing = true;
    s.menu.drawn = None;
    engine::menu_open(false);
    overlay::hide_side();
    keep(s);
}

/// The menu's settings and favorites written, if they changed.
fn keep(s: &mut State) {
    if s.prefs != s.saved && s.dir.is_some() {
        let said = super::save_prefs(s);
        if s.prefs != s.saved {
            println!("menu           {said}");
        }
    }
}

/// The rows of a page over the game.
fn live_items(s: &State, f: &Facts, page: Live) -> Vec<Item> {
    let usable = f.session == Session::Ready;
    let pressed = s.menu.pressed.filter(|_| s.menu.actions.working());
    let view = engine::View {
        g: &*s.menu.world,
        f,
        l: &s.menu.local,
        p: &s.prefs,
        a: &s.menu.actions,
    };
    engine::entries(page, &view)
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            let show = match e.show {
                engine::Shown::Button => Show::Nothing,
                engine::Shown::Toggle(on) => Show::Dot { on, usable },
                engine::Shown::Choice(t) => Show::Choice(t),
                engine::Shown::Typed(t) => Show::Entry(t),
                engine::Shown::Opens(to, t) => Show::Opens(t, icon(to)),
                engine::Shown::Info(t) if t == "*" => Show::Text(t, Tone::Rgb(GOLD)),
                engine::Shown::Info(t) => Show::Text(t, Tone::Value),
            };
            // The row pressed shows at once that it was taken.
            let show = if pressed == Some((page, e.key)) {
                Show::Text(Mark::Working.word().into(), Tone::Rgb(GOLD))
            } else {
                show
            };
            Item {
                fav: e.fav,
                ..item(e.label, show, Id::Live(page, i, e.key), e.about)
            }
        })
        .collect()
}

/// The rows of the page shown, as the state stands.
fn items(s: &State, f: &Facts) -> Vec<Item> {
    match s.menu.page() {
        Page::Main => {
            let mut out = live_items(s, f, Live::Home);
            out.push(item("Settings", Show::Opens(String::new(), side::Icon::Settings), Id::Go(Page::Settings), "Keys, the side the menu is on, frame-rate cap, game speed, mods, runtimes, engine status."));
            out
        }
        Page::Live(l) => {
            let mut out = live_items(s, f, l);
            if l == Live::World {
                out.push(speed_item());
            }
            out
        }
        Page::Mods => mods_items(),
        Page::Runtimes => runtime_items(),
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
            let loaded = super::mods().iter().filter(|m| m.state == super::ModState::Loaded).count();
            vec![
                item("Open Key", Show::Choice(p.key_name().into()), Id::OpenKey, "The key that opens and closes this menu."),
                item("Pad Shortcut", Show::Dot { on: p.shortcut, usable: true }, Id::Shortcut, format!("Two pad buttons together open and close the menu: {} (Xbox), {} (PlayStation).", shortcut_or(p, false), shortcut_or(p, true))),
                item("Shortcut Button 1", Show::Choice(prefs::button_name(p.first, s.menu.playstation).into()), Id::Button(true), SHORTCUT_ABOUT),
                item("Shortcut Button 2", Show::Choice(prefs::button_name(p.second, s.menu.playstation).into()), Id::Button(false), SHORTCUT_ABOUT),
                item("Menu Side", Show::Choice(if p.right { "right" } else { "left" }.into()), Id::Side, "The side of the screen the menu is on."),
                layer("frame_rate", "Frame-rate cap"),
                layer("upscaler", "Upscaler"),
                item("Performance Panel", Show::Dot { on: larp_gpu::overlay::perf::shown(), usable: true }, Id::Perf, "The F9 panel: frame rate, frame times, memory."),
                speed_item(),
                item(
                    "Keep Game Speed at Start",
                    Show::Dot {
                        on: p.keep_speed,
                        usable: true,
                    },
                    Id::KeepSpeed,
                    "Start at the game speed set above.",
                ),
                item(
                    "Mods",
                    Show::Opens(loaded.to_string(), side::Icon::None),
                    Id::Go(Page::Mods),
                    "The .dll and .asi mods loaded from the mods folders, and where to put them.",
                ),
                item(
                    "Runtimes",
                    Show::Opens(String::new(), side::Icon::None),
                    Id::Go(Page::Runtimes),
                    "DLSS, FSR, Streamline, the Direct3D 12 runtime and SDL3: what is installed, what this run loaded, install or repair.",
                ),
                item(
                    Live::Engine.title(),
                    Show::Opens(f.session.word().to_lowercase(), side::Icon::None),
                    Id::Go(Page::Live(Live::Engine)),
                    "Whether the engine knows this game build and the session is ready.",
                ),
                item(
                    format!("Chocolate Menu {VERSION}"),
                    Show::Text("saved as changed".into(), Tone::Dim),
                    Id::Info,
                    "Kept in chocolate-menu.toml. Arrows or number pad 8 2 4 6 move; Enter selects; Esc goes back; Tab marks a favorite.",
                ),
            ]
        }
    }
}

/// Acts on the actions pressed (or repeated).
fn act_on(s: &mut State, act: u32) {
    let f = s.menu.world.facts();
    let page = s.menu.page();
    let list = items(s, &f);
    let (_, cursor, _) = *s.menu.place(page);
    let at = cursor.min(list.len().saturating_sub(1));
    let Some(row) = list.get(at).cloned() else { return };
    if let Some(edit) = s.menu.edit.clone() {
        if act & CONFIRM != 0 {
            s.menu.edit = None;
            let done = engine::typed(edit.field, &edit.text, &mut engine::Ctx { g: s.menu.world.as_mut(), l: &mut s.menu.local, p: &mut s.prefs, a: &mut s.menu.actions });
            took(s, &row.label, done);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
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
        place.2 = scrolled(place.2, to, n);
        // What the last press came to is read until the next one.
        s.menu.note = None;
        return;
    }
    if act & BACK != 0 {
        s.menu.note = None;
        if s.menu.stack.pop().is_none() {
            close(s);
        } else {
            keep(s);
        }
        return;
    }
    if act & FAVORITE != 0 {
        match &row.fav {
            Some(fav) => {
                let said = engine::favorite(fav, &mut s.prefs);
                s.menu.say(&row.label, Mark::Confirmed, said);
                keep(s);
            }
            None => s.menu.say(
                &row.label,
                Mark::Unavailable,
                "Favorites are vehicles, weapons, places and outfits.",
            ),
        }
        return;
    }
    let dir = if act & LEFT != 0 { -1 } else if act & RIGHT != 0 { 1 } else { 0 };
    let confirm = act & CONFIRM != 0;
    if dir == 0 && !confirm {
        return;
    }
    s.menu.note = None;
    do_row(s, &row, dir, confirm);
}

/// Steps `i` by `by` through `n` choices, wrapping.
fn step(i: usize, by: i32, n: usize) -> usize {
    (i as i64 + i64::from(by)).rem_euclid(n as i64) as usize
}

/// What a press on a page over the game came to, taken in.
fn took(s: &mut State, action: &str, done: engine::Done) {
    match done {
        engine::Done::Quiet => {}
        engine::Done::Said(o) => s.menu.tell(action, o),
        engine::Done::Open(p) => s.menu.stack.push(Page::Live(p)),
        engine::Done::Type(field, text) => s.menu.edit = Some(Edit { field, text }),
        engine::Done::AllOff(o) => {
            super::all_off();
            s.prefs.speed = 1.0;
            s.menu.tell(action, o);
        }
    }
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
        Id::Runtime(id) if confirm => {
            s.menu
                .say(&row.label, Mark::Sent, super::rtpage::installer(Some(id)))
        }
        Id::RuntimesAll if confirm => {
            s.menu
                .say(&row.label, Mark::Sent, super::rtpage::installer(None))
        }
        Id::RuntimesRefresh if confirm => {
            super::rtpage::refresh();
            s.menu
                .say(&row.label, Mark::Sent, "Checking the files again.");
        }
        Id::Live(page, index, key) => {
            let done = engine::run(
                *page,
                *index,
                *key,
                dir,
                confirm,
                &mut engine::Ctx {
                    g: s.menu.world.as_mut(),
                    l: &mut s.menu.local,
                    p: &mut s.prefs,
                    a: &mut s.menu.actions,
                },
            );
            let waits = matches!(&done, engine::Done::Said(o) if o.mark == Mark::Working)
                && s.menu.actions.working();
            took(s, &row.label, done);
            s.menu.pressed = waits.then_some((*page, *key));
        }
        Id::Speed => {
            let now = super::speed();
            let at = SPEEDS.iter().position(|&v| (v - now).abs() < 1e-6).unwrap_or(4);
            let to = (at as i32 + by).clamp(0, SPEEDS.len() as i32 - 1) as usize;
            super::set_speed(SPEEDS[to]);
            s.prefs.speed = SPEEDS[to];
            // The title's clock is scaled; what the game makes of it is
            // not read back.
            s.menu.say(
                &row.label,
                Mark::Sent,
                format!(
                    "Game speed {}x: {}.",
                    prefs::format_speed(SPEEDS[to]),
                    engine::UNVERIFIED
                ),
            );
        }
        Id::OpenKey => s.prefs.key = step(s.prefs.key, by, KEYS.len()),
        Id::Shortcut => s.prefs.shortcut = !s.prefs.shortcut,
        Id::Button(first) => {
            // The next button that makes a pair with the other one.
            let (mut this, other) = if *first { (s.prefs.first, s.prefs.second) } else { (s.prefs.second, s.prefs.first) };
            loop {
                this = step(this, by, BUTTONS.len());
                if prefs::pair_allowed(this, other) {
                    break;
                }
            }
            if *first { s.prefs.first = this } else { s.prefs.second = this }
        }
        Id::Side => s.prefs.right = !s.prefs.right,
        Id::KeepSpeed => s.prefs.keep_speed = !s.prefs.keep_speed,
        Id::Layer(key) => {
            // Written to the settings file: nothing awaits an answer, so it
            // is not QUEUED. Refused (not in this run, or fixed by the
            // environment): nothing was changed.
            let (mark, said) = layer_said(crate::settings::step_option(key, by));
            s.menu.say(&row.label, mark, said);
        }
        Id::Perf => larp_gpu::overlay::perf::toggle(),
        _ => {}
    }
}

const SHORTCUT_ABOUT: &str = "Alone, each reaches the game 0.06 s late. Not LS + RS (the game's Focus), nor View + Menu (F10).";

/// The shortcut's two buttons by a pad's names, whether it is on or off.
fn shortcut_or(p: &prefs::Prefs, playstation: bool) -> String {
    format!("{} + {}", prefs::button_name(p.first, playstation), prefs::button_name(p.second, playstation))
}

/// How the menu is used with the device in hand (moving is the d-pad,
/// the left stick or the arrows on each).
fn hints(prompts: Prompts) -> &'static str {
    match prompts {
        Prompts::Keyboard => "Enter Select  Esc Back  PgUp/Dn Page",
        Prompts::Xbox => "A Select  B Back  LB/RB Page",
        Prompts::PlayStation => "\u{2715} Select  \u{25CB} Back  L1/R1 Page",
    }
}

/// The first row in view once the cursor is at `at` of `n` rows, having
/// been at `top`: the list moves a row at a time, and keeps [`AHEAD`]
/// rows in view past the cursor until the list's own ends.
fn scrolled(top: usize, at: usize, n: usize) -> usize {
    let last_top = n.saturating_sub(VISIBLE);
    let top = if at < top + AHEAD {
        at.saturating_sub(AHEAD)
    } else if at + AHEAD >= top + VISIBLE {
        at + AHEAD + 1 - VISIBLE
    } else {
        top
    };
    top.min(last_top)
}

/// A value's colour.
fn tint(tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Rgb(rgb) => rgb,
        Tone::Dim => UNUSABLE,
        Tone::Fixed | Tone::Later => AMBER,
        Tone::Now => ON,
        Tone::Heading | Tone::Text | Tone::Value => VALUE,
    }
}

/// The menu as it stands, for the renderer: the page's rows in view,
/// from the menu's own rows and what the game reads now.
fn panel(s: &mut State) -> side::Menu {
    let f = s.menu.world.facts();
    let page = s.menu.page();
    let list = items(s, &f);
    let (_, cursor, top) = *s.menu.place(page);
    let at = cursor.min(list.len().saturating_sub(1));
    let top = scrolled(top, at, list.len());
    let mut rows = Vec::new();
    for (index, it) in list.iter().enumerate().skip(top).take(VISIBLE) {
        // A value is typed on the row the cursor is on, which stays there.
        let editing = s.menu.edit.as_ref().filter(|_| index == at);
        let mut icon = side::Icon::None;
        let (value, mark, colour) = match (&it.show, editing) {
            (_, Some(e)) => (format!("[{}_]", e.text), side::Mark::None, VALUE),
            (Show::Nothing, None) => (String::new(), side::Mark::None, VALUE),
            (Show::Dot { on, usable }, None) => (
                String::new(),
                side::Mark::Switch {
                    on: *on,
                    usable: *usable,
                },
                VALUE,
            ),
            (Show::Text(t, tone), None) => (t.clone(), side::Mark::None, tint(*tone)),
            (Show::Choice(t), None) => (t.clone(), side::Mark::None, VALUE),
            (Show::Entry(t), None) => (format!("[{t}]"), side::Mark::None, VALUE),
            // Only a row that opens a page has a chevron.
            (Show::Opens(t, i), None) => {
                icon = *i;
                (t.clone(), side::Mark::Chevron, UNUSABLE)
            }
        };
        rows.push(side::Item {
            label: it.label.clone(),
            value,
            tint: colour,
            mark,
            icon,
            dim: it.dim,
        });
    }
    // One line under the list: how to type, what the last press came to,
    // or what the row is. The panel's size does not change with it.
    let info = match (&s.menu.note, &s.menu.edit) {
        (_, Some(e)) => (
            match e.field {
                Field::Amount => "Type the dollars; Enter sets; Esc cancels.".to_owned(),
                Field::Search | Field::ActorSearch | Field::WeaponSearch => "Type part of a name; Enter searches; Esc cancels.".to_owned(),
            },
            HELP,
        ),
        (Some(note), None) => (note.text.clone(), mark_colour(note.mark)),
        (None, None) => (list.get(at).map(|i| i.about.clone()).unwrap_or_default(), HELP),
    };
    // The footer's word: what became of the action last pressed, or what
    // the session waits on.
    let status = match (&s.menu.note, &s.menu.edit, &f.session) {
        (Some(note), None, _) => Some((note.mark.word().to_owned(), mark_colour(note.mark))),
        (_, _, Session::Ready) => None,
        (_, _, other) => Some((other.word().to_uppercase(), AMBER)),
    };
    // The pages before this one, from the first: the path to it.
    let path = if page == Page::Main {
        Vec::new()
    } else {
        std::iter::once(Page::Main)
            .chain(s.menu.stack[..s.menu.stack.len() - 1].iter().copied())
            .map(|p| p.title().to_owned())
            .collect()
    };
    side::Menu {
        title: TITLE.into(),
        banner: s.banner.clone(),
        path,
        page: page.title().to_owned(),
        hints: hints(s.menu.prompts).to_owned(),
        rows,
        selected: at - top,
        info,
        footer: FOOTER.into(),
        status,
        count: format!("{:02}/{:02}", at + 1, list.len()),
    }
}

/// The picture on a row that opens `page`: the first page's sections have
/// one each, the pages under them none.
fn icon(page: Live) -> side::Icon {
    match page {
        Live::Player => side::Icon::Player,
        Live::Consumables => side::Icon::Health,
        Live::Money => side::Icon::Money,
        Live::Wardrobe => side::Icon::Wardrobe,
        Live::Vehicle => side::Icon::Vehicle,
        Live::Weapons => side::Icon::Weapon,
        Live::Teleport => side::Icon::Teleport,
        Live::World => side::Icon::World,
        Live::Fun => side::Icon::Fun,
        Live::Packs => side::Icon::Packs,
        Live::Favorites => side::Icon::Favorites,
        Live::PlayAs | Live::Character | Live::Body => side::Icon::Body,
        _ => side::Icon::None,
    }
}

fn mark_colour(mark: Mark) -> [u8; 3] {
    match mark {
        Mark::Confirmed => ON,
        Mark::Failed => OFF,
        Mark::Unavailable => AMBER,
        Mark::Working | Mark::Sent => GOLD,
    }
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
            let state = if l.loaded { format!("{} \u{2022}", l.state) } else { l.state.to_owned() };
            let about = if l.installable { format!("{} A/Enter: install or repair it.", l.about) } else { l.about };
            let id = if l.installable { Id::Runtime(l.id) } else { Id::Info };
            Item { dim: l.state == "Unsupported", ..item(l.label, Show::Text(state, tone), id, about) }
        })
        .collect();
    out.push(item("Download all compatible", Show::Nothing, Id::RuntimesAll, "Opens the installer in its own window: everything this card and Chocolate can use, without the optional ones. Each file's SHA-256 is checked before it is put in place."));
    out.push(item("Check the files again", Show::Nothing, Id::RuntimesRefresh, "After the installer has run. A dot after the state means this run has the library loaded."));
    out
}

/// The game speed: the title's clocks, not the game's memory.
fn speed_item() -> Item {
    let about = if clock::called() {
        "How fast the game's clocks run: slow motion to fast forward. Waits stay in real time."
    } else {
        "How fast the game's clocks run. The game has not read them yet."
    };
    item("Game Speed", Show::Choice(format!("{}x", prefs::format_speed(super::speed()))), Id::Speed, about)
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
    side::show(p.clone(), s.prefs.right);
    s.menu.drawn = Some((p, Instant::now()));
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use m0_trainer_engine::MainThreadCmd as Cmd;

    use super::super::actions::Game;
    use super::super::engine::tests::Stage;
    use super::super::engine::{Flag, Vehicle};
    use super::*;

    /// The made-up game, shared with the test that looks at it.
    #[derive(Clone)]
    struct Shared(Arc<Mutex<Stage>>);

    impl Shared {
        fn stage(&self) -> std::sync::MutexGuard<'_, Stage> {
            self.0.lock().unwrap()
        }
    }

    impl Game for Shared {
        fn facts(&mut self) -> Facts {
            self.stage().facts()
        }

        fn send(&mut self, cmd: Cmd) -> bool {
            self.stage().send(cmd)
        }
    }

    impl World for Shared {
        fn flag(&self, flag: Flag) -> bool {
            self.stage().flag(flag)
        }

        fn set_flag(&mut self, flag: Flag, on: bool) {
            self.stage().set_flag(flag, on);
        }

        fn vehicles(&self) -> Vec<Vehicle> {
            self.stage().vehicles()
        }

        fn outfits(&self) -> Vec<(u32, String, String)> {
            self.stage().outfits()
        }

        fn actors(&self) -> Vec<super::super::engine::Actor> {
            self.stage().actors()
        }

        fn weapons(&self) -> Vec<super::super::engine::Weapon> {
            self.stage().weapons()
        }

        fn items(&self) -> Vec<super::super::engine::Item> {
            self.stage().items()
        }

        fn body_morphs(&self) -> Vec<super::super::engine::Morph> {
            self.stage().body_morphs()
        }

        fn tune(&mut self, tune: super::super::packs::Tune) {
            self.stage().tune(tune);
        }

        fn pack_outfits(&self, folder: &std::path::Path) -> Vec<String> {
            self.stage().pack_outfits(folder)
        }

        fn wear_pack(&mut self, folder: &std::path::Path, outfit: usize) -> Result<String, String> {
            self.stage().wear_pack(folder, outfit)
        }

        fn save_look(&mut self, body: (f32, f32, u16, f32)) -> Result<String, String> {
            self.stage().save_look(body)
        }

        fn pad(&mut self, pad: &Pad) {
            self.stage().pad(pad);
        }
    }

    /// A menu over a made-up game that is in the world.
    fn test_state() -> (State, Shared) {
        let game = Shared(Arc::new(Mutex::new(Stage::ready())));
        let mut s = State::new();
        s.menu.world = Box::new(game.clone());
        (s, game)
    }

    /// The menu's words as drawn: the header's name, the page's, a line
    /// per row (label, value, a dot or a chevron), the line of help, the
    /// footer (its words, the word for the last action, the count).
    fn texts(p: &side::Menu) -> Vec<String> {
        let mut out = vec![p.title.clone(), p.page.clone()];
        for row in &p.rows {
            let mut parts = vec![row.label.clone()];
            if !row.value.is_empty() {
                parts.push(row.value.clone());
            }
            match row.mark {
                side::Mark::None => {}
                side::Mark::Chevron => parts.push(OPENS.into()),
                side::Mark::Switch { .. } => parts.push(DOT.into()),
            }
            out.push(parts.join("|"));
        }
        out.push(p.info.0.clone());
        let mut foot = vec![p.footer.clone()];
        foot.extend(p.status.iter().map(|s| s.0.clone()));
        foot.push(p.count.clone());
        out.push(foot.join("|"));
        out
    }

    /// The game runs until the actions under way are answered.
    fn settle(s: &mut State, game: &Shared) {
        for _ in 0..4000 {
            game.stage().game.tick();
            answers(s, super::super::actions::tests::at());
            if !s.menu.actions.working() {
                break;
            }
        }
    }

    fn note(s: &State) -> (Mark, &str) {
        let n = s.menu.note.as_ref().expect("something was said");
        (n.mark, n.text.as_str())
    }

    /// Presses `keys` (virtual keys) one after another on the pages, as a
    /// poll of the keyboard does.
    fn press(s: &mut State, act: u32) {
        act_on(s, act);
    }

    #[test]
    fn a_row_pressed_shows_it_was_taken_at_once_until_the_game_answers() {
        let (mut s, game) = test_state();
        s.menu.open = true;
        let first = |s: &mut State| texts(&panel(s))[2].clone();
        assert_eq!(first(&mut s), "Add to BuckMe Bank|+$100,000");
        press(&mut s, CONFIRM);
        // On the row itself, in the same poll as the press.
        assert_eq!(first(&mut s), "Add to BuckMe Bank|QUEUED");
        settle(&mut s, &game);
        assert_eq!(note(&s).0, Mark::Confirmed);
        assert_eq!(first(&mut s), "Add to BuckMe Bank|+$100,000");
        // A press with nothing to wait for marks no row: it is said as sent.
        s.menu.stack.push(Page::Live(Live::Player));
        press(&mut s, CONFIRM);
        assert_eq!(note(&s), (Mark::Sent, "Heal: sent, unverified."));
        assert_eq!(s.menu.pressed, None);
        assert_eq!(texts(&panel(&mut s))[2], "Heal");
    }

    #[test]
    fn the_game_is_asked_to_read_only_while_the_menu_is_open_or_an_action_waits() {
        let (mut s, game) = test_state();
        let t = Instant::now();
        let ms = Duration::from_millis;
        let reads = |g: &Shared| {
            g.stage()
                .game
                .sent
                .iter()
                .filter(|c| matches!(c, Cmd::ProbeRefreshDiag { .. } | Cmd::RefreshCashBalances))
                .count()
        };
        let mut none: [Option<Pad>; PADS] = [None; PADS];
        let mut at = 0u64;
        let mut run = |s: &mut State, polls: u64| {
            for _ in 0..polls {
                game.stage().game.tick();
                poll(s, &[], &mut none, Prompts::Keyboard, t + ms(8 * at));
                at += 1;
            }
        };
        // Closed, nothing under way: three seconds of polls ask nothing.
        run(&mut s, 375);
        assert_eq!(reads(&game), 0);
        // Closed, playing as a dog (watched for the game putting the lead
        // back): the menu looks, and still asks the game's thread nothing.
        let dog = s
            .menu
            .actions
            .play_as(s.menu.world.as_mut(), 0xD06, "Boxer Dog", true, false);
        assert_eq!(dog.mark, Mark::Working);
        run(&mut s, 50);
        assert!(!s.menu.actions.working() && s.menu.actions.watching());
        run(&mut s, 375);
        assert_eq!(reads(&game), 0);
        // Open: what the pages show is read once a second.
        s.menu.open = true;
        run(&mut s, 375);
        assert_eq!(reads(&game), 3);
        // A deposit's two steps each follow the game's next ticks, not a
        // timer of the menu's: the credit is sent within two polls.
        act_on(&mut s, CONFIRM);
        let credits = |g: &Shared| {
            g.stage()
                .game
                .sent
                .iter()
                .filter(|c| matches!(c, Cmd::AddStoryCashAccount { .. }))
                .count()
        };
        assert_eq!(credits(&game), 0);
        run(&mut s, 2);
        assert_eq!(credits(&game), 1);
        run(&mut s, 3);
        assert!(!s.menu.actions.working());
        assert_eq!(s.menu.note.as_ref().map(|n| n.mark), Some(Mark::Confirmed));
    }

    #[test]
    fn an_action_not_answered_is_looked_for_at_every_poll_only_at_first() {
        let (mut s, game) = test_state();
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut none: [Option<Pad>; PADS] = [None; PADS];
        let mut at = 0u64;
        let mut run = |s: &mut State, polls: u64| {
            let before = game.stage().game.reads;
            for _ in 0..polls {
                game.stage().game.tick();
                poll(s, &[], &mut none, Prompts::Keyboard, t + ms(8 * at));
                at += 1;
            }
            game.stage().game.reads - before
        };
        // Closed, nothing under way: the game's state is not read.
        assert_eq!(run(&mut s, 125), 0);
        // An outfit the game refuses: looked for at every poll at first...
        game.stage().game.refuses_outfit = Some(30);
        let o = s.menu.actions.outfit(s.menu.world.as_mut(), 30, "Suit");
        assert_eq!(o.mark, Mark::Working);
        assert!(run(&mut s, 25) >= 25);
        // ...then, still unanswered, as often as a watch: about every
        // tenth of a second, not 125 times a second.
        run(&mut s, 100);
        assert!(s.menu.actions.working());
        let later = run(&mut s, 125);
        assert!((9..=11).contains(&later), "{later} reads in a second");
    }

    #[test]
    fn a_layer_option_refused_is_said_unavailable_and_one_written_sent() {
        let why = "Fixed by LARP_X in the environment: not changed here.";
        assert_eq!(
            layer_said(Err(why.to_owned())),
            (Mark::Unavailable, why.to_owned())
        );
        let done = "Sharpness: 2, saved to the settings file.";
        assert_eq!(
            layer_said(Ok(done.to_owned())),
            (Mark::Sent, done.to_owned())
        );
    }

    #[test]
    fn the_first_page_is_the_actions_the_pages_and_the_footer() {
        let (mut s, _game) = test_state();
        let p = panel(&mut s);
        let t = texts(&p);
        assert_eq!(t[0], "CHOCOLATE");
        assert_eq!(p.banner, None, "the menu's own flat header, unless the player gave a picture");
        assert_eq!(t[1], "Main Menu");
        assert_eq!(
            t[2..20],
            [
                "Add to BuckMe Bank|+$100,000",
                "Change Outfit|Casual",
                &format!("Play As|Lucia|{OPENS}"),
                "Spawn & Enter|Bravado Coupe",
                "Duplicate & Enter|on foot",
                "Clear Wanted Level|-",
                &format!("Player & Movement|{OPENS}"),
                &format!("Health & Consumables|{OPENS}"),
                &format!("Money & Banking|{OPENS}"),
                &format!("Wardrobe|{OPENS}"),
                &format!("Vehicles|{OPENS}"),
                &format!("Weapons & Ammo|{OPENS}"),
                &format!("Teleport|{OPENS}"),
                &format!("World & Weather|{OPENS}"),
                &format!("Glitches & Fun|{OPENS}"),
                &format!("Favorites|0|{OPENS}"),
                "All Toggles Off|none on",
                &format!("Settings|{OPENS}"),
            ]
        );
        assert_eq!((p.selected, p.rows.len()), (0, 18));
        // A chevron only on rows that open a page; no dots here.
        let opens: Vec<&str> = p.rows.iter().filter(|r| r.mark == side::Mark::Chevron).map(|r| r.label.as_str()).collect();
        assert_eq!(opens.len(), 12, "{opens:?}");
        assert!(p.rows.iter().all(|r| r.mark != side::Mark::Chevron || !["Add to BuckMe Bank", "Change Outfit", "Spawn & Enter", "Duplicate & Enter", "Clear Wanted Level", "All Toggles Off"].contains(&r.label.as_str())));
        assert_eq!(p.hints, "Enter Select  Esc Back  PgUp/Dn Page");
        assert_eq!(t.last().unwrap(), &format!("{FOOTER}|01/18"));
        let f = s.menu.world.facts();
        assert!(items(&s, &f).len() <= VISIBLE, "the first page is shown whole");
        // On every page there is: at most VISIBLE rows, the cursor among them.
        let mut pages = vec![Page::Main, Page::Settings, Page::Mods, Page::Runtimes];
        pages.extend(
            [Live::Player, Live::Money, Live::Wardrobe, Live::Outfits, Live::Looks, Live::Vehicle, Live::VehicleClasses, Live::Vehicles(1), Live::VehicleSearch]
                .into_iter()
                .chain([Live::Weapons, Live::WeaponClasses, Live::WeaponSearch, Live::World, Live::Teleport, Live::Character, Live::Favorites, Live::Engine])
                .chain([Live::PlayAs, Live::Actors(1), Live::Actors(3), Live::ActorSearch, Live::ActorRecent, Live::ActorFavorites, Live::Actor(0xD06), Live::Builds, Live::Fun])
                .map(Page::Live),
        );
        for page in pages {
            s.menu.stack = vec![page];
            let p = panel(&mut s);
            assert!(!p.rows.is_empty() && p.rows.len() <= VISIBLE && p.selected < p.rows.len(), "{page:?}");
            assert_eq!(p.page, page.title());
        }
    }

    #[test]
    fn the_list_scrolls_a_row_at_a_time_and_keeps_the_cursor_in_view() {
        // A list that fits does not scroll.
        for at in 0..VISIBLE {
            assert_eq!(scrolled(0, at, VISIBLE), 0);
        }
        // Thirty rows, down from the top: nothing moves until the cursor
        // is AHEAD rows from the last in view, then one row per press.
        let n = 30;
        let mut top = 0;
        for at in 0..n {
            let next = scrolled(top, at, n);
            assert!(next == top || next == top + 1, "at {at}: {top} to {next}");
            top = next;
            assert!((top..top + VISIBLE).contains(&at));
            if at + AHEAD < n {
                assert!(at + AHEAD < top + VISIBLE, "rows ahead of the cursor stay in view");
            }
        }
        assert_eq!(top, n - VISIBLE, "the last rows fill the panel");
        // And back up the same way.
        for at in (0..n).rev() {
            let next = scrolled(top, at, n);
            assert!(next == top || next + 1 == top);
            top = next;
            assert!((top..top + VISIBLE).contains(&at));
        }
        assert_eq!(top, 0);
        // Wrapping from the first row to the last, and a page at a time.
        assert_eq!(scrolled(0, n - 1, n), n - VISIBLE);
        assert_eq!(scrolled(n - VISIBLE, 0, n), 0);
        assert_eq!(scrolled(0, VISIBLE, n), AHEAD + 1);
    }

    #[test]
    fn each_first_page_action_is_one_press_and_says_what_the_game_read_back() {
        let (mut s, game) = test_state();
        s.menu.open = true;
        // Add to BuckMe Bank: Enter on the first row.
        press(&mut s, CONFIRM);
        assert_eq!(note(&s), (Mark::Working, "BuckMe: depositing $100,000..."));
        assert_eq!(
            s.menu
                .logged
                .as_ref()
                .map(|l| (l.action.as_str(), l.outcome)),
            Some(("Add to BuckMe Bank", Mark::Working))
        );
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "BuckMe +$100,000 confirmed: $1,000 to $101,000; pocket cash unchanged."));
        // The balance read back is what makes it APPLIED, and it is logged so.
        assert_eq!(
            s.menu.logged,
            Some(Logged {
                action: "Add to BuckMe Bank".into(),
                outcome: Mark::Confirmed,
                reason: "BuckMe +$100,000 confirmed: $1,000 to $101,000; pocket cash unchanged."
                    .into()
            })
        );
        let t = texts(&panel(&mut s));
        assert!(t.iter().any(|r| r.starts_with("BuckMe +$100,000 confirmed")), "{t:?}");
        assert!(t.last().unwrap().contains("|APPLIED|"), "{t:?}");
        // Change Outfit.
        press(&mut s, DOWN);
        assert!(s.menu.note.is_none(), "moving on clears what was said");
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "Raincoat: worn (the game reads it back)."));
        // Play As opens its browser; a dog from it, and back.
        press(&mut s, DOWN);
        press(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Live(Live::PlayAs));
        s.menu.place(Page::Live(Live::PlayAs)).1 = 2;
        press(&mut s, CONFIRM);
        assert_eq!(note(&s), (Mark::Working, "Boxer Dog: loading the model..."));
        let t = texts(&panel(&mut s));
        assert_eq!(t.last().unwrap(), &format!("{FOOTER}|QUEUED|03/15"));
        settle(&mut s, &game);
        assert_eq!(note(&s).0, Mark::Confirmed);
        let t = texts(&panel(&mut s));
        assert_eq!(t[2], "Playing As|Boxer Dog");
        assert_eq!(t.last().unwrap(), &format!("{FOOTER}|APPLIED|03/15"));
        s.menu.place(Page::Live(Live::PlayAs)).1 = 1;
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "Original character restored (the game reads the model back)."));
        press(&mut s, BACK);
        assert_eq!(s.menu.place(Page::Main).1, 2, "the cursor is where it was left");
        // Spawn & Enter: spawned, then entered.
        press(&mut s, DOWN);
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "Bravado Coupe: spawned, and you are in it."));
        // Duplicate Current Vehicle: the one just entered.
        game.stage().game.facts.vehicle_model = 0xC0;
        press(&mut s, DOWN);
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert!(note(&s).1.starts_with("Copy of Bravado Coupe: spawned, and you are in it."), "{:?}", note(&s));
        // Clear Wanted Level.
        game.stage().game.level = 4;
        game.stage().game.facts.wanted = Some(4);
        press(&mut s, DOWN);
        let t = texts(&panel(&mut s));
        assert!(t.contains(&"Clear Wanted Level|4 stars".to_owned()), "{t:?}");
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "Wanted level cleared (it was 4 stars); the game reads 0."));
        let sent = game.stage().game.sent.clone();
        assert!(matches!(
            sent[..],
            [
                Cmd::RefreshCashBalances,
                Cmd::AddStoryCashAccount { amount: 100_000, account: 1 },
                Cmd::ApplyPedOutfitHandle(40),
                Cmd::ProbeRefreshDiag { .. },
                Cmd::BecomeAnimalSkin { hash64: 0xD06, aquatic: false },
                Cmd::RestoreOriginalPlayerSkin,
                Cmd::SpawnVehicleHash64 { hash64: 0xC0, keep_prev: false, warp_inside: false, .. },
                Cmd::WarpIntoLastSpawnedVehicle,
                Cmd::SpawnVehicleHash64 { hash64: 0xC0, keep_prev: true, warp_inside: false, .. },
                Cmd::WarpIntoLastSpawnedVehicle,
                Cmd::ClearWantedIfActive,
                Cmd::ProbeRefreshDiag { .. },
            ]
        ), "{sent:?}");
    }

    #[test]
    fn a_game_that_is_loading_gets_nothing_and_the_menu_says_why() {
        let (mut s, game) = test_state();
        game.stage().game.facts.session = Session::Loading;
        s.menu.open = true;
        let t = texts(&panel(&mut s));
        assert_eq!(t[1], "Main Menu");
        assert_eq!(
            t.last().unwrap(),
            &format!("{FOOTER}|STANDBY|01/18"),
            "the footer says what the session waits on"
        );
        // Every action of the first page (the third row opens a page).
        for row in [0, 1, 3, 4, 5] {
            s.menu.place(Page::Main).1 = row;
            press(&mut s, CONFIRM);
            assert_eq!(note(&s), (Mark::Unavailable, "Not now: the game is loading or paused. Try again in the world."));
            let t = texts(&panel(&mut s));
            assert!(t.last().unwrap().contains("|UNAVAILABLE|"), "{t:?}");
        }
        assert!(game.stage().game.sent.is_empty());
        // A game build the engine does not know: unavailable, and why.
        game.stage().game.facts.session = Session::Searching("title image not recognised".into());
        s.menu.stack = vec![Page::Live(Live::Player)];
        press(&mut s, CONFIRM);
        assert_eq!(note(&s), (Mark::Unavailable, "Unavailable: no verified bindings for this game build (title image not recognised)."));
        let t = texts(&panel(&mut s));
        assert_eq!(t[1], "Player & Movement");
        s.menu.note = None;
        assert!(texts(&panel(&mut s)).last().unwrap().contains("|NO BINDINGS|"));
        assert!(game.stage().game.sent.is_empty());
    }

    #[test]
    fn moving_opening_and_going_back() {
        let (mut s, _game) = test_state();
        s.menu.open = true;
        press(&mut s, UP);
        assert_eq!(s.menu.place(Page::Main).1, 17, "wrapped to the last");
        press(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Settings);
        press(&mut s, RIGHT);
        assert_eq!(s.prefs.key_name(), "F12");
        press(&mut s, BACK);
        assert_eq!(s.menu.page(), Page::Main);
        // Page Up to the top, down to Player, in, and its rows.
        press(&mut s, PREV);
        assert_eq!(s.menu.place(Page::Main).1, 0);
        for _ in 0..6 {
            press(&mut s, DOWN);
        }
        press(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Live(Live::Player));
        let t = texts(&panel(&mut s));
        assert_eq!(t[1], format!("Player & Movement"));
        assert_eq!(t[2], "Heal");
        assert!(t.contains(&format!("God Mode|{DOT}")), "{t:?}");
        // A page down goes to the last row; the list is all in view.
        press(&mut s, NEXT);
        press(&mut s, NEXT);
        let (_, cursor, top) = *s.menu.place(Page::Live(Live::Player));
        assert_eq!((cursor, top), (17, 0));
        let t = texts(&panel(&mut s));
        assert!(t.last().unwrap().ends_with("|18/18"), "{t:?}");
        press(&mut s, BACK);
        press(&mut s, BACK);
        assert!(!s.menu.open, "back from the first page closes the menu");
        assert!(s.menu.closing);
    }

    /// One pad in the first slot, polled at `at`: what the title gets of it.
    fn pad_poll(s: &mut State, pad: Pad, at: Instant) -> (Pad, Taken) {
        let mut pads = [Some(pad), None, None, None];
        let taken = poll(s, &[], &mut pads, Prompts::Xbox, at);
        (pads[0].expect("the pad stays connected"), taken)
    }

    #[test]
    fn the_pad_shortcut_opens_once_and_the_game_never_sees_its_two_buttons() {
        use prefs::pad::{A, MENU, Y};
        let ms = Duration::from_millis;
        for (one, other) in [(MENU, Y), (Y, MENU)] {
            let (mut s, _game) = test_state();
            let t = Instant::now();
            // Driving: throttle held, the left stick over.
            let driving = Pad { right_trigger: 1.0, left_x: -0.7, ..Pad::default() };
            let (got, taken) = pad_poll(&mut s, Pad { buttons: one | A, ..driving }, t);
            assert_eq!(got, Pad { buttons: A, ..driving }, "one of the two waits; A and the axes do not");
            assert!(!taken.all && !s.menu.open);
            let (got, taken) = pad_poll(&mut s, Pad { buttons: one | other, ..driving }, t + ms(32));
            assert!(s.menu.open && taken.all);
            assert_eq!(got, Pad::default(), "open: the throttle and the stick are let go for the game at once");
            // Held on: it does not close again, and nothing reaches the game.
            for n in 5..60 {
                let (got, _) = pad_poll(&mut s, Pad { buttons: one | other, ..driving }, t + ms(8 * n));
                assert_eq!(got, Pad::default());
                assert!(s.menu.open);
            }
            // Let go, pressed again: it closes; the two still never show.
            pad_poll(&mut s, Pad::default(), t + ms(600));
            let (got, taken) = pad_poll(&mut s, Pad::of(one | other), t + ms(700));
            assert!(!s.menu.open && !taken.all);
            assert_eq!(got, Pad::default());
            let (got, _) = pad_poll(&mut s, Pad::of(other), t + ms(800));
            assert_eq!(got, Pad::default(), "one still held after the close");
        }
    }

    #[test]
    fn one_shortcut_button_alone_is_the_games_and_the_shortcut_can_be_off() {
        use prefs::pad::{MENU, Y};
        let ms = Duration::from_millis;
        let (mut s, _game) = test_state();
        let t = Instant::now();
        assert_eq!(pad_poll(&mut s, Pad::of(Y), t).0, Pad::default());
        assert_eq!(pad_poll(&mut s, Pad::of(Y), t + pads::WINDOW).0, Pad::of(Y));
        assert_eq!(
            pad_poll(&mut s, Pad::of(Y | MENU), t + ms(400)).0,
            Pad::of(Y | MENU),
            "too far apart: the game's"
        );
        assert!(!s.menu.open);
        pad_poll(&mut s, Pad::default(), t + ms(500));
        // Off: both at once are the game's, and F11 still opens.
        s.prefs.shortcut = false;
        assert_eq!(
            pad_poll(&mut s, Pad::of(Y | MENU), t + ms(600)).0,
            Pad::of(Y | MENU)
        );
        assert!(!s.menu.open);
        let mut none = [None; PADS];
        let taken = poll(&mut s, &[0x7A], &mut none, Prompts::Keyboard, t + ms(700));
        assert!(s.menu.open && taken.all);
        assert_eq!(taken.key, 0x7A);
    }

    #[test]
    fn open_the_menu_has_the_whole_pad_and_closed_it_gives_back_what_is_let_go() {
        use prefs::pad::{A, B, DOWN, MENU, X, Y};
        let ms = Duration::from_millis;
        let (mut s, _game) = test_state();
        let t = Instant::now();
        pad_poll(&mut s, Pad::of(MENU | Y), t);
        pad_poll(&mut s, Pad::default(), t + ms(100));
        assert!(s.menu.open);
        // Everything on the pad: the game reads a connected pad at rest,
        // and the menu moves.
        let all = Pad { buttons: DOWN | X, left_trigger: 1.0, right_trigger: 0.6, left_x: 0.2, left_y: 0.3, right_x: -1.0, right_y: 1.0 };
        let (got, taken) = pad_poll(&mut s, all, t + ms(200));
        assert_eq!(got, Pad::default());
        assert!(taken.all);
        assert_eq!(s.menu.place(Page::Main).1, 1, "d-pad down moved the cursor");
        pad_poll(&mut s, Pad::default(), t + ms(300));
        // B at the first page closes it, with the brake and the left stick held.
        let closing = Pad { buttons: B, left_trigger: 1.0, left_y: 0.9, ..Pad::default() };
        pad_poll(&mut s, Pad { buttons: 0, ..closing }, t + ms(392));
        let (got, taken) = pad_poll(&mut s, closing, t + ms(400));
        assert!(!s.menu.open && !taken.all);
        assert_eq!(got, Pad::default(), "the closing press is never the game's");
        // Still held: at rest. A fresh A and the right stick are the game's at once.
        let (got, _) = pad_poll(&mut s, Pad { buttons: A | B, right_x: 0.5, ..closing }, t + ms(408));
        assert_eq!(got, Pad { buttons: A, right_x: 0.5, ..Pad::default() });
        // B let go, then pressed anew; the trigger still held.
        pad_poll(&mut s, Pad { buttons: 0, left_y: 0.0, ..closing }, t + ms(500));
        let (got, _) = pad_poll(&mut s, Pad { left_y: 0.9, ..closing }, t + ms(600));
        assert_eq!(got, Pad { buttons: B, left_y: 0.9, ..Pad::default() });
        // The trigger let go and squeezed again.
        pad_poll(&mut s, Pad::default(), t + ms(700));
        assert_eq!(pad_poll(&mut s, closing, t + ms(800)).0, closing);
    }

    #[test]
    fn the_engine_reads_the_pad_with_the_menu_closed_and_at_rest_while_open() {
        use prefs::pad::{A, MENU, RB, Y};
        let ms = Duration::from_millis;
        let (mut s, game) = test_state();
        let t = Instant::now();
        // Closed, RB held (Car Jump): the engine has it, as the game does.
        let (got, _) = pad_poll(&mut s, Pad::of(RB), t);
        assert_eq!(got, Pad::of(RB));
        assert_eq!(game.stage().pad.map(|p| p.buttons), Some(0x800));
        // Two pads: one pad to the engine, the stick from the one pushed.
        let pushed = Pad {
            buttons: RB,
            left_y: 1.0,
            right_trigger: 0.5,
            ..Pad::default()
        };
        let mut two = [Some(Pad::of(A)), Some(pushed), None, None];
        poll(&mut s, &[], &mut two, Prompts::Xbox, t + ms(8));
        let both = Pad {
            buttons: A | RB,
            ..pushed
        };
        assert_eq!(game.stage().pad, Some(both));
        pad_poll(&mut s, Pad::default(), t + ms(16));
        // Open: RB is the menu's (next page); the engine reads a pad at rest.
        pad_poll(&mut s, Pad::of(MENU | Y), t + ms(100));
        assert!(s.menu.open);
        assert_eq!(game.stage().pad, Some(Pad::default()));
        pad_poll(&mut s, Pad::default(), t + ms(200));
        pad_poll(&mut s, pushed, t + ms(300));
        assert!(s.menu.open);
        assert_eq!(game.stage().pad, Some(Pad::default()));
        // Closed with RB still held: kept from the engine until let go.
        pad_poll(&mut s, Pad::default(), t + ms(400));
        pad_poll(&mut s, Pad::of(MENU | Y | RB), t + ms(500));
        assert!(!s.menu.open);
        assert_eq!(game.stage().pad, Some(Pad::default()));
        pad_poll(&mut s, Pad::of(RB), t + ms(600));
        let at_rest = Some(Pad::default());
        assert_eq!(game.stage().pad, at_rest, "held through the close");
        pad_poll(&mut s, Pad::default(), t + ms(700));
        pad_poll(&mut s, Pad::of(RB), t + ms(800));
        let buttons = game.stage().pad.map(|p| p.buttons);
        assert_eq!(buttons, Some(0x800), "pressed anew");
    }

    #[test]
    fn keys_held_at_the_close_wait_and_a_pad_listed_twice_presses_once() {
        use prefs::pad::{DOWN, MENU, Y};
        let ms = Duration::from_millis;
        let (mut s, _game) = test_state();
        let t = Instant::now();
        // The same pad in two slots, the copy a poll late: one opening.
        let mut two = [Some(Pad::of(MENU | Y)), Some(Pad::default()), None, None];
        poll(&mut s, &[], &mut two, Prompts::PlayStation, t);
        assert!(s.menu.open);
        let mut two = [Some(Pad::of(MENU | Y)), Some(Pad::of(MENU | Y)), None, None];
        poll(&mut s, &[], &mut two, Prompts::PlayStation, t + ms(8));
        assert!(s.menu.open, "the copy does not close it");
        assert_eq!(two, [Some(Pad::default()), Some(Pad::default()), None, None]);
        // The first let go, the copy late by more than a poll.
        let mut two = [Some(Pad::default()), Some(Pad::of(MENU | Y)), None, None];
        poll(&mut s, &[], &mut two, Prompts::PlayStation, t + ms(120));
        let mut two = [Some(Pad::default()); 2].into_iter().chain([None, None]).collect::<Vec<_>>().try_into().unwrap();
        poll(&mut s, &[], &mut two, Prompts::PlayStation, t + ms(128));
        assert!(s.menu.open);
        // A press on both moves one row.
        let mut two = [Some(Pad::of(DOWN)), Some(Pad::of(DOWN)), None, None];
        poll(&mut s, &[], &mut two, Prompts::PlayStation, t + ms(400));
        let mut two = [Some(Pad::default()), Some(Pad::of(DOWN)), None, None];
        poll(&mut s, &[], &mut two, Prompts::PlayStation, t + ms(408));
        assert_eq!(s.menu.place(Page::Main).1, 1);
        // The names are a PlayStation pad's.
        assert_eq!(panel(&mut s).hints, "\u{2715} Select  \u{25CB} Back  L1/R1 Page");
        s.menu.prompts = Prompts::Xbox;
        assert_eq!(panel(&mut s).hints, "A Select  B Back  LB/RB Page");
        s.menu.prompts = Prompts::PlayStation;
        // A pad that goes and comes back while open: still at rest, still open.
        let mut gone = [None; PADS];
        poll(&mut s, &[], &mut gone, Prompts::PlayStation, t + ms(500));
        assert!(s.menu.open);
        // Esc closes it; Esc and W held are not the game's until let go.
        let mut none = [None; PADS];
        poll(&mut s, &[], &mut none, Prompts::Keyboard, t + ms(600));
        let taken = poll(&mut s, &[0x1B, b'W'], &mut none, Prompts::Keyboard, t + ms(700));
        assert!(!s.menu.open && !taken.all);
        assert_eq!(taken.keys, [0x1B, b'W']);
        assert_eq!(poll(&mut s, &[b'W', b'D'], &mut none, Prompts::Keyboard, t + ms(708)).keys, [b'W'], "D is fresh");
        assert!(poll(&mut s, &[b'D'], &mut none, Prompts::Keyboard, t + ms(716)).keys.is_empty());
        assert!(poll(&mut s, &[b'W'], &mut none, Prompts::Keyboard, t + ms(724)).keys.is_empty());
    }

    #[test]
    fn a_direction_held_scrolls_and_stops_when_let_go() {
        let start = Instant::now();
        let mut repeat = None;
        assert_eq!(repeated(&mut repeat, DOWN, DOWN, start), 0, "the press itself moves once, elsewhere");
        assert_eq!(repeated(&mut repeat, 0, DOWN, start + REPEAT_AFTER / 2), 0, "not yet");
        assert_eq!(repeated(&mut repeat, 0, DOWN, start + REPEAT_AFTER), DOWN);
        assert_eq!(repeated(&mut repeat, 0, DOWN, start + REPEAT_AFTER + REPEAT_EVERY / 2), 0);
        assert_eq!(repeated(&mut repeat, 0, DOWN, start + REPEAT_AFTER + REPEAT_EVERY), DOWN);
        // Let go: nothing more, however long.
        assert_eq!(repeated(&mut repeat, 0, 0, start + REPEAT_AFTER * 4), 0);
        assert_eq!(repeated(&mut repeat, 0, DOWN, start + REPEAT_AFTER * 8), 0, "held again without a press");
        // Enter held does not repeat.
        assert_eq!(repeated(&mut repeat, CONFIRM, CONFIRM, start), 0);
        assert_eq!(repeated(&mut repeat, 0, CONFIRM, start + REPEAT_AFTER * 2), 0);
    }

    #[test]
    fn keys_and_pads_map_to_the_same_actions() {
        use prefs::pad;
        let pad_of = |buttons| [Pad::of(buttons)];
        for (vk, button, act) in [(0x26, pad::UP, UP), (0x28, pad::DOWN, DOWN), (0x25, pad::LEFT, LEFT), (0x27, pad::RIGHT, RIGHT)] {
            assert_eq!(held(&[vk], &[], false), act);
            assert_eq!(held(&[], &pad_of(button), false), act);
        }
        assert_eq!(held(&[0x0D], &[], false), CONFIRM);
        assert_eq!(held(&[], &pad_of(pad::A), false), CONFIRM);
        assert_eq!(held(&[0x1B], &[], false), BACK);
        assert_eq!(held(&[0x08], &[], false), BACK);
        assert_eq!(held(&[], &pad_of(pad::B), false), BACK);
        assert_eq!(held(&[0x09], &[], false), FAVORITE);
        assert_eq!(held(&[], &pad_of(pad::Y), false), FAVORITE);
        assert_eq!(held(&[0x21, 0x22], &[], false), PREV | NEXT);
        assert_eq!(held(&[], &pad_of(pad::LB | pad::RB), false), PREV | NEXT);
        // The number pad moves, selects and goes back.
        assert_eq!(held(&[0x68, 0x64], &[], false), UP | LEFT);
        assert_eq!(held(&[0x62, 0x66], &[], false), DOWN | RIGHT);
        assert_eq!(held(&[0x65], &[], false), CONFIRM);
        assert_eq!(held(&[0x60], &[], false), BACK);
        // While a value is typed its digits and Backspace type.
        assert_eq!(held(&[0x68, 0x62, 0x65, 0x60, 0x08], &[], true), 0);
        assert_eq!(held(&[0x0D, 0x1B], &[], true), CONFIRM | BACK);
        // The stick, past half way.
        assert_eq!(held(&[], &[Pad { left_x: 0.8, left_y: -0.9, ..Pad::default() }], false), RIGHT | DOWN);
        assert_eq!(held(&[], &[Pad { left_x: 0.3, left_y: 0.4, ..Pad::default() }], false), 0);
    }

    #[test]
    fn an_amount_and_a_search_are_typed() {
        let (mut s, game) = test_state();
        s.menu.open = true;
        s.menu.stack = vec![Page::Live(Live::Money)];
        s.menu.place(Page::Live(Live::Money)).1 = 3;
        press(&mut s, CONFIRM);
        assert_eq!(s.menu.edit, Some(Edit { field: Field::Amount, text: "100000".into() }));
        // Backspace six times, then 7 5 0 on the top row and the number pad; a letter is not a digit.
        assert!(type_keys(&mut s, &[0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x37, 0x65, 0x41, 0x30]));
        assert_eq!(s.menu.edit.as_ref().unwrap().text, "750");
        let t = texts(&panel(&mut s));
        assert!(t.contains(&"Custom Amount|[750_]".to_owned()), "{t:?}");
        // Arrows do not move the cursor off a value being typed.
        press(&mut s, DOWN);
        assert_eq!(s.menu.place(Page::Live(Live::Money)).1, 3);
        press(&mut s, CONFIRM);
        assert_eq!(s.prefs.deposit, 750);
        assert!(s.menu.edit.is_none());
        press(&mut s, DOWN);
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "BuckMe +$750 confirmed: $1,000 to $1,750; pocket cash unchanged."));
        // The vehicle search: letters, and Enter opens what it found.
        s.menu.stack = vec![Page::Live(Live::VehicleClasses)];
        press(&mut s, CONFIRM);
        assert!(type_keys(&mut s, &[0x42, 0x49, 0x4B, 0x45]));
        assert_eq!(s.menu.edit.as_ref().unwrap().text, "bike");
        press(&mut s, CONFIRM);
        assert_eq!(s.menu.page(), Page::Live(Live::VehicleSearch));
        let t = texts(&panel(&mut s));
        assert_eq!(t[2], "Dinka Bike");
        // Esc leaves a value as it was.
        s.menu.stack = vec![Page::Live(Live::Money)];
        s.menu.place(Page::Live(Live::Money)).1 = 3;
        press(&mut s, CONFIRM);
        type_keys(&mut s, &[0x39]);
        press(&mut s, BACK);
        assert_eq!((s.prefs.deposit, s.menu.edit.is_none(), s.menu.page()), (750, true, Page::Live(Live::Money)));
    }

    #[test]
    fn tab_marks_a_favorite_and_the_favorites_page_runs_it() {
        let (mut s, game) = test_state();
        s.menu.open = true;
        s.menu.stack = vec![Page::Live(Live::Vehicles(2))];
        press(&mut s, FAVORITE);
        assert_eq!(note(&s), (Mark::Confirmed, "Vapid Truck: a favorite now."));
        let t = texts(&panel(&mut s));
        assert_eq!(t[2], "Vapid Truck|*");
        s.menu.stack = vec![Page::Live(Live::Favorites)];
        let t = texts(&panel(&mut s));
        assert_eq!(t[2], "Vapid Truck|vehicle");
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        assert_eq!(note(&s), (Mark::Confirmed, "Vapid Truck: spawned, and you are in it."));
        // The first page's Spawn & Enter steps through the favorites now.
        s.menu.stack.clear();
        s.menu.place(Page::Main).1 = 3;
        press(&mut s, RIGHT);
        assert_eq!(s.prefs.vehicle.as_ref().unwrap().name, "Vapid Truck");
        // A row that is none of those says what favorites are.
        s.menu.place(Page::Main).1 = 0;
        press(&mut s, FAVORITE);
        assert_eq!(note(&s).0, Mark::Unavailable);
        s.menu.stack = vec![Page::Live(Live::Favorites)];
        press(&mut s, FAVORITE);
        assert!(s.prefs.favorites.is_empty());
    }

    #[test]
    fn all_toggles_off_from_the_first_page() {
        let (mut s, game) = test_state();
        s.menu.open = true;
        s.menu.stack = vec![Page::Live(Live::Player)];
        s.menu.place(Page::Live(Live::Player)).1 = 2;
        let logs = s.menu.logs;
        press(&mut s, CONFIRM);
        // An engine flag set is not the game's state read back.
        assert_ne!(note(&s).0, Mark::Confirmed);
        assert_eq!(note(&s), (Mark::Sent, "God Mode on: sent, unverified."));
        let t = texts(&panel(&mut s));
        assert!(t.contains(&format!("God Mode|{DOT}")));
        assert!(t.last().unwrap().contains("|SENT|"), "{t:?}");
        // Logged once, by its fields.
        assert_eq!(s.menu.logs, logs + 1);
        assert_eq!(
            s.menu.logged,
            Some(Logged {
                action: "God Mode".into(),
                outcome: Mark::Sent,
                reason: "God Mode on: sent, unverified.".into()
            })
        );
        s.menu.stack.clear();
        s.menu.place(Page::Main).1 = 16;
        let t = texts(&panel(&mut s));
        assert!(t.contains(&"All Toggles Off|1 on".to_owned()), "{t:?}");
        press(&mut s, CONFIRM);
        assert_eq!(
            note(&s),
            (Mark::Sent, "1 toggle turned off: sent, unverified.")
        );
        assert_eq!(
            s.menu
                .logged
                .as_ref()
                .map(|l| (l.action.as_str(), l.outcome)),
            Some(("All Toggles Off", Mark::Sent))
        );
        assert!(game.stage().flags.is_empty());
    }

    #[test]
    fn settings_and_favorites_are_written_when_a_page_closes() {
        let dir = std::env::temp_dir().join(format!("chocolate-menu-test-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mut s, _game) = test_state();
        s.dir = Some(dir.clone());
        s.menu.open = true;
        s.menu.stack = vec![Page::Live(Live::Vehicles(0))];
        press(&mut s, FAVORITE);
        let text = std::fs::read_to_string(dir.join("chocolate-menu.toml")).unwrap();
        assert!(text.contains("favorites = [\"vehicle:C2:Dinka Bike\"]"), "{text}");
        s.menu.stack = vec![Page::Settings];
        press(&mut s, RIGHT);
        press(&mut s, BACK);
        let (read, wrong) = prefs::Prefs::parse(&std::fs::read_to_string(dir.join("chocolate-menu.toml")).unwrap());
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(read, s.prefs);
        assert_eq!(read.key_name(), "F12");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_path_names_the_pages_before_the_one_shown_and_sections_have_icons() {
        let (mut s, _game) = test_state();
        let p = panel(&mut s);
        assert_eq!((p.path.len(), p.page.as_str()), (0, "Main Menu"));
        let icon = |label: &str| p.rows.iter().find(|r| r.label == label).map(|r| r.icon);
        assert_eq!(icon("Wardrobe"), Some(side::Icon::Wardrobe));
        assert_eq!(icon("Vehicles"), Some(side::Icon::Vehicle));
        assert_eq!(icon("Settings"), Some(side::Icon::Settings));
        assert_eq!(
            icon("Change Outfit"),
            Some(side::Icon::None),
            "an action has none"
        );
        s.menu.stack = vec![Page::Live(Live::Wardrobe)];
        assert_eq!(panel(&mut s).path, ["Main Menu"]);
        s.menu.stack = vec![Page::Live(Live::Wardrobe), Page::Live(Live::Outfits)];
        let p = panel(&mut s);
        assert_eq!(
            (p.path, p.page.as_str()),
            (
                vec!["Main Menu".to_owned(), "Wardrobe".to_owned()],
                "Outfits"
            )
        );
        // A toggle is a switch, and one the session does not allow is unusable.
        s.menu.stack = vec![Page::Live(Live::Player)];
        let god = |p: &side::Menu| {
            p.rows
                .iter()
                .find(|r| r.label == "God Mode")
                .map(|r| r.mark)
        };
        assert_eq!(
            god(&panel(&mut s)),
            Some(side::Mark::Switch {
                on: false,
                usable: true
            })
        );
    }

    #[test]
    fn long_text_is_left_whole_for_the_renderer_to_cut() {
        let (mut s, game) = test_state();
        let long = "An Extraordinarily Long Vehicle Name That Goes On";
        game.stage().vehicles[0].name = long.into();
        s.prefs.vehicle = None;
        let p = panel(&mut s);
        assert_eq!(texts(&p)[5], format!("Spawn & Enter|{long}"));
        // Drawn, it stays inside the panel: the edge's column, between the
        // rounded corners, is the edge alone.
        let (w, h, pixels) = side::paint(&p, 1920, 1080);
        assert_eq!((w, h), side::size(p.rows.len(), (1920, 1080)));
        assert!(
            (20..h - 20)
                .all(|y| pixels[(y * w + w - 1) as usize] == pixels[(h / 2 * w + w - 1) as usize])
        );
    }

    /// Writes the pages' pictures as raw RGBA, for the docs
    /// (tools/menu-preview): run with `CHOCOLATE_MENU_PREVIEW=<folder>`.
    #[test]
    #[ignore = "writes pictures for the docs"]
    fn previews() {
        let Ok(dir) = std::env::var("CHOCOLATE_MENU_PREVIEW") else { return };
        let (mut s, game) = test_state();
        {
            let mut g = game.stage();
            g.game.facts.bank = 248_500;
            g.game.facts.pocket = 1_320;
            g.game.facts.wanted = Some(2);
            g.game.level = 2;
            g.game.facts.vehicle = 0x4000;
            g.game.facts.vehicle_model = 0xC0;
            let v = |name: &str, class: &str, hash64| Vehicle { name: name.into(), model: name.to_lowercase().replace(' ', ""), class: class.into(), hash64 };
            let a = |name: &str, model: &str, kind, hash64| super::super::engine::Actor { name: name.into(), model: model.into(), kind, hash64 };
            use super::super::engine::Kind;
            g.actors.extend([
                a("Brian Heder", "cs_brian_heder", Kind::Story, 0xB21),
                a("French Bulldog", "crm_dog_bulldogfrench_m_00", Kind::Animal, 0xD07),
                a("Rottweiler", "crm_dog_rottweiler_m_00", Kind::Animal, 0xD08),
                a("American Flamingo", "crb_flamingo_american_00", Kind::Animal, 0xF1A),
                a("Florida Panther", "crm_panther_florida_00", Kind::Animal, 0xFA7),
                a("Highway Trooper", "s_m_trooper_01", Kind::Law, 0xC0A),
            ]);
            g.vehicles.extend([v("Grotti Spyder", "Sports", 0xD0), v("Karin Sedan", "Sedans", 0xD1), v("Pegassi Moto", "Bikes", 0xD2), v("Shitzu Jetski", "Boats", 0xD3)]);
        }
        let packs = std::env::temp_dir().join(format!("chocolate-pack-previews-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&packs);
        std::fs::create_dir_all(packs.join("nova-flare")).unwrap();
        std::fs::write(packs.join("nova-flare").join(super::super::packs::FILE), super::super::packs::tests::SAMPLE).unwrap();
        packs_folder(&mut s, Some(packs.clone()));
        s.menu.open = true;
        let mut shots: Vec<(&str, side::Menu)> = vec![("home", panel(&mut s))];
        press(&mut s, CONFIRM);
        settle(&mut s, &game);
        shots.push(("deposit", panel(&mut s)));
        s.menu.note = None;
        for (name, page, at) in [("player", Live::Player, 2), ("money", Live::Money, 4), ("wardrobe", Live::Wardrobe, 0), ("vehicles", Live::Vehicle, 6), ("spawn", Live::VehicleClasses, 0), ("play-as", Live::PlayAs, 2), ("animals", Live::Actors(3), 0), ("actor", Live::Actor(0xD06), 0), ("weapons", Live::Weapons, 9), ("fun", Live::Fun, 1), ("packs", Live::Packs, 4), ("pack", Live::Pack(0), 0)] {
            s.menu.stack = vec![Page::Live(page)];
            s.menu.place(Page::Live(page)).1 = at;
            shots.push((name, panel(&mut s)));
        }
        // The pad shortcut's rows, with an Xbox pad's names and a PlayStation pad's.
        s.menu.stack = vec![Page::Settings];
        s.menu.place(Page::Settings).1 = 1;
        s.menu.prompts = Prompts::Xbox;
        shots.push(("pad-xbox", panel(&mut s)));
        (s.menu.prompts, s.menu.playstation) = (Prompts::PlayStation, true);
        shots.push(("pad-playstation", panel(&mut s)));
        (s.menu.prompts, s.menu.playstation) = (Prompts::Keyboard, false);
        game.stage().game.facts.session = Session::Loading;
        s.menu.stack.clear();
        press(&mut s, CONFIRM);
        shots.push(("standby", panel(&mut s)));
        // Each as the game's renderer draws it for an output, with where
        // it stands there: width, height, x, y, then the pixels.
        for (name, menu) in shots {
            for output in [(1920u32, 1080u32), (2560, 1440), (3840, 2160), (3440, 1440)] {
                let (w, h, rgba) = side::paint(&menu, output.0, output.1);
                let (x, y) = side::place((w, h), output, true).expect("it fits");
                let mut bytes = Vec::with_capacity(rgba.len() * 4 + 16);
                for v in [w, h, x, y] {
                    bytes.extend(v.to_le_bytes());
                }
                bytes.extend(rgba.iter().flatten());
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}@{}x{}.rgba", output.0, output.1)), bytes).unwrap();
            }
        }
    }
}
