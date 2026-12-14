//! The window before the game: `chocolate.exe run ... --execute` opens it
//! from this process before the title is loaded, and closes it, and frees
//! everything of it, before the title starts. Its choices are the start's
//! own settings, read from and written to the files the start reads, by
//! their own parsers and writers (`larp_hle::settings::prelaunch`): the
//! console, Chocolate Menu for this start and at every start, the
//! frame-rate cap, the upscaler and its mode, frame generation, the window
//! itself, and Restore defaults. Launch saves them first; Launch without
//! saving uses them for this start only; Quit (Esc, or closing the window)
//! starts nothing.
//!
//! It shows when the process has a desktop to show it on, unless
//! `--no-prelaunch` is given or `prelaunch = 0` is kept in the menu's file
//! (F10 -> Display -> Starting the game, or the window's own row);
//! `--prelaunch` shows it whatever that says. Painted by Chocolate's own
//! painter (`larp_gpu::overlay::prelaunch`) and shown with GDI ([`window`]);
//! the keyboard (arrows, Enter, Esc, Tab), the mouse and an XInput pad
//! (D-pad, A, B) work. Under Wine/Proton it is off unless `prelaunch = 1`
//! or `--prelaunch` says otherwise
//! ([`larp_hle::settings::prelaunch::shown_by_default`]). A restart (F10)
//! or the title's relaunch never shows it again
//! (`larp_hle::modules::lifecycle::args_for_a_new_run`).

#[cfg(windows)]
mod window;

use std::path::Path;

use larp_gpu::overlay::prelaunch::{Button, Row, Section, Target, Window};
use larp_gpu::overlay::side::{Icon, Mark};
use larp_hle::settings::prelaunch::{self as start, CONSOLE, Choices, PRELAUNCH};

use crate::Console;

/// The ink of values (the menu's).
const VALUE: [u8; 3] = [255, 232, 196];
const AMBER: [u8; 3] = [236, 176, 96];
const MUTED: [u8; 3] = [150, 136, 124];
const RED: [u8; 3] = [226, 88, 80];

/// Whether the window shows this start: only for a start that runs the
/// title, on a desktop that can show it; `--no-prelaunch` skips it,
/// `--prelaunch` shows it, else the saved choice (`default` when not kept:
/// [`start::shown_by_default`]).
pub fn wanted(
    execute: bool,
    skip: bool,
    show: bool,
    saved: Option<bool>,
    desktop: bool,
    default: bool,
) -> bool {
    execute && desktop && !skip && (show || saved.unwrap_or(default))
}

/// What the start does after the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Start the title; Chocolate Menu as chosen for this start in the
    /// window (`None`: as the command line and the files say).
    Start { menu: Option<bool> },
    /// The window was closed without starting the game.
    Quit,
}

/// What the command line gave the window to respect.
pub struct Given {
    pub execute: bool,
    pub skip: bool,
    pub show: bool,
    pub console: Option<Console>,
    pub menu: Option<bool>,
}

/// Shows the window before the game when it is [`wanted`], for the title
/// at `exe`, and says what to do next. A window that cannot be made says
/// so and the start goes on.
pub fn before_the_game(exe: &Path, given: &Given) -> Next {
    let go = Next::Start { menu: None };
    if !given.execute {
        return go;
    }
    let Some(settings) = crate::run::settings_path(exe) else {
        println!("prelaunch      not shown: the data folder is not known");
        return go;
    };
    let saved = larp_hle::settings::start_switch(&settings, PRELAUNCH);
    let default = start::shown_by_default();
    let desktop = desktop();
    if !wanted(
        given.execute,
        given.skip,
        given.show,
        saved,
        desktop,
        default,
    ) {
        let why = if given.skip {
            "--no-prelaunch (a restart or the title's relaunch gives it too)"
        } else if !desktop {
            "no desktop to show it on"
        } else if saved == Some(false) {
            "prelaunch = 0 in menu_style.ini"
        } else {
            "off by default under Wine/Proton; prelaunch = 1 or --prelaunch shows it"
        };
        println!("prelaunch      not shown ({why})");
        return go;
    }
    // On a new card, the recommended settings are written before they are
    // read (`autoopt`): the window shows what the start will use. It runs
    // once a card, so the start's own call finds it done.
    crate::autoopt::run(&settings);
    let mut p = Prelaunch::new(Choices::read(&settings), exe, given.console, given.menu);
    match show(&mut p) {
        Ok(Some(Next::Quit)) | Ok(None) => {
            println!("prelaunch      closed: the game was not started");
            Next::Quit
        }
        Ok(Some(next)) => {
            println!("prelaunch      {}", p.said);
            next
        }
        Err(e) => {
            println!("prelaunch      not shown ({e}); the game starts as set");
            go
        }
    }
}

