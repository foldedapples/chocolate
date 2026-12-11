//! The menu's Runtimes page: which of the runtimes beside `chocolate.exe`
//! are installed (`larp_core::runtimes`), which this run has loaded, and
//! the installer (`bin\runtimes.ps1`) started in a window of its own.
//!
//! Files are hashed on a thread of the page's own, once each time the page
//! is opened or the list is refreshed: the DLSS and FSR libraries are tens
//! of megabytes, and the menu's thread is the game's input poll.

use std::path::PathBuf;
use std::sync::Mutex;

use larp_core::runtimes::{self, Card, State};

/// A runtime as the page shows it.
#[derive(Debug, Clone)]
pub(super) struct Line {
    pub id: &'static str,
    pub label: &'static str,
    /// Installed, Missing, Version mismatch or Unsupported.
    pub state: &'static str,
    /// Its library is in this process: the feature's files are in use.
    pub loaded: bool,
    pub about: String,
    /// Whether the installer can do anything for it.
    pub installable: bool,
}

enum Scan {
    Idle,
    Running,
    Done(Vec<Line>),
}

static SCAN: Mutex<Scan> = Mutex::new(Scan::Idle);

fn scan() -> std::sync::MutexGuard<'static, Scan> {
    SCAN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The folder of `chocolate.exe`: where every launcher's start looks.
fn bin() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from))
}

/// Whether a library of this name is loaded in the process.
fn loaded(name: &str) -> bool {
    #[cfg(windows)]
    {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated name; the handle is only compared.
        !unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(wide.as_ptr()) }.is_null()
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        false
    }
}

/// What the page says under a row.
fn about(c: &runtimes::Component, state: &State, loaded: bool) -> String {
    let card = if c.card == Card::Nvidia { " NVIDIA cards only." } else { "" };
    let use_now = match (state, loaded, c.supported) {
        (_, true, _) => " Loaded in this run.",
        (State::Installed, false, true) if c.frame_generation => " Installed, not loaded: frame generation is off or another provider is chosen.",
        (State::Installed, false, true) => " Installed, not loaded in this run (the feature is off, or not reached yet).",
        _ => "",
    };
    let wrong = match state {
        State::Mismatch(why) => format!(" {}.", why.join("; ")),
        _ => String::new(),
    };
    format!("{}{card}{use_now}{wrong}", c.about)
}

fn lines(bin: &std::path::Path) -> Vec<Line> {
    runtimes::status(bin)
        .into_iter()
        .map(|r| {
            let c = r.component;
            let loaded = loaded(c.loads);
            Line {
                id: c.id,
                label: c.label,
                state: r.state.word(),
                loaded,
                about: about(c, &r.state, loaded),
                installable: c.supported && r.state != State::Installed,
            }
        })
        .collect()
}

/// Starts hashing the files again (the page was opened, or asked to).
pub(super) fn refresh() {
    let mut s = scan();
    if matches!(*s, Scan::Running) {
        return;
    }
    let Some(bin) = bin() else { return };
    *s = Scan::Running;
    drop(s);
    let spawned = std::thread::Builder::new().name("menu: runtime files".into()).spawn(move || {
        let found = lines(&bin);
        *scan() = Scan::Done(found);
    });
    if spawned.is_err() {
        *scan() = Scan::Idle;
    }
}

/// The lines as last hashed; `None` while the first hashing runs.
pub(super) fn current() -> Option<Vec<Line>> {
    match &*scan() {
        Scan::Done(lines) => Some(lines.clone()),
        _ => None,
    }
}

/// Starts the installer in a console window of its own (it downloads, the
/// game does not): `what` is `-Action All` or a repair of one runtime.
/// Files this run has loaded cannot be replaced until the game is closed;
/// the installer says so and puts back what was there.
pub(super) fn installer(component: Option<&str>) -> String {
    let Some(bin) = bin() else { return "The folder of chocolate.exe is not known.".into() };
    let script = bin.join("runtimes.ps1");
    if !script.is_file() {
        return format!("No runtimes.ps1 in {}: copy bin\\runtimes.ps1 and runtimes.json from the Chocolate zip there.", bin.display());
    }
    let mut command = std::process::Command::new("powershell.exe");
    command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-NoExit", "-File"]).arg(&script);
    match component {
        Some(id) => command.args(["-Action", "Repair", "-Components", id]),
        None => command.args(["-Action", "All"]),
    };
    command.arg("-Destination").arg(&bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_CONSOLE: a window of its own, not the game's console.
        command.creation_flags(0x10);
    }
    match command.spawn() {
        Ok(_) => "The installer opened in its own window (Alt+Tab). What it installs is used from the next start.".into(),
        Err(e) => format!("The installer did not start ({e}). Run runtimes.cmd from the chocolate-next folder."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_say_installed_apart_from_in_use() {
        let c = runtimes::COMPONENTS.iter().find(|c| c.id == "Streamline").unwrap();
        let installed = about(c, &State::Installed, false);
        assert!(installed.contains("Installed, not loaded: frame generation is off"), "{installed}");
        assert!(installed.contains("NVIDIA cards only."), "{installed}");
        assert!(about(c, &State::Installed, true).contains("Loaded in this run."));
        let wrong = about(c, &State::Mismatch(vec!["sl.common.dll: missing".into()]), false);
        assert!(wrong.ends_with(" sl.common.dll: missing."), "{wrong}");
        // A folder with nothing in it: nothing installed, and what has a
        // backend can be installed (VODKA's renderer has XeSS).
        let dir = std::env::temp_dir().join(format!("larp menu runtimes {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rows = lines(&dir);
        assert_eq!(rows.len(), runtimes::COMPONENTS.len());
        assert!(rows.iter().all(|r| r.state != "Installed" && !r.loaded));
        let xess = rows.iter().find(|r| r.id == "XeSS").unwrap();
        assert_eq!((xess.state, xess.installable), ("Missing", true));
        let dlss = rows.iter().find(|r| r.id == "DLSS").unwrap();
        assert_eq!((dlss.state, dlss.installable), ("Missing", true));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
