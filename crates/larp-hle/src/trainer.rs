//! Chocolate Menu: an in-game trainer for single-player (story mode) play,
//! drawn by the layer's overlay at a side of the screen
//! (`larp_gpu::overlay::show_at_side`). Closed at the start; opened and
//! closed with a key (F11 by default) or a pad combination (RB + d-pad
//! left), both set on its Settings page. While it is open the title gets
//! no pad or keyboard input.
//!
//! What it does without knowing the game:
//! - game speed: the title's clocks run faster or slower ([`clock`]),
//!   also as the Fun page's bullet time and fast forward;
//! - the Money and Time pages: the cash and the in-game hour, found by a
//!   guided search the player narrows, then set, added to or locked
//!   ([`finder`]);
//! - the layer's frame-rate cap and upscaler (through the settings file,
//!   as the F10 menu sets them) and its performance panel (F9's);
//! - a memory tool over the title's memory: search for a value and narrow
//!   the search, see and write an address, freeze it, view memory
//!   ([`memory`]);
//! - its own settings saved and loaded (`chocolate-menu.toml`, [`prefs`]).
//!
//! What needs the game: every cheat of the Player, Vehicle, World and
//! Weapons and Fun pages comes from `cheats.toml` ([`cheats`]), written beside the
//! layer's settings file with placeholder entries the first time the menu
//! runs. Online play is not a part of it: nothing here talks to a network.

mod banner;
mod cheats;
pub(crate) mod clock;
mod engine;
mod finder;
mod memory;
mod menu;
mod prefs;
mod rtpage;
mod toml;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use cheats::{Effect, Kind, Num, Type};
pub use menu::{Pad, Taken, input};
use prefs::Prefs;

/// The menu's version, shown in its footer.
pub const VERSION: &str = "0.4";

/// An entry of the cheat file as this run has it.
#[derive(Debug, Clone, Default)]
struct Live {
    on: bool,
    /// A value entry's number.
    value: Option<Num>,
    /// Where its address starts, once worked out (the image does not
    /// move); the error, if it could not be.
    start: Option<Result<u64, String>>,
    /// The bytes a toggle replaced, and where.
    original: Option<(u64, Vec<u8>)>,
}

struct State {
    /// Where the menu's files are (beside the layer's settings file).
    dir: Option<PathBuf>,
    prefs: Prefs,
    /// As last saved or loaded.
    saved: Prefs,
    file: cheats::File,
    /// What the menu says of the cheat file.
    file_note: String,
    live: Vec<Live>,
    menu: menu::Menu,
    /// The picture at the top: the player's (`chocolate-menu-banner.png`)
    /// or Chocolate's; whether it is the player's.
    banner: Arc<larp_gpu::overlay::Image>,
    own_banner: bool,
}

