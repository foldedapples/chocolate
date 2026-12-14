//! Chocolate Menu: the built-in trainer for offline story-mode play,
//! drawn by the layer's overlay at a side of the screen
//! (`larp_gpu::overlay::side`). Closed at the start; opened and
//! closed with a key (F11 by default) or a pad combination (RB + d-pad
//! left), both set on its Settings page. While it is open the title gets
//! no pad or keyboard input.
//!
//! Its actions drive the game through the vendored trainer engine
//! ([`engine`]), which runs them on the game's own main thread; the ones
//! with something to read back are reported done only when the game's
//! state says so ([`actions`]). It needs no cheat file, no address typed
//! and no search of the game's memory: the engine knows one game build and
//! says so when the game is another.
//!
//! Apart from the game it sets the game speed (the title's clocks,
//! [`clock`]), the layer's frame-rate cap and upscaler (through the
//! settings file, as the F10 menu sets them), and shows the mods loaded
//! and the runtimes installed. Its own settings and favorites are kept in
//! `chocolate-menu.toml` ([`prefs`]).
//!
//! Online play is not a part of it: the layer answers the game as a
//! console with no network (`modules::xnetworking`), and nothing here
//! talks to one.

mod actions;
mod banner;
pub(crate) mod clock;
mod engine;
mod json;
mod menu;
mod packs;
mod pads;
mod prefs;
mod rtpage;
mod toml;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub use menu::{PADS, Pad, Prompts, Taken, input, is_open};
pub use packs::{Report as PackReport, check as check_pack};
use prefs::Prefs;

/// The menu's version, shown in its footer.
pub const VERSION: &str = "0.6";

struct State {
    /// Where the menu's files are (beside the layer's settings file).
    dir: Option<PathBuf>,
    prefs: Prefs,
    /// As last saved or loaded.
    saved: Prefs,
    menu: menu::Menu,
    /// The player's own picture for the header (`chocolate-menu-banner.png`).
    banner: Option<Arc<larp_gpu::overlay::Image>>,
}

impl State {
    fn new() -> State {
        State { dir: None, prefs: Prefs::default(), saved: Prefs::default(), menu: menu::Menu::default(), banner: None }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

const PREFS_FILE: &str = "chocolate-menu.toml";

/// How a mod of the `mods` folders fared, for the menu's Mods page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModState {
    Loaded,
    /// Windows' error code.
    Failed(u32),
    /// Left to the plugin host named, which loads it itself.
    LeftToHost(String),
}

/// A mod the loader saw: its name, its file, how it fared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModEntry {
    pub name: String,
    pub path: String,
    pub state: ModState,
}