#[cfg(windows)]
fn show(p: &mut Prelaunch) -> Result<Option<Next>, String> {
    window::show(p)
}

#[cfg(not(windows))]
fn show(_: &mut Prelaunch) -> Result<Option<Next>, String> {
    Err("no window on this system".into())
}

#[cfg(windows)]
fn desktop() -> bool {
    window::desktop()
}

#[cfg(not(windows))]
fn desktop() -> bool {
    false
}

/// A row of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Console,
    /// Chocolate Menu for this start.
    Menu,
    Option(&'static str),
    /// Chocolate Menu at every start.
    MenuDefault,
    /// The window at every start.
    Window,
    Restore,
}

/// The sections and their rows, in order.
fn sections() -> [(&'static str, Vec<Item>); 3] {
    [
        ("This start", vec![Item::Console, Item::Menu]),
        (
            "Picture",
            start::OPTIONS.iter().map(|k| Item::Option(k)).collect(),
        ),
        (
            "Every start",
            vec![Item::MenuDefault, Item::Window, Item::Restore],
        ),
    ]
}

fn items() -> Vec<Item> {
    sections().into_iter().flat_map(|(_, rows)| rows).collect()
}

/// The buttons.
const LAUNCH: usize = 0;
const LAUNCH_ONLY: usize = 1;
const QUIT: usize = 2;
const BUTTONS: usize = 3;

/// A key the window takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Tab,
}

/// XInput's buttons (`XINPUT_GAMEPAD.wButtons`) the window takes, and the
/// key each stands for.
const PAD: [(u16, Key); 6] = [
    (0x0001, Key::Up),
    (0x0002, Key::Down),
    (0x0004, Key::Left),
    (0x0008, Key::Right),
    (0x1000, Key::Enter),  // A
    (0x2000, Key::Escape), // B
];

/// The keys a pad's buttons give from one reading (`before`) to the next
/// (`now`): only a new press, so a button held when the window came (the
/// A that started the game) does nothing until it is let go and pressed.
pub fn pad_keys(before: u16, now: u16) -> Vec<Key> {
    let pressed = now & !before;
    PAD.iter()
        .filter(|(bit, _)| pressed & bit != 0)
        .map(|&(_, key)| key)
        .collect()
}

/// The window's state: the choices, the focus, and what the last action
/// came to.
pub struct Prelaunch {
    choices: Choices,
    game: String,
    /// The command line's console and Chocolate Menu, which go first.
    console_given: Option<Console>,
    menu_given: Option<bool>,
    /// Chocolate Menu for this start, when chosen here (else it follows
    /// the row for every start).
    menu_now: Option<bool>,
    focus: Target,
    /// Where the mouse was last said to be, in the window (none yet).
    pointer: Option<(i32, i32)>,
    note: Option<(String, [u8; 3])>,
    /// What the start's log says of the window.
    said: String,
}

impl Prelaunch {
    pub fn new(
        choices: Choices,
        exe: &Path,
        console_given: Option<Console>,
        menu_given: Option<bool>,
    ) -> Prelaunch {
        let game = exe
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Prelaunch {
            choices,
            game,
            console_given,
            menu_given,
            menu_now: None,
            focus: Target::Button(LAUNCH),
            pointer: None,
            note: None,
            said: String::new(),
        }
    }