impl State {
    fn new() -> State {
        State {
            dir: None,
            prefs: Prefs::default(),
            saved: Prefs::default(),
            file: cheats::File::default(),
            file_note: "no cheat file read yet".into(),
            live: Vec::new(),
            menu: menu::Menu::default(),
            banner: banner::chocolate(),
            own_banner: false,
        }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

const PREFS_FILE: &str = "chocolate-menu.toml";
const CHEATS_FILE: &str = "cheats.toml";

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

/// Reads the menu's settings and the cheat file from `dir` (the folder of
/// the layer's settings file), writing the cheat file's template there if
/// there is none. Call before the title runs.
pub fn load(dir: &Path) {
    let mut s = State::new();
    s.dir = Some(dir.to_owned());
    let note = load_prefs(&mut s);
    if s.prefs.keep_speed && s.prefs.speed != 1.0 {
        clock::set_speed(s.prefs.speed);
    }
    read_cheats(&mut s);
    match banner::from_file(&dir.join(banner::FILE)) {
        Ok(Some(own)) => {
            println!("menu           banner: {} ({} x {})", banner::FILE, own.width, own.height);
            s.banner = own;
            s.own_banner = true;
        }
        Ok(None) => {}
        Err(e) => println!("menu           banner: {} not used ({e}); Chocolate's is shown", banner::FILE),
    }
    println!(
        "menu           Chocolate Menu {VERSION}: {} or {} on a pad opens it; {note}; {}",
        s.prefs.key_name(),
        s.prefs.combo_name(),
        s.file_note
    );
    *state() = Some(s);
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

/// (Re)reads the cheat file: its entries that are on turned off first.
fn read_cheats(s: &mut State) {
    cheats_off(s);
    s.live.clear();
    s.file = cheats::File::default();
    let Some(path) = s.dir.as_ref().map(|d| d.join(CHEATS_FILE)) else {
        s.file_note = "no folder for the cheat file".into();
        return;
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Err(e) = std::fs::write(&path, cheats::TEMPLATE) {
                tracing::warn!("menu: {} not written ({e})", path.display());
            } else {
                println!("menu           {} written with its placeholder entries", path.display());
            }
            cheats::TEMPLATE.to_owned()
        }
        Err(e) => {
            s.file_note = format!("{} not read ({e})", path.display());
            return;
        }
    };
    match cheats::parse(&text) {
        Ok(file) => {
            // Entries of this version's template the file lacks (one written
            // by an older Chocolate) are listed too, as placeholders.
            let file = cheats::with_template(file);
            let set_up = file.cheats.iter().filter(|c| c.enabled).count();
            s.file_note = format!(
                "{CHEATS_FILE}: {} entries, {set_up} set up{}",
                file.cheats.len(),
                if file.problems.is_empty() { String::new() } else { format!(", {} left out (see the log)", file.problems.len()) }
            );
            for p in &file.problems {
                tracing::warn!("menu: {}: {p}", path.display());
            }
            s.live = file
                .cheats
                .iter()
                .map(|c| Live {
                    value: match c.effect {
                        Effect::Number { default, .. } => Some(default),
                        _ => None,
                    },
                    ..Live::default()
                })
                .collect();
            s.file = file;
        }
        Err(e) => {
            s.file_note = format!("{CHEATS_FILE} is not read: {e}");
            tracing::warn!("menu: {}: {e}", path.display());
        }
    }
}

/// Where cheat `i`'s address is now.
fn address(s: &mut State, i: usize) -> Result<u64, String> {
    let c = &s.file.cheats[i];
    let place = match &c.effect {
        Effect::Write { at, .. } | Effect::Number { at, .. } | Effect::Call { at, .. } => at,
        Effect::None => return Err("not set up in cheats.toml".into()),
    };
    let start = match &s.live[i].start {
        Some(Ok(a)) => *a,
        _ => {
            let found = memory::start(&place.start, s.file.natives.as_ref());
            // A title not started yet is tried again next time.
            if found.is_ok() || crate::runtime::main_image().is_some() {
                s.live[i].start = Some(found.clone());
            }
            found?
        }
    };
    memory::follow(start, &place.pointers)
}

/// Switches toggle `i` on or off, does button `i`, or writes value `i`;
/// what happened, for the menu's note line.
fn act(s: &mut State, i: usize, on: bool) -> String {
    let c = s.file.cheats[i].clone();
    if !c.enabled {
        return format!("{}: not set up yet (cheats.toml needs its address).", c.name);
    }
    let at = match address(s, i) {
        Ok(a) => a,
        Err(e) => return format!("{}: {e}", c.name),
    };
    match &c.effect {
        Effect::Write { on: bytes, off, freeze, .. } if c.kind == Kind::Toggle => {
            if on {
                let mut was = vec![0u8; bytes.len()];
                if !memory::read(at, &mut was) {
                    return format!("{}: {at:#x} cannot be read.", c.name);
                }
                let ok = if *freeze { memory::freeze(&c.id, at, bytes.clone()) } else { memory::write(at, bytes) };
                if !ok {
                    memory::unfreeze(&c.id);
                    return format!("{}: {at:#x} cannot be written.", c.name);
                }
                s.live[i].original = Some((at, was));
                s.live[i].on = true;
                format!("{} on{}.", c.name, if *freeze { " (frozen)" } else { "" })
            } else {
                memory::unfreeze(&c.id);
                s.live[i].on = false;
                let back = match (off, s.live[i].original.take()) {
                    (Some(off), _) => Some((at, off.clone())),
                    (None, Some(original)) => Some(original),
                    (None, None) => None,
                };
                match back {
                    Some((a, b)) if !memory::write(a, &b) => format!("{} off; {a:#x} could not be written back.", c.name),
                    _ => format!("{} off.", c.name),
                }
            }
        }
        Effect::Write { on: bytes, .. } => {
            if memory::write(at, bytes) { format!("{}: done.", c.name) } else { format!("{}: {at:#x} cannot be written.", c.name) }
        }
        Effect::Number { ty, freeze, .. } => {
            let Some(v) = s.live[i].value else { return String::new() };
            let bytes = ty.encode(v).expect("checked when read");
            let ok = if *freeze { memory::freeze(&c.id, at, bytes) } else { memory::write(at, &bytes) };
            if ok { format!("{} set to {v}.", c.name) } else { format!("{}: {at:#x} cannot be written.", c.name) }
        }
        Effect::Call { args, .. } => {
            let a = |n: usize| args.get(n).copied().unwrap_or(0) as u64;
            // SAFETY: none we can give: the file says a function of the
            // title's is there and takes these arguments. Called on the
            // menu's thread (the input poll's).
            let f: extern "system" fn(u64, u64, u64, u64) -> u64 = unsafe { std::mem::transmute(at as usize) };
            let r = f(a(0), a(1), a(2), a(3));
            format!("{}: called, it returned {r:#x}.", c.name)
        }
        Effect::None => String::new(),
    }
}

/// Every cheat that is on switched off (its bytes written back), and
/// every frozen value of the file's let go.
fn cheats_off(s: &mut State) {
    for i in 0..s.live.len() {
        if s.live[i].on {
            act(s, i, false);
        }
        memory::unfreeze(&s.file.cheats[i].id);
    }
}

/// Everything of ours undone: cheats off, nothing frozen, speed 1x.
fn all_off(s: &mut State) {
    cheats_off(s);
    memory::unfreeze_all();
    if clock::speed() != 1.0 {
        clock::set_speed(1.0);
    }
}

/// The value of a number entry, read from the title's memory now.
fn read_value(s: &mut State, i: usize) -> Option<Num> {
    let ty = match s.file.cheats[i].effect {
        Effect::Number { ty, .. } => ty,
        _ => return None,
    };
    let at = address(s, i).ok()?;
    read_typed(at, ty)
}

fn read_typed(at: u64, ty: Type) -> Option<Num> {
    let mut b = [0u8; 8];
    memory::read(at, &mut b[..ty.size()]).then(|| ty.decode(&b)).flatten()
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
    fn first_start_writes_the_template_and_reads_it() {
        let d = folder("template");
        let mut s = State::new();
        s.dir = Some(d.clone());
        read_cheats(&mut s);
        let written = std::fs::read_to_string(d.join(CHEATS_FILE)).unwrap();
        assert_eq!(written, cheats::TEMPLATE);
        assert!(s.file_note.contains("0 set up"), "{}", s.file_note);
        assert_eq!(s.live.len(), s.file.cheats.len());
        // A placeholder does nothing.
        assert!(act(&mut s, 0, true).contains("not set up"));
        assert!(!s.live[0].on);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bad_file_is_reported_not_used() {
        let d = folder("bad");
        std::fs::write(d.join(CHEATS_FILE), "[meta]\nformat = 9\n").unwrap();
        let mut s = State::new();
        s.dir = Some(d.clone());
        read_cheats(&mut s);
        assert!(s.file.cheats.is_empty());
        assert!(s.file_note.contains("format = 1"), "{}", s.file_note);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn prefs_save_and_load() {
        let d = folder("prefs");
        let mut s = State::new();
        s.dir = Some(d.clone());
        assert!(load_prefs(&mut s).contains("defaults"));
        s.prefs.key = 2;
        s.prefs.right = false;
        assert!(save_prefs(&mut s).contains("Saved"));
        let mut t = State::new();
        t.dir = Some(d.clone());
        load_prefs(&mut t);
        assert_eq!(t.prefs, s.prefs);
        assert_eq!(t.prefs.key_name(), "F6");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn toggles_write_and_restore_through_a_pointer() {
        // An entry whose address is found through a pointer: the start is
        // kept as worked out (no image in a test), then followed.
        let target = Box::new(std::sync::atomic::AtomicU32::new(7));
        let holder = Box::new(target.as_ref() as *const _ as u64 - 4);
        let text = "[meta]\nformat = 1\n[[cheat]]\nid = \"t\"\nname = \"T\"\npage = \"player\"\nkind = \"toggle\"\nrva = 0\npointers = [4]\ntype = \"u32\"\non = 99\n\
                    [[cheat]]\nid = \"v\"\nname = \"V\"\npage = \"world\"\nkind = \"value\"\nrva = 0\npointers = [4]\ntype = \"u32\"\nmin = 0\nmax = 500\ndefault = 250\n";
        let mut s = State::new();
        s.file = cheats::parse(text).unwrap();
        s.live = vec![Live::default(); 2];
        s.live[1].value = Some(Num::Int(250));
        for l in &mut s.live {
            l.start = Some(Ok(holder.as_ref() as *const u64 as u64));
        }
        assert_eq!(act(&mut s, 0, true), "T on.");
        assert_eq!(target.load(std::sync::atomic::Ordering::Relaxed), 99);
        assert_eq!(act(&mut s, 0, false), "T off.");
        assert_eq!(target.load(std::sync::atomic::Ordering::Relaxed), 7);
        assert_eq!(act(&mut s, 1, true), "V set to 250.");
        assert_eq!(read_value(&mut s, 1), Some(Num::Int(250)));
        // An address the title has not got: an error, not a crash.
        s.live[0].start = Some(Ok(0x10));
        assert!(act(&mut s, 0, true).contains("cannot be read"));
    }
}
