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

fn save_prefs(s: &mut State) -> String {
    let Some(path) = s.dir.as_ref().map(|d| d.join(PREFS_FILE)) else {
        return "No folder for the menu's files.".into();
    };
    let new = path.with_extension("toml.new");
    match std::fs::write(&new, s.prefs.text()).and_then(|()| std::fs::rename(&new, &path)) {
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
}