    /// Chocolate Menu at every start, as the row shows it: read as the
    /// start reads it (`larp_hle::settings::switch_word`).
    fn menu_default(&self) -> bool {
        larp_hle::trainer::wanted(None, self.switch(larp_hle::trainer::SETTING)).0
    }

    /// The window at every start, as the row shows it and the start reads it.
    fn window_default(&self) -> bool {
        self.switch(PRELAUNCH)
            .unwrap_or_else(start::shown_by_default)
    }

    /// An on/off value of the menu's file, read by the start's own reader.
    fn switch(&self, key: &str) -> Option<bool> {
        self.choices
            .menu(key)
            .and_then(larp_hle::settings::switch_word)
    }

    /// Chocolate Menu for this start.
    fn menu_this_start(&self) -> bool {
        self.menu_given
            .or(self.menu_now)
            .unwrap_or_else(|| self.menu_default())
    }

    fn console_index(&self) -> usize {
        match self.choices.menu(CONSOLE) {
            Some("series-x") => 1,
            Some("series-s") => 2,
            _ => 0,
        }
    }

    fn row_count() -> usize {
        items().len()
    }

    fn item(&self) -> Option<Item> {
        match self.focus {
            Target::Row(i) => items().get(i).copied(),
            Target::Button(_) => None,
        }
    }

    /// The focus moved by `by` over the rows and then the buttons.
    fn step_focus(&mut self, by: isize) {
        let rows = Self::row_count();
        let all = (rows + BUTTONS) as isize;
        let at = match self.focus {
            Target::Row(i) => i as isize,
            Target::Button(b) => (rows + b) as isize,
        };
        let to = (at + by).rem_euclid(all) as usize;
        self.focus = if to < rows {
            Target::Row(to)
        } else {
            Target::Button(to - rows)
        };
    }

    /// The focused row's value moved by `by` (a switch turned either way).
    fn change(&mut self, item: Item, by: isize) {
        let step = |at: usize, n: usize| (at as isize + by).rem_euclid(n as isize) as usize;
        let done = match item {
            Item::Console if self.console_given.is_some() => {
                Err("--console on the command line chooses the console for this start".to_owned())
            }
            Item::Console => {
                let to = [None, Some("series-x"), Some("series-s")][step(self.console_index(), 3)];
                self.choices.set_menu(CONSOLE, to)
            }
            Item::Menu if self.menu_given.is_some() => {
                Err("--menu on the command line chooses Chocolate Menu for this start".to_owned())
            }
            Item::Menu => {
                self.menu_now = Some(!self.menu_this_start());
                Ok(())
            }
            Item::Option(key) => {
                let n = start::values(key).len();
                self.choices
                    .set_index(key, step(self.choices.index(key), n))
            }
            Item::MenuDefault => {
                let to = !self.menu_default();
                self.choices
                    .set_menu(larp_hle::trainer::SETTING, Some(if to { "1" } else { "0" }))
            }
            Item::Window => {
                let on = self.window_default();
                self.choices
                    .set_menu(PRELAUNCH, Some(if on { "0" } else { "1" }))
            }
            Item::Restore => {
                self.choices.restore_defaults();
                self.menu_now = None;
                self.note = Some((
                    "Every choice is back at its default. Launch saves them.".into(),
                    AMBER,
                ));
                return;
            }
        };
        self.note = done.err().map(|e| (e, AMBER));
    }

    /// A button pressed.
    fn press(&mut self, button: usize) -> Option<Next> {
        match button {
            LAUNCH => {
                let changed = self.choices.changed();
                if let Err(e) = self.choices.save() {
                    self.note = Some((
                        format!("Not saved: {e}. Launch without saving still starts the game."),
                        RED,
                    ));
                    return None;
                }
                self.said = if changed {
                    format!(
                        "changes saved (settings.ini, menu_style.ini in {}) and launched",
                        self.choices
                            .settings_file()
                            .parent()
                            .unwrap_or(Path::new(""))
                            .display()
                    )
                } else {
                    "launched".to_owned()
                };
                Some(Next::Start {
                    menu: self.menu_now,
                })
            }
            LAUNCH_ONLY => {
                self.choices.use_for_this_session();
                self.said = if self.choices.changed() {
                    "launched with this start's own choices (not saved)".to_owned()
                } else {
                    "launched".to_owned()
                };
                Some(Next::Start {
                    menu: self.menu_now,
                })
            }
            QUIT => Some(Next::Quit),
            _ => None,
        }
    }

