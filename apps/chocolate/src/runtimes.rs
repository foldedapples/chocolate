//! `chocolate runtimes`: which runtimes are beside `chocolate.exe`
//! (`larp_core::runtimes`), and, with `--load`, whether Windows can load
//! each installed one. It changes nothing: `bin\runtimes.ps1` installs.

use std::path::Path;

use anyhow::{Context, Result};
use larp_core::runtimes::{self, Card, State};

/// Loads `dll` as the game would and says how it went: `Ok` if Windows
/// loaded it, else Windows' error code.
#[cfg(windows)]
fn try_load(dll: &Path) -> std::result::Result<(), u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let wide: Vec<u16> = dll.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated full path. The library's own start-up code
    // runs, which is what is asked for; it is left loaded until the
    // process ends a moment later.
    let handle = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if handle.is_null() {
        // SAFETY: reads the calling thread's last error.
        Err(unsafe { GetLastError() })
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn try_load(_: &Path) -> std::result::Result<(), u32> {
    Err(0)
}

/// What a load that failed usually means, by Windows' error.
fn load_hint(code: u32) -> &'static str {
    match code {
        126 => "a library it needs is missing (for NVIDIA's and AMD's: the card's driver)",
        193 => "not a 64-bit Windows library",
        1114 => "its start-up refused (often: not this card's vendor, or an old driver)",
        _ => "see Windows' error code",
    }
}

pub fn command(load: bool) -> Result<()> {
    let exe = std::env::current_exe().context("where chocolate.exe is")?;
    let bin = exe.parent().context("chocolate.exe has no folder")?;
    println!("Runtimes beside {}", exe.display());
    println!();
    let mut providers = Vec::new();
    for r in runtimes::status(bin) {
        let c = r.component;
        let mut tags = Vec::new();
        if c.optional {
            tags.push("optional");
        }
        if c.card == Card::Nvidia {
            tags.push("NVIDIA cards");
        }
        let tags = if tags.is_empty() { String::new() } else { format!(" ({})", tags.join(", ")) };
        println!("  {:<17}{:<11}{}{tags}", r.state.word(), c.id, c.label);
        match &r.state {
            State::Mismatch(why) => why.iter().for_each(|w| println!("                   {w}")),
            State::Unsupported => println!("                   {}", c.about),
            _ => {}
        }
        if r.state == State::Installed && c.frame_generation {
            providers.push(c.id);
        }
        if load && r.state == State::Installed && c.supported {
            let dll = r.folder.join(c.loads);
            match try_load(&dll) {
                Ok(()) => println!("                   loads: yes ({})", c.loads),
                Err(code) => println!("                   loads: NO, Windows error {code}: {} ({})", load_hint(code), dll.display()),
            }
        }
    }
    println!();
    println!("Installed means the files are there and are the pinned ones. A feature is");
    println!("active only when the game's log says so (its DLSS, FSR, Streamline and frame");
    println!("generation lines) and the F11 menu's Runtimes page marks it loaded.");
    if providers.len() > 1 {
        println!("Frame generation providers installed: {}. One is used at a time: the F10", providers.join(", "));
        println!("menu's frame generator (off by default) chooses.");
    }
    println!();
    println!("Install or repair: runtimes.cmd, or");
    println!("  powershell -ExecutionPolicy Bypass -File \"{}\" -Action All", bin.join("runtimes.ps1").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_errors_are_explained() {
        assert!(load_hint(126).contains("driver"));
        assert!(load_hint(193).contains("64-bit"));
        assert_eq!(load_hint(5), "see Windows' error code");
    }
}