static MODS: Mutex<Vec<ModEntry>> = Mutex::new(Vec::new());
static MOD_FOLDERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The loader says how a mod fared (Chocolate's `mods` loader).
pub fn note_mod(name: &str, path: &str, state: ModState) {
    MODS.lock().unwrap_or_else(|e| e.into_inner()).push(ModEntry { name: name.into(), path: path.into(), state });
}

/// The folders the loader looks in, the first the one to use.
pub fn note_mod_folders(folders: Vec<String>) {
    *MOD_FOLDERS.lock().unwrap_or_else(|e| e.into_inner()) = folders;
}

fn mods() -> Vec<ModEntry> {
    MODS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn mod_folders() -> Vec<String> {
    MOD_FOLDERS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Reads the menu's settings from `dir` (the folder of the layer's
/// settings file). Call before the title runs.
pub fn load(dir: &Path) {
    let mut s = State::new();
    s.dir = Some(dir.to_owned());
    let note = load_prefs(&mut s);
    if s.prefs.keep_speed && s.prefs.speed != 1.0 {
        set_speed(s.prefs.speed);
    }
    match banner::from_file(&dir.join(banner::FILE)) {
        Ok(Some(own)) => {
            println!("menu           banner: {} ({} x {})", banner::FILE, own.width, own.height);
            s.banner = Some(own);
        }
        Ok(None) => {}
        Err(e) => println!("menu           banner: {} not used ({e}); the menu's own header is shown", banner::FILE),
    }
    println!("menu           Chocolate Menu {VERSION}: {} opens it, or on a pad {} (PlayStation: {}); {note}", s.prefs.key_name(), s.prefs.shortcut_name(false), s.prefs.shortcut_name(true));
    let packs = packs_dir();
    menu::packs_folder(&mut s, packs.clone());
    match &packs {
        Some(dir) => {
            let (all, good) = menu::packs_found(&s);
            println!("menu           community packs: {good} of {all} usable in {}", dir.display());
        }
        None => println!("menu           community packs: no folder of this user's was found"),
    }
    *state() = Some(s);
}

/// The menu-file key of the switch for the menu at every start, which the
/// F10 menu's start rows and the window before the game set.
pub const SETTING: &str = "chocolate_menu";

/// Where this start's answer to "Chocolate Menu on?" came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WantedBy {
    /// `chocolate.exe run ... --menu on|off`.
    CommandLine,
    /// `chocolate_menu` in the menu's file (or this session's choice in the
    /// window before the game).
    Setting,
    /// Neither: on, as it always was.
    Default,
}

/// Whether Chocolate Menu runs this session: the command line's
/// `--menu on|off` first, then the saved [`SETTING`], else on. When off,
/// the run does not [`load`] it: its input poll then finds no state and
/// gives the title everything (the shortcut does nothing), the engine's
/// hooks and threads (which start with the menu's first opening) never
/// start, and nothing is painted at the side.
pub fn wanted(command_line: Option<bool>, setting: Option<bool>) -> (bool, WantedBy) {
    match (command_line, setting) {
        (Some(on), _) => (on, WantedBy::CommandLine),
        (None, Some(on)) => (on, WantedBy::Setting),
        (None, None) => (true, WantedBy::Default),
    }
}

/// The community packs' folder: `%LOCALAPPDATA%\chocolate\packs`, the
/// same whether the game was started from the zip or from a launcher
/// (which give the layer different data folders), and not under the
/// runner's own files, which an update replaces.
pub fn packs_dir() -> Option<PathBuf> {
    larp_core::config::shared_dir("packs").ok()
}

/// The menu's settings from its file; what it says of them.
fn load_prefs(s: &mut State) -> String {
    let Some(path) = s.dir.as_ref().map(|d| d.join(PREFS_FILE)) else {
        return "no folder for the menu's files".into();
    };
    match std::fs::read_to_string(&path) {
        // A file that does not parse at all is moved aside, so the next save
        // (from the defaults) does not overwrite the favorites in it.
        Ok(text) if toml::parse(&text).is_err() => {
            let (p, wrong) = Prefs::parse(&text);
            let kept = set_aside(&path);
            for w in &wrong {
                tracing::warn!("menu: {} {w}", path.display());
            }
            s.prefs = p.clone();
            s.saved = p;
            match kept {
                Ok(bad) => {
                    tracing::warn!("menu: {} does not read, kept as {} and the defaults used", path.display(), bad.display());
                    format!("its settings at their defaults ({} did not read; kept as {})", path.display(), bad.display())
                }
                Err(e) => {
                    tracing::warn!("menu: {} does not read and could not be kept aside ({e})", path.display());
                    format!("its settings at their defaults ({} did not read)", path.display())
                }
            }
        }
        Ok(text) => {
            let (p, wrong) = Prefs::parse(&text);
            for w in &wrong {
                tracing::warn!("menu: {} {w}, the default is used", path.display());
            }
            s.prefs = p.clone();
            s.saved = p;
            format!("settings from {}", path.display())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "its settings at their defaults".into(),
        Err(e) => {
            tracing::warn!("menu: {} not read ({e})", path.display());
            "its settings at their defaults".into()
        }
    }
}

/// Moves the settings file at `path` aside to the first free of
/// `<name>.bad`, `<name>.bad.1` … `<name>.bad.9` (the last is reused);
/// where it went.
fn set_aside(path: &std::path::Path) -> std::io::Result<PathBuf> {
    let mut name = path.as_os_str().to_owned();
    name.push(".bad");
    let first = PathBuf::from(name);
    let to = std::iter::once(first.clone())
        .chain((1..=9).map(|n| first.with_extension(format!("bad.{n}"))))
        .find(|p| !p.exists())
        .unwrap_or_else(|| first.with_extension("bad.9"));
    std::fs::rename(path, &to)?;
    Ok(to)
}

fn save_prefs(s: &mut State) -> String {
    let Some(path) = s.dir.as_ref().map(|d| d.join(PREFS_FILE)) else {
        return "No folder for the menu's files.".into();
    };
    let new = path.with_extension("toml.new");
    // Flushed before the rename: a power cut leaves the old file or the new one, never an empty one.
    let written = std::fs::File::create(&new).and_then(|mut f| {
        use std::io::Write;
        f.write_all(s.prefs.text().as_bytes())?;
        f.sync_all()
    });
    match written.and_then(|()| std::fs::rename(&new, &path)) {
        Ok(()) => {
            s.saved = s.prefs.clone();
            format!("Saved to {PREFS_FILE}.")
        }
        Err(e) => format!("Not saved: {e}."),
    }
}

/// The menu's own switched off: game speed 1x.
/// The game's speed as the menu sets and reads it. In this crate's tests
/// the menu has a rate of its own, per thread: the process's clocks are
/// one test's to change (`clock::tests`), and a menu test that ran beside
/// it would change the rate it measures.
#[cfg(not(test))]
fn set_speed(rate: f64) {
    clock::set_speed(rate);
}

#[cfg(not(test))]
fn speed() -> f64 {
    clock::speed()
}

#[cfg(test)]
thread_local! {
    static TEST_SPEED: std::cell::Cell<f64> = const { std::cell::Cell::new(1.0) };
}

#[cfg(test)]
fn set_speed(rate: f64) {
    TEST_SPEED.with(|s| s.set(if rate.is_finite() { rate.clamp(clock::SLOWEST, clock::FASTEST) } else { 1.0 }));
}

#[cfg(test)]
fn speed() -> f64 {
    TEST_SPEED.with(std::cell::Cell::get)
}

fn all_off() {
    if speed() != 1.0 {
        set_speed(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own under the system's temporary folder.
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chocolate-menu-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_command_line_then_the_setting_decide_and_the_menu_is_on_by_default() {
        use WantedBy::*;
        assert_eq!(wanted(None, None), (true, Default));
        assert_eq!(wanted(None, Some(false)), (false, Setting));
        assert_eq!(wanted(None, Some(true)), (true, Setting));
        // `--menu` wins over the saved setting, either way.
        assert_eq!(wanted(Some(true), Some(false)), (true, CommandLine));
        assert_eq!(wanted(Some(false), Some(true)), (false, CommandLine));
        assert_eq!(wanted(Some(false), None), (false, CommandLine));
    }

    /// Off, the run never loads the menu: a poll of the input then takes
    /// nothing (the shortcut key reaches no menu) and it stays shut. (No
    /// test of this crate loads the menu: the process's state stays empty.)
    #[test]
    fn a_menu_that_was_not_loaded_takes_no_input() {
        let mut pads: [Option<Pad>; PADS] = [None; PADS];
        let f11 = 0x7A;
        let taken = input(&[f11], &mut pads, Prompts::Keyboard);
        assert_eq!(taken, Taken::default());
        assert!(!is_open());
    }

    #[test]
    fn prefs_save_and_load() {
        let d = folder("prefs");
        let mut s = State::new();
        s.dir = Some(d.clone());
        assert!(load_prefs(&mut s).contains("defaults"));
        s.prefs.key = 2;
        s.prefs.right = false;
        s.prefs.deposit = 2_500;
        s.prefs.favorites.push(prefs::Fav { kind: prefs::FavKind::Vehicle, key: 0xC0, name: "Bravado Coupe".into() });
        assert!(save_prefs(&mut s).contains("Saved"));
        let mut t = State::new();
        t.dir = Some(d.clone());
        load_prefs(&mut t);
        assert_eq!(t.prefs, s.prefs);
        assert_eq!(t.prefs.key_name(), "F6");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A file that does not parse is moved aside before anything is saved
    /// over it, so the favorites in it can be recovered.
    #[test]
    fn a_settings_file_that_does_not_read_is_kept_aside() {
        let d = folder("bad-prefs");
        let file = d.join(PREFS_FILE);
        let broken = "favorites = [ { kind = \"vehicle\", key = 192, name = \"Bravado\" }\nopen_key = ";
        std::fs::write(&file, broken).unwrap();
        let mut s = State::new();
        s.dir = Some(d.clone());
        let said = load_prefs(&mut s);
        assert!(said.contains("did not read"), "{said}");
        assert!(!file.exists());
        let mut bad = file.as_os_str().to_owned();
        bad.push(".bad");
        assert_eq!(std::fs::read_to_string(PathBuf::from(&bad)).unwrap(), broken);
        s.prefs.key = 2;
        assert!(save_prefs(&mut s).contains("Saved"));
        assert_eq!(std::fs::read_to_string(PathBuf::from(&bad)).unwrap(), broken);
        // A second bad file goes beside the first, not over it.
        std::fs::write(&file, broken).unwrap();
        load_prefs(&mut s);
        assert!(file.with_extension("toml.bad.1").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