    /// A key pressed: what the window does next, when it closes.
    pub fn key(&mut self, key: Key) -> Option<Next> {
        match key {
            Key::Up => self.step_focus(-1),
            Key::Down | Key::Tab => self.step_focus(1),
            Key::Left | Key::Right => {
                let by = if key == Key::Left { -1 } else { 1 };
                match (self.item(), self.focus) {
                    (Some(Item::Restore), _) => {}
                    (Some(item), _) => self.change(item, by),
                    (None, Target::Button(b)) => {
                        self.focus =
                            Target::Button((b as isize + by).rem_euclid(BUTTONS as isize) as usize)
                    }
                    (None, Target::Row(_)) => {}
                }
            }
            Key::Enter => match (self.item(), self.focus) {
                (Some(item), _) => self.change(item, 1),
                (None, Target::Button(b)) => return self.press(b),
                (None, Target::Row(_)) => {}
            },
            Key::Escape => return Some(Next::Quit),
        }
        None
    }

    /// The mouse at `point`, over a row or a button: it takes the focus,
    /// once the mouse has moved. The system also says where the mouse is
    /// when the window comes under it, or is moved or painted under it; a
    /// mouse resting where the window opens (the screen's middle, over the
    /// upscaler's rows) would otherwise take the focus from Launch, and
    /// Enter change a row instead of starting the game.
    pub fn hover(&mut self, at: Option<Target>, point: (i32, i32)) {
        let moved = self.pointer.is_some_and(|was| was != point);
        self.pointer = Some(point);
        if let (true, Some(t)) = (moved, at) {
            self.focus = t;
        }
    }

    /// A click on a row or a button: a row steps its value (back with the
    /// right button), a button is pressed.
    pub fn click(&mut self, at: Option<Target>, back: bool) -> Option<Next> {
        let t = at?;
        self.focus = t;
        match t {
            Target::Row(i) => {
                let item = items()[i];
                self.change(item, if back { -1 } else { 1 });
                None
            }
            Target::Button(b) if !back => self.press(b),
            Target::Button(_) => None,
        }
    }

    /// The window as it is to be drawn.
    pub fn model(&self) -> Window {
        let mut at = 0;
        let sections = sections()
            .into_iter()
            .map(|(title, rows)| Section {
                title: title.into(),
                rows: rows
                    .into_iter()
                    .map(|item| {
                        let row = self.row(item);
                        at += 1;
                        row
                    })
                    .collect(),
            })
            .collect();
        let changed = self.choices.changed();
        let buttons = vec![
            Button {
                label: "Launch".into(),
                detail: if changed {
                    "Saves, then starts the game".into()
                } else {
                    "Starts the game with these settings".into()
                },
                icon: Icon::Play,
            },
            Button {
                label: "Launch without saving".into(),
                detail: "These choices for this start only".into(),
                icon: Icon::Play,
            },
            Button {
                label: "Quit".into(),
                detail: "Closes without starting the game".into(),
                icon: Icon::Power,
            },
        ];
        let (about, mut notes) = self.about();
        if let Some(note) = &self.note {
            notes.push(note.clone());
        }
        Window {
            title: "CHOCOLATE".into(),
            subtitle: "BEFORE THE GAME".into(),
            game: self.game.clone(),
            version: format!("CHOCOLATE {}", env!("CARGO_PKG_VERSION")),
            sections,
            buttons,
            focus: self.focus,
            about,
            notes,
            hints: "Up/Down Choose  Left/Right Change  Enter/A Select  Esc/B Quit".into(),
            status: if changed {
                ("Unsaved changes".into(), AMBER)
            } else {
                ("As saved".into(), MUTED)
            },
        }
    }

    fn row(&self, item: Item) -> Row {
        let switch = |label: &str, on: bool, usable: bool, icon: Icon| Row {
            label: label.into(),
            value: if usable {
                String::new()
            } else {
                "--menu".into()
            },
            tint: AMBER,
            mark: Mark::Switch { on, usable },
            icon,
            dim: !usable,
            steps: false,
        };
        match item {
            Item::Console => {
                let (value, dim) = match self.console_given {
                    Some(c) => (format!("{} (--console)", console_name(Some(c))), true),
                    None => (
                        ["Automatic", "Series X", "Series S"][self.console_index()].to_owned(),
                        false,
                    ),
                };
                Row {
                    label: "Console".into(),
                    value,
                    tint: if dim { AMBER } else { VALUE },
                    mark: Mark::None,
                    icon: Icon::Console,
                    dim,
                    steps: !dim,
                }
            }
            Item::Menu => switch(
                "Chocolate Menu",
                self.menu_this_start(),
                self.menu_given.is_none(),
                Icon::Favorites,
            ),
            Item::Option(key) => {
                let def = start::setting(key).expect("an offered option");
                let (value, dim) = match self.choices.fixed(key) {
                    Some((var, text)) => (format!("{text} ({var})"), true),
                    None => (self.choices.text(key).to_owned(), false),
                };
                let icon = match key {
                    "frame_rate" => Icon::Gauge,
                    "frame_generation" => Icon::Frames,
                    _ => Icon::Upscale,
                };
                Row {
                    label: def.label.into(),
                    value,
                    tint: if dim { AMBER } else { VALUE },
                    mark: Mark::None,
                    icon,
                    dim,
                    steps: !dim,
                }
            }
            Item::MenuDefault => switch(
                "Chocolate Menu at every start",
                self.menu_default(),
                true,
                Icon::Favorites,
            ),
            Item::Window => switch(
                "This window before the game",
                self.window_default(),
                true,
                Icon::Window,
            ),
            Item::Restore => Row {
                label: "Restore defaults".into(),
                value: String::new(),
                tint: VALUE,
                mark: Mark::Chevron,
                icon: Icon::Restore,
                dim: false,
                steps: false,
            },
        }
    }

    /// The card's heading and text for the focus, and its notes.
    fn about(&self) -> ((String, String), Vec<(String, [u8; 3])>) {
        let mut notes = Vec::new();
        if let Some(why) = self.choices.menu_unreadable() {
            notes.push((
                format!(
                    "{} could not be read ({why}): its choices are not saved.",
                    self.choices
                        .settings_file()
                        .with_file_name("menu_style.ini")
                        .display()
                ),
                RED,
            ));
        }
        if let Some(why) = self.choices.unreadable() {
            notes.push((
                format!(
                    "{} could not be read ({why}): its options are not saved.",
                    self.choices.settings_file().display()
                ),
                RED,
            ));
        }
        let (title, text): (String, String) = match (self.item(), self.focus) {
            (Some(Item::Console), _) => (
                "Console".into(),
                "The console the game is told it runs on. Automatic: Series S on a card with 8.5 GB or less, else Series X. Series S asks for less memory and renders a smaller frame.".into(),
            ),
            (Some(Item::Menu), _) => (
                "Chocolate Menu, this start".into(),
                "Off: none of the menu's hooks, workers or panel start for this start, and F11 and the pad shortcut reach the game. Not saved.".into(),
            ),
            (Some(Item::Option(key)), _) => {
                let def = start::setting(key).expect("an offered option");
                let default = match def.target.layer_default() {
                    Some(ours) => format!("Default: {ours}."),
                    None => "Default: the game's own.".to_owned(),
                };
                if let Some((var, text)) = self.choices.fixed(key) {
                    notes.push((format!("{var}={text} fixes it for this start (it wins over settings.ini)."), AMBER));
                }
                if let Some(bad) = self.choices.unread(key) {
                    notes.push((format!("settings.ini has `{key} = {bad}`, which is not a value of it: the start ignores it. Kept unless you change it here."), AMBER));
                }
                (def.label.into(), format!("{} {default}", def.about))
            }
            (Some(Item::MenuDefault), _) => (
                "Chocolate Menu at every start".into(),
                "Kept as chocolate_menu in menu_style.ini, beside settings.ini; F10 shows it too. --menu on|off chooses for one start.".into(),
            ),
            (Some(Item::Window), _) => (
                "This window".into(),
                "Off: the game starts at once next time. Turn it back on in F10 (Display, Starting the game), or start once with --prelaunch. --no-prelaunch skips it once.".into(),
            ),
            (Some(Item::Restore), _) => (
                "Restore defaults".into(),
                "Every choice here back at its default: the game's own frame-rate cap, the layer's upscaler, the console by the card, Chocolate Menu on, and this window on (off under Wine/Proton).".into(),
            ),
            (None, Target::Button(LAUNCH)) => ("Launch".into(), "Saves what you changed to settings.ini and menu_style.ini, then starts the game.".into()),
            (None, Target::Button(LAUNCH_ONLY)) => {
                ("Launch without saving".into(), "Starts the game with these choices for this start only. The files stay as they are.".into())
            }
            _ => ("Quit".into(), "Closes this window without starting the game. Esc does the same.".into()),
        };
        ((title, text), notes)
    }
}

fn console_name(c: Option<Console>) -> &'static str {
    match c {
        Some(Console::SeriesX) => "Series X",
        Some(Console::SeriesS) => "Series S",
        None => "Automatic",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own, with a settings file.
    fn folder(name: &str, text: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("chocolate-prelaunch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.ini"), text).unwrap();
        d
    }

    #[test]
    fn it_shows_for_a_start_on_a_desktop_unless_skipped_or_turned_off() {
        // execute, skip, show, saved, desktop, default
        assert!(wanted(true, false, false, None, true, true));
        assert!(wanted(true, false, false, Some(true), true, true));
        assert!(!wanted(true, false, false, Some(false), true, true));
        assert!(
            wanted(true, false, true, Some(false), true, true),
            "--prelaunch shows it once"
        );
        assert!(
            !wanted(true, true, false, Some(true), true, true),
            "--no-prelaunch skips it"
        );
        assert!(!wanted(true, true, true, None, true, true), "and wins");
        assert!(
            !wanted(false, false, true, None, true, true),
            "no window without --execute"
        );
        assert!(
            !wanted(true, false, true, None, false, true),
            "nor without a desktop"
        );
        // Off by default (under Wine/Proton): shown only when asked for.
        assert!(!wanted(true, false, false, None, true, false));
        assert!(wanted(true, false, false, Some(true), true, false));
        assert!(wanted(true, false, true, None, true, false));
    }

    fn state(
        name: &str,
        text: &str,
        console: Option<Console>,
        menu: Option<bool>,
    ) -> (Prelaunch, std::path::PathBuf) {
        let d = folder(name, text);
        let settings = d.join("settings.ini");
        // No variable fixes anything here: the test's own environment is not read.
        (
            Prelaunch::new(
                Choices::read_from(&settings, |_| None),
                Path::new("game.exe"),
                console,
                menu,
            ),
            d,
        )
    }

    #[test]
    fn the_keys_move_change_and_launch() {
        let (mut p, d) = state("keys", "frame_rate = 60\n", None, None);
        assert_eq!(p.focus, Target::Button(LAUNCH));
        // Up from the first button: the last row; Down wraps round.
        p.key(Key::Up);
        assert_eq!(p.focus, Target::Row(Prelaunch::row_count() - 1));
        p.key(Key::Down);
        assert_eq!(p.focus, Target::Button(LAUNCH));
        // To the frame-rate cap, and one value up.
        let at = items()
            .iter()
            .position(|i| *i == Item::Option("frame_rate"))
            .unwrap();
        p.focus = Target::Row(at);
        p.key(Key::Right);
        assert_eq!(p.choices.text("frame_rate"), "90");
        p.key(Key::Left);
        p.key(Key::Left);
        assert_eq!(p.choices.text("frame_rate"), "45");
        assert!(p.choices.changed());
        assert_eq!(p.model().status.0, "Unsaved changes");
        // Chocolate Menu off for this start only.
        p.focus = Target::Row(items().iter().position(|i| *i == Item::Menu).unwrap());
        assert_eq!(p.key(Key::Enter), None);
        assert!(!p.menu_this_start());
        // Launch saves, and says the menu's choice for this start.
        p.focus = Target::Button(LAUNCH);
        assert_eq!(p.key(Key::Enter), Some(Next::Start { menu: Some(false) }));
        assert_eq!(
            Choices::read(&d.join("settings.ini")).text("frame_rate"),
            "45"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn escape_quits_and_writes_nothing() {
        let (mut p, d) = state("escape", "frame_rate = 60\n", None, None);
        p.focus = Target::Row(
            items()
                .iter()
                .position(|i| *i == Item::Option("frame_rate"))
                .unwrap(),
        );
        p.key(Key::Right);
        assert_eq!(p.key(Key::Escape), Some(Next::Quit));
        assert_eq!(
            std::fs::read_to_string(d.join("settings.ini")).unwrap(),
            "frame_rate = 60\n"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_the_command_line_fixes_cannot_be_changed_here() {
        let (mut p, d) = state("given", "", Some(Console::SeriesS), Some(true));
        let console = items().iter().position(|i| *i == Item::Console).unwrap();
        p.click(Some(Target::Row(console)), false);
        assert_eq!(p.choices.menu(CONSOLE), None);
        assert!(p.note.is_some());
        let row = p.row(Item::Console);
        assert!(row.dim && row.value.contains("Series S"));
        let menu = items().iter().position(|i| *i == Item::Menu).unwrap();
        p.click(Some(Target::Row(menu)), false);
        assert!(p.menu_this_start());
        // The every-start row is still the player's to change.
        let every = items()
            .iter()
            .position(|i| *i == Item::MenuDefault)
            .unwrap();
        p.click(Some(Target::Row(every)), false);
        assert_eq!(p.choices.menu(larp_hle::trainer::SETTING), Some("0"));
        assert!(p.menu_this_start(), "--menu on still decides this start");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn restore_defaults_and_the_mouse() {
        let (mut p, d) = state("restore", "upscaler = fsr\n", None, None);
        let restore = items().iter().position(|i| *i == Item::Restore).unwrap();
        p.hover(Some(Target::Row(restore)), (10, 10));
        p.hover(Some(Target::Row(restore)), (11, 10));
        assert_eq!(p.focus, Target::Row(restore));
        assert_eq!(p.click(Some(Target::Row(restore)), false), None);
        assert_eq!(p.choices.text("upscaler"), "default");
        // A right click steps back; a click on Quit closes.
        let mode = items()
            .iter()
            .position(|i| *i == Item::Option("upscaler_mode"))
            .unwrap();
        p.click(Some(Target::Row(mode)), true);
        assert_eq!(p.choices.text("upscaler_mode"), "ultra performance");
        assert_eq!(p.click(None, false), None);
        assert_eq!(p.click(Some(Target::Button(QUIT)), false), Some(Next::Quit));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The mouse resting where the window opened (the system says where it
    /// is when the window comes, and again on a repaint) leaves the focus
    /// on Launch, so Enter starts the game; a real move takes it.
    #[test]
    fn a_mouse_that_has_not_moved_does_not_take_the_focus() {
        let (mut p, d) = state("hover", "", None, None);
        let mode = items()
            .iter()
            .position(|i| *i == Item::Option("upscaler_mode"))
            .unwrap();
        p.hover(Some(Target::Row(mode)), (640, 400));
        p.hover(Some(Target::Row(mode)), (640, 400));
        assert_eq!(p.focus, Target::Button(LAUNCH));
        assert_eq!(p.key(Key::Enter), Some(Next::Start { menu: None }));
        p.hover(Some(Target::Row(mode)), (642, 401));
        assert_eq!(p.focus, Target::Row(mode));
        // Off every row and button, the focus stays where it was.
        p.hover(None, (5, 5));
        assert_eq!(p.focus, Target::Row(mode));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A pad's new presses only: D-pad, A (Enter) and B (Esc); a button
    /// already held does nothing again.
    #[test]
    fn a_pad_gives_keys_on_new_presses_only() {
        assert_eq!(pad_keys(0, 0x1000), vec![Key::Enter]);
        assert_eq!(pad_keys(0x1000, 0x1000), Vec::<Key>::new());
        assert_eq!(pad_keys(0x1000, 0x1002), vec![Key::Down]);
        assert_eq!(pad_keys(0, 0x2000 | 0x0001), vec![Key::Up, Key::Escape]);
        // X, Y, Start: nothing here.
        assert_eq!(pad_keys(0, 0x4000 | 0x8000 | 0x0010), Vec::<Key>::new());
    }

    /// The switches of the menu's file are read as the start reads them
    /// (`larp_hle::settings::switch_word`): `on`, `no` and the rest too.
    #[test]
    fn switch_words_are_read_as_the_start_reads_them() {
        let d = folder("switch-words", "");
        std::fs::write(
            d.join("menu_style.ini"),
            "chocolate_menu = on\nprelaunch = no\n",
        )
        .unwrap();
        let p = Prelaunch::new(
            Choices::read_from(&d.join("settings.ini"), |_| None),
            Path::new("game.exe"),
            None,
            None,
        );
        let start = (
            larp_hle::settings::start_switch(&d.join("settings.ini"), larp_hle::trainer::SETTING),
            larp_hle::settings::start_switch(&d.join("settings.ini"), PRELAUNCH),
        );
        let shown = (p.menu_default(), p.menu_this_start(), p.window_default());
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(start, (Some(true), Some(false)));
        assert_eq!(shown, (true, true, false));
    }

    /// The window's pictures for the docs: `docs/images/prelaunch/*.rgba`
    /// (width, height, then RGBA), made into PNGs by
    /// `tools/prelaunch-preview/to_png.py`. Run with
    /// `CHOCOLATE_PRELAUNCH_PREVIEW=<folder>`.
    #[test]
    #[ignore = "writes pictures for the docs"]
    fn previews() {
        let Ok(dir) = std::env::var("CHOCOLATE_PRELAUNCH_PREVIEW") else {
            return;
        };
        let dir = Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        let (mut p, d) = state(
            "previews",
            "frame_rate = 60\nupscaler = dlss\nupscaler_mode = quality\nframe_generation = 2x\n",
            None,
            None,
        );
        p.game = "game.exe".into();
        let mut shots: Vec<(&str, Window)> = vec![("launch", p.model())];
        p.focus = Target::Row(
            items()
                .iter()
                .position(|i| *i == Item::Option("upscaler"))
                .unwrap(),
        );
        p.key(Key::Right);
        shots.push(("changed", p.model()));
        p.focus = Target::Row(items().iter().position(|i| *i == Item::Menu).unwrap());
        p.key(Key::Enter);
        shots.push(("menu-off", p.model()));
        // As the packaged series-x.cmd starts it: the console on the command
        // line, the frame-rate cap from options.ini through LARP_FRAME_RATE.
        let e = folder("previews-fixed", "upscaler = fsr\n");
        let fixed = Choices::read_from(&e.join("settings.ini"), |def| {
            (def.key == "frame_rate").then(|| ("120".to_owned(), 120.0))
        });
        let mut q = Prelaunch::new(fixed, Path::new("game.exe"), Some(Console::SeriesX), None);
        q.focus = Target::Row(
            items()
                .iter()
                .position(|i| *i == Item::Option("frame_rate"))
                .unwrap(),
        );
        shots.push(("packaged", q.model()));
        for (name, w) in shots {
            let (width, height) = (
                larp_gpu::overlay::prelaunch::WIDTH,
                larp_gpu::overlay::prelaunch::HEIGHT,
            );
            let rgba = larp_gpu::overlay::prelaunch::paint(&w, width, height);
            let mut bytes = Vec::with_capacity(rgba.len() * 4 + 8);
            bytes.extend(width.to_le_bytes());
            bytes.extend(height.to_le_bytes());
            bytes.extend(rgba.iter().flatten());
            std::fs::write(dir.join(format!("{name}.rgba")), bytes).unwrap();
        }
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&e);
    }
}
