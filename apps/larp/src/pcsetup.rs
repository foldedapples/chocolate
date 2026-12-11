//! `chocolate-next pc-setup`: what on this PC stands between it and a good run,
//! what is in force, and the fixes. One check a line: the game's files,
//! the card and its driver, memory for the console profile, free space for
//! the caches, the runtimes (`larp_core::runtimes`, the installer's own
//! list), the shader replacements in force and any that are not this
//! build's, frame generation, NVIDIA's shader heap, the card Windows gives
//! the program, hardware scheduling, and programs known to fight the game.
//!
//! The checks and their thresholds follow VODKA's launcher
//! (`launcher/src-tauri/src/pcsetup.rs`, v0.5.5, GPL-3.0-or-later), reworked
//! for Chocolate: nothing here deletes files (a folder of someone's shaders
//! is reported, never cleaned), and a change outside chocolate-next's own folder
//! is made only by `--apply <id>` after the person says yes to the exact
//! change ([`approved`]).
//!
//! chocolate-next carries Chocolate's copy (Chocolate `main`, `apps/chocolate/src/pcsetup.rs`), with the
//! program named chocolate-next.exe and VODKA's own `nvprofile` command for the NVIDIA heap fix.
//!
//! Everything that decides is a function of [`Facts`], so it is tested
//! without the PC; [`gather`] reads the PC.

#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use larp_core::runtimes::{self, Card, State};
use larp_gpu::hwinfo::{self, Vendor};

include!(concat!(env!("OUT_DIR"), "/shipped_shaders.rs"));

/// How a check stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// Something to fix or to look at.
    Fix,
    /// The game will not start or run right until it is fixed.
    Bad,
    Info,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Fix => "fix",
            Status::Bad => "BAD",
            Status::Info => "info",
        }
    }
}

/// A change `--apply` can make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What exactly is changed, in words a person can say yes to.
    pub what: String,
    /// Outside Chocolate's folder (Windows or driver settings).
    pub system_wide: bool,
    /// Needs an administrator's approval (one Windows prompt).
    pub admin: bool,
    /// Takes effect after Windows restarts.
    pub reboot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub detail: String,
    /// What is in force now, when that is not the same as "fine".
    pub active: Option<String>,
    /// The fix `--apply <id>` makes; `None` when it is the person's to do.
    pub change: Option<Change>,
}

fn check(id: &'static str, title: &'static str, status: Status, detail: impl Into<String>) -> Check {
    Check { id, title, status, detail: detail.into(), active: None, change: None }
}

/// What the checks are made from.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub gpu: String,
    pub vendor: Option<Vendor>,
    pub vram_mb: u64,
    pub ram_gb: u64,
    /// The user-mode driver version (`hwinfo::driver_and_cards`).
    pub driver: Option<u64>,
    pub cards: usize,
    /// The folder of `chocolate-next.exe`.
    pub bin: PathBuf,
    /// `game_exe` of `options.ini`, else `LARP_GAME_DIR`.
    pub game: Option<PathBuf>,
    /// Size of `data\ttdb\graphics\ttdb_graphics.ttpf`, when it is there.
    pub ttdb_size: Option<u64>,
    pub game_exe_there: bool,
    pub appdata_there: bool,
    /// Free GiB on the drive of the caches.
    pub free_gb: Option<u64>,
    /// `LARP_SHADER_REPLACE`, when set.
    pub shader_override: Option<String>,
    /// Files in `bin\shader-replace`, relative (`heap-2097152\x.compute.dxil`).
    pub shader_files: Vec<String>,
    /// The runtimes: id, label, optional, NVIDIA only, frame generation, state.
    pub runtimes: Vec<(&'static str, &'static str, bool, bool, bool, State)>,
    /// NVIDIA's effective shader heap: `Some(None)` is the driver's default.
    pub nv_heap: Option<Option<u32>>,
    /// `HwSchMode` (2: hardware scheduling on).
    pub hags: Option<u32>,
    /// The per-program GPU preference Windows keeps for `chocolate-next.exe`.
    pub gpu_pref: Option<String>,
    /// Running programs, lower case.
    pub processes: Vec<String>,
}

/// The size of the texture database the title asserts on when it is cut short.
const TTDB_SIZE: u64 = 34_411_776;
/// The oldest NVIDIA driver without the known resets (VODKA's floor).
const MIN_NVIDIA: (u32, u32) = (572, 16);
/// Cards up to this much memory start as Series S (`docs/recommended-settings.md`).
const SERIES_S_MB: u64 = 8704;
const MIN_FREE_GB: u64 = 20;
const MIN_RAM_GB: u64 = 16;

const REMAPPERS: &[(&str, &str)] = &[
    ("ds4windows.exe", "DS4Windows"),
    ("dsx.exe", "DSX"),
    ("rewasd.exe", "reWASD"),
    ("x360ce.exe", "x360ce"),
    ("joytokey.exe", "JoyToKey"),
    ("antimicrox.exe", "AntiMicroX"),
];
const OVERLAYS: &[(&str, &str)] = &[("rtss.exe", "RivaTuner Statistics Server"), ("msiafterburner.exe", "MSI Afterburner")];

fn game(f: &Facts) -> Check {
    let title = "Game files";
    let Some(exe) = &f.game else {
        return check("game", title, Status::Bad, "No game set: run configure.cmd and give it the game's folder.");
    };
    let mut missing = Vec::new();
    if !f.game_exe_there {
        missing.push(format!("{} itself", exe.display()));
    }
    if !f.appdata_there {
        missing.push("appdata0.rpf beside it".to_owned());
    }
    match f.ttdb_size {
        None => missing.push(r"data\ttdb\graphics\ttdb_graphics.ttpf".to_owned()),
        Some(n) if n != TTDB_SIZE => {
            missing.push(format!(r"a whole data\ttdb\graphics\ttdb_graphics.ttpf (it is {n} bytes, not {TTDB_SIZE})"))
        }
        Some(_) => {}
    }
    if missing.is_empty() {
        let mut c = check("game", title, Status::Ok, "The files the title checks at start are there.");
        c.active = Some(exe.display().to_string());
        c
    } else {
        check("game", title, Status::Bad, format!("Missing: {}. Copy the game's files again.", missing.join("; ")))
    }
}

fn card(f: &Facts) -> Check {
    let title = "Graphics card";
    let Some(vendor) = f.vendor.filter(|_| !f.gpu.is_empty()) else {
        return check("gpu", title, Status::Info, "Could not be read.");
    };
    let name = format!("{}, {} MiB of its own memory", f.gpu, f.vram_mb);
    match vendor {
        Vendor::Nvidia => check("gpu", title, Status::Ok, name),
        Vendor::Amd => check("gpu", title, Status::Info, format!("{name}. Runs with LarpCity's AMD paths; tested far less than NVIDIA.")),
        Vendor::Intel | Vendor::Other => check("gpu", title, Status::Fix, format!("{name}. Not a card Chocolate is tested on.")),
    }
}

fn driver(f: &Facts) -> Option<Check> {
    let umd = f.driver?;
    let title = "Graphics driver";
    if f.vendor != Some(Vendor::Nvidia) {
        return Some(check("driver", title, Status::Info, format!("Version {}.", hwinfo::driver_text(umd))));
    }
    let (major, minor) = hwinfo::nvidia_driver(umd);
    Some(if (major, minor) >= MIN_NVIDIA {
        check("driver", title, Status::Ok, format!("NVIDIA {major}.{minor:02}."))
    } else {
        check(
            "driver",
            title,
            Status::Fix,
            format!("NVIDIA {major}.{minor:02}: older than {}.{:02}. Update it from nvidia.com for DLSS 4 and fewer device resets.", MIN_NVIDIA.0, MIN_NVIDIA.1),
        )
    })
}

fn memory(f: &Facts) -> Check {
    let title = "Memory for the console profile";
    let mut notes = Vec::new();
    let mut status = Status::Ok;
    if f.vram_mb > 0 {
        if f.vram_mb <= SERIES_S_MB {
            notes.push(format!("{} MiB of card memory: play with series-s.cmd (Series X runs out of card memory, 2-12 fps).", f.vram_mb));
        } else {
            notes.push(format!("{} MiB of card memory: series-x.cmd or series-s.cmd.", f.vram_mb));
        }
    }
    if f.ram_gb > 0 {
        if f.ram_gb < MIN_RAM_GB {
            status = Status::Fix;
            notes.push(format!("{} GB of RAM: {MIN_RAM_GB} GB or more is needed; keep the page file system-managed and close other programs.", f.ram_gb));
        } else {
            notes.push(format!("{} GB of RAM.", f.ram_gb));
        }
    }
    if notes.is_empty() {
        return check("memory", title, Status::Info, "Could not be read.");
    }
    check("memory", title, status, notes.join(" "))
}

fn storage(f: &Facts) -> Check {
    let title = "Free space for the caches";
    match f.free_gb {
        None => check("storage", title, Status::Info, "Could not be read."),
        Some(gb) if gb < MIN_FREE_GB => check(
            "storage",
            title,
            Status::Fix,
            format!("{gb} GB free on the caches' drive: keep at least {MIN_FREE_GB} GB free, or set cache_dir in options.ini to another drive."),
        ),
        Some(gb) => check("storage", title, Status::Ok, format!("{gb} GB free on the caches' drive.")),
    }
}

fn runtime_checks(f: &Facts) -> Vec<Check> {
    let mut out = Vec::new();
    let nvidia = f.vendor == Some(Vendor::Nvidia);
    let mut required_bad = Vec::new();
    let mut optional = Vec::new();
    for (id, _label, opt, nv_only, _, state) in &f.runtimes {
        if !opt && *state != State::Installed {
            required_bad.push(format!("{id} ({})", state.word()));
        } else if *opt && (!nv_only || nvidia) {
            optional.push(format!("{id} {}", state.word().to_lowercase()));
        }
    }
    out.push(if required_bad.is_empty() {
        check("runtimes", "Required runtimes", Status::Ok, "The Direct3D 12 runtime and SDL3 are the pinned ones.")
    } else {
        check(
            "runtimes",
            "Required runtimes",
            Status::Bad,
            format!("{}. Extract the FULL zip again, or run: runtimes.cmd -Action Repair", required_bad.join(", ")),
        )
    });
    if !optional.is_empty() {
        out.push(check(
            "optional",
            "Optional runtimes",
            Status::Info,
            format!("{}. Install what this card can use: runtimes.cmd -Action All", optional.join(", ")),
        ));
    }
    out
}

/// Whether a file in `shader-replace` is this build's: a shipped program's
/// container, views or interface, at the top or in a variant folder.
fn shipped(rel: &str) -> bool {
    let rel = rel.replace('/', "\\").to_ascii_lowercase();
    let name = rel.rsplit('\\').next().unwrap_or(&rel);
    let folder = &rel[..rel.len() - name.len()];
    let variant = matches!(
        folder,
        "" | "heap-2097152\\" | "nvidia-od\\" | "nvidia-od\\heap-2097152\\" | "rt-counts\\" | "rt-counts\\heap-2097152\\"
    );
    let stem = name.strip_suffix(".dxil").or_else(|| name.strip_suffix(".views")).or_else(|| name.strip_suffix(".interface"));
    variant && stem.is_some_and(|s| SHIPPED.binary_search(&s).is_ok())
}

fn shaders(f: &Facts) -> Check {
    let title = "Shader replacements";
    let shipped_folder = f.bin.join("shader-replace");
    if let Some(over) = f.shader_override.as_deref().filter(|v| !matches!(v.trim(), "" | "0" | "off")) {
        let mut c = check(
            "shaders",
            title,
            Status::Fix,
            format!(
                "LARP_SHADER_REPLACE points at {over}: that folder is used instead of this build's {}. Remove the variable unless you mean to test those shaders.",
                shipped_folder.display()
            ),
        );
        c.active = Some(over.to_owned());
        return c;
    }
    let dxil = f.shader_files.iter().filter(|r| r.to_ascii_lowercase().ends_with(".dxil")).count();
    if dxil == 0 {
        return check(
            "shaders",
            title,
            Status::Bad,
            format!("{} has no shaders: extract the whole FULL zip into one folder.", shipped_folder.display()),
        );
    }
    let foreign: Vec<&String> = f.shader_files.iter().filter(|r| !shipped(r)).collect();
    let mut c = if foreign.is_empty() {
        check("shaders", title, Status::Ok, format!("{dxil} of this build's shader files, nothing else."))
    } else {
        let shown: Vec<&str> = foreign.iter().take(5).map(|s| s.as_str()).collect();
        check(
            "shaders",
            title,
            Status::Fix,
            format!(
                "{} file(s) that are not this build's ({}{}). Another pack or an older build mixed in can show a black world or missing draws. Chocolate does not delete them: move them out yourself if they are not yours to keep.",
                foreign.len(),
                shown.join(", "),
                if foreign.len() > shown.len() { ", ..." } else { "" }
            ),
        )
    };
    c.active = Some(shipped_folder.display().to_string());
    c
}

/// An RTX 40 or 50 card, which DLSS frame generation needs.
fn rtx_40_or_later(gpu: &str) -> bool {
    let g = gpu.to_ascii_uppercase();
    ["RTX 40", "RTX 50", "RTX 2000 ADA", "RTX 4000 ADA", "RTX 4500 ADA", "RTX 5000 ADA", "RTX 6000 ADA"].iter().any(|m| g.contains(m))
}

fn frame_generation(f: &Facts) -> Check {
    let title = "DLSS frame generation (optional)";
    let streamline = f.runtimes.iter().any(|r| r.0 == "Streamline" && r.5 == State::Installed);
    let mut missing = Vec::new();
    if f.vendor != Some(Vendor::Nvidia) || !rtx_40_or_later(&f.gpu) {
        return check(
            "framegen",
            title,
            Status::Info,
            "Needs an NVIDIA RTX 40 or 50 card. Other cards: docs/frame-generation.md.",
        );
    }
    if !streamline {
        missing.push("Streamline (runtimes.cmd -Action Repair -Components Streamline)");
    }
    if f.hags != Some(2) {
        missing.push("hardware-accelerated GPU scheduling (pc-setup --apply hags)");
    }
    let note = "Off unless you turn it on in F10. Rendered frames are what the game draws; generated ones are added between them: the F9 panel's frame rate is the rendered one, the window title shows both.";
    if missing.is_empty() {
        check("framegen", title, Status::Ok, format!("Can be used. {note}"))
    } else {
        check("framegen", title, Status::Info, format!("To use it: {}. {note}", missing.join(", ")))
    }
}

fn nv_heap(f: &Facts) -> Option<Check> {
    if f.vendor != Some(Vendor::Nvidia) {
        return None;
    }
    let title = "NVIDIA shader heap";
    let mb = if f.vram_mb > 0 && f.vram_mb <= 10 * 1024 { 1024 } else { 2048 };
    Some(match f.nv_heap {
        None => check("nvprofile", title, Status::Info, "Could not be read."),
        Some(Some(n)) if n >= 1024 => check("nvprofile", title, Status::Ok, format!("{n} MiB for chocolate-next.exe.")),
        Some(n) => Check {
            change: Some(Change {
                what: format!("Set NVIDIA's shader heap setting in the driver profile for chocolate-next.exe (chocolate-next.exe nvprofile; {mb} MiB is the size to expect)."),
                system_wide: true,
                admin: true,
                reboot: false,
            }),
            ..check(
                "nvprofile",
                title,
                Status::Fix,
                format!(
                    "{}: too small, and the usual cause of 0x887A0005 device resets.",
                    n.map_or_else(|| "The driver's default (512 MiB)".to_owned(), |n| format!("{n} MiB"))
                ),
            )
        },
    })
}

fn gpu_preference(f: &Facts) -> Option<Check> {
    if f.cards < 2 {
        return None;
    }
    let title = "Card used for chocolate-next.exe";
    Some(if f.gpu_pref.as_deref().is_some_and(|v| v.contains("GpuPreference=2")) {
        check("gpupref", title, Status::Ok, "Windows runs it on the high-performance card.")
    } else {
        Check {
            change: Some(Change {
                what: format!(
                    "Tell Windows to run {} on the high-performance card (Settings > Display > Graphics; your user only).",
                    f.bin.join("chocolate-next.exe").display()
                ),
                system_wide: true,
                admin: false,
                reboot: false,
            }),
            ..check(
                "gpupref",
                title,
                Status::Fix,
                "This PC has more than one card: Windows may run the game on the slower one (very slow, or crashes).",
            )
        }
    })
}

fn hags(f: &Facts) -> Option<Check> {
    if f.vendor != Some(Vendor::Nvidia) || !rtx_40_or_later(&f.gpu) {
        return None;
    }
    let title = "Hardware-accelerated GPU scheduling";
    Some(if f.hags == Some(2) {
        check("hags", title, Status::Ok, "On.")
    } else {
        Check {
            change: Some(Change {
                what: "Turn on hardware-accelerated GPU scheduling for Windows (HwSchMode = 2); takes effect after a restart.".to_owned(),
                system_wide: true,
                admin: true,
                reboot: true,
            }),
            ..check("hags", title, Status::Info, "Off: DLSS frame generation needs it. Leave it off if you will not use frame generation.")
        }
    })
}

fn running(list: &[(&str, &'static str)], procs: &[String]) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = list.iter().filter(|(exe, _)| procs.iter().any(|p| p == exe)).map(|(_, n)| *n).collect();
    found.dedup();
    found
}

fn programs(f: &Facts) -> Option<Check> {
    let remappers = running(REMAPPERS, &f.processes);
    let overlays = running(OVERLAYS, &f.processes);
    if remappers.is_empty() && overlays.is_empty() {
        return None;
    }
    let mut notes = Vec::new();
    if !remappers.is_empty() {
        notes.push(format!("{}: can swap or double pad buttons; Chocolate reads Xbox and PlayStation pads itself.", remappers.join(", ")));
    }
    if !overlays.is_empty() {
        notes.push(format!("{}: its overlay can cost frames or crash frame generation.", overlays.join(", ")));
    }
    Some(check("programs", "Programs running", Status::Fix, format!("{} Close them while playing if you have problems.", notes.join(" "))))
}

/// Every check, in the order they are shown.
pub fn checks(f: &Facts) -> Vec<Check> {
    let mut out = vec![game(f), card(f)];
    out.extend(driver(f));
    out.push(memory(f));
    out.push(storage(f));
    out.extend(runtime_checks(f));
    out.push(shaders(f));
    out.extend(nv_heap(f));
    out.extend(gpu_preference(f));
    out.push(frame_generation(f));
    out.extend(hags(f));
    out.extend(programs(f));
    out
}

/// `key=value` of an `options.ini` (`;` comments).
fn ini_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with(';') && !l.starts_with('#'))
        .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, v)| v.trim()))
        .filter(|v| !v.is_empty())
}

/// The value of `name` in a `reg query` listing.
fn reg_value(listing: &str, name: &str) -> Option<String> {
    listing.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix(name)?.trim_start();
        let (_kind, value) = rest.split_once(char::is_whitespace)?;
        Some(value.trim().to_owned())
    })
}

fn dword(value: &str) -> Option<u32> {
    u32::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
}

/// The files under `dir`, relative to it, with `\`.
fn files_under(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.path().strip_prefix(dir).ok().map(|r| r.to_string_lossy().replace('/', "\\")))
        .collect();
    out.sort();
    out
}

#[cfg(windows)]
fn run(program: &str, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(program).args(args).creation_flags(0x0800_0000).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(windows)]
fn free_gb(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: a NUL-terminated path; only the first out value is asked for.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free >> 30)
}

const GRAPHICS_KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers";
const GPU_PREFS_KEY: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";

/// Reads this PC. Read-only.
#[cfg(windows)]
pub fn gather(game_arg: Option<PathBuf>) -> Facts {
    let exe = std::env::current_exe().unwrap_or_default();
    let bin = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let options = bin.parent().and_then(|root| std::fs::read_to_string(root.join("options.ini")).ok()).unwrap_or_default();
    let game = game_arg
        .or_else(|| ini_value(&options, "game_exe").map(PathBuf::from))
        .or_else(|| std::env::var_os("LARP_GAME_DIR").map(PathBuf::from))
        .map(|p| if p.is_dir() { p.join("game_scarlett_master.exe") } else { p });
    let game_dir = game.as_ref().and_then(|g| g.parent().map(Path::to_path_buf));
    let hw = hwinfo::detect();
    let (driver, cards) = hwinfo::driver_and_cards();
    let cache = ini_value(&options, "cache_dir").map(PathBuf::from).or_else(|| larp_core::config::shared_dir("cache").ok());
    let anchor = cache.as_deref().and_then(|c| c.ancestors().find(|a| a.exists())).map(Path::to_path_buf);
    let processes = run("tasklist.exe", &["/fo", "csv", "/nh"])
        .map(|t| t.lines().filter_map(|l| l.split(',').next()).map(|n| n.trim_matches('"').to_ascii_lowercase()).collect())
        .unwrap_or_default();
    // chocolate-next: VODKA's `larp_gpu::nvprofile` sets the driver's shader heap bit itself at start and has no
    // read-only query, so the setting is reported as not read here.
    let nv_heap = None;
    Facts {
        gpu: hw.gpu,
        vendor: Some(hw.vendor),
        vram_mb: hw.vram_mb,
        ram_gb: hw.ram_gb,
        driver,
        cards,
        game_exe_there: game.as_deref().is_some_and(Path::is_file),
        appdata_there: game_dir.as_deref().is_some_and(|d| d.join("appdata0.rpf").is_file()),
        ttdb_size: game_dir.as_deref().and_then(|d| std::fs::metadata(d.join(r"data\ttdb\graphics\ttdb_graphics.ttpf")).ok()).map(|m| m.len()),
        game,
        free_gb: anchor.as_deref().and_then(free_gb),
        shader_override: std::env::var("LARP_SHADER_REPLACE").ok(),
        shader_files: files_under(&bin.join("shader-replace")),
        runtimes: runtimes::status(&bin)
            .into_iter()
            .map(|r| {
                let c = r.component;
                (c.id, c.label, c.optional, c.card == Card::Nvidia, c.frame_generation, r.state)
            })
            .collect(),
        nv_heap,
        hags: run("reg.exe", &["query", GRAPHICS_KEY, "/v", "HwSchMode"]).and_then(|t| reg_value(&t, "HwSchMode")).and_then(|v| dword(&v)),
        gpu_pref: run("reg.exe", &["query", GPU_PREFS_KEY, "/v", &exe.to_string_lossy()]).and_then(|t| reg_value(&t, &exe.to_string_lossy())),
        processes,
        bin,
    }
}

/// Whether a change may be made: one inside Chocolate needs nothing more;
/// one outside it needs the person's yes, given with `--approve` (a
/// launcher's own dialog) or typed at the prompt.
pub fn approved(change: &Change, flag: bool, typed: Option<&str>) -> bool {
    !change.system_wide || flag || typed.is_some_and(|t| t.trim().eq_ignore_ascii_case("yes"))
}

fn print(checks: &[Check]) {
    for (head, pick) in [
        ("Needs fixing", &[Status::Bad, Status::Fix][..]),
        ("In force and fine", &[Status::Ok][..]),
        ("For your information", &[Status::Info][..]),
    ] {
        let list: Vec<&Check> = checks.iter().filter(|c| pick.contains(&c.status)).collect();
        if list.is_empty() {
            continue;
        }
        println!("{head}");
        for c in list {
            println!("  [{:<4}] {}: {}", c.status.word(), c.title, c.detail);
            if let Some(active) = &c.active {
                println!("         in force: {active}");
            }
            if let Some(change) = &c.change {
                let mut how = Vec::new();
                if change.admin {
                    how.push("administrator");
                }
                if change.reboot {
                    how.push("restart");
                }
                let how = if how.is_empty() { String::new() } else { format!(" ({})", how.join(", ")) };
                println!("         fix: chocolate-next.exe pc-setup --apply {}{how}", c.id);
            }
        }
        println!();
    }
}

fn json_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The checks as JSON, for a launcher.
pub fn json(checks: &[Check]) -> String {
    let items: Vec<String> = checks
        .iter()
        .map(|c| {
            let change = c.change.as_ref().map_or_else(
                || "null".to_owned(),
                |ch| {
                    format!(
                        "{{\"what\":{},\"systemWide\":{},\"admin\":{},\"reboot\":{}}}",
                        json_text(&ch.what),
                        ch.system_wide,
                        ch.admin,
                        ch.reboot
                    )
                },
            );
            format!(
                "{{\"id\":{},\"title\":{},\"status\":{},\"detail\":{},\"active\":{},\"change\":{change}}}",
                json_text(c.id),
                json_text(c.title),
                json_text(c.status.word()),
                json_text(&c.detail),
                c.active.as_deref().map_or_else(|| "null".to_owned(), json_text),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(windows)]
fn elevated(program: &Path, args: &str) -> Result<()> {
    let script = format!(
        "$p = Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
        program.display().to_string().replace('\'', "''"),
        args.replace('\'', "''")
    );
    let status = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]).status()?;
    if !status.success() {
        bail!("not applied (the administrator prompt was declined, or the change failed)");
    }
    Ok(())
}

#[cfg(windows)]
fn make(id: &str, f: &Facts) -> Result<String> {
    let exe = f.bin.join("chocolate-next.exe");
    match id {
        "nvprofile" => {
            elevated(&exe, "nvprofile")?;
            Ok("NVIDIA's shader heap setting is in chocolate-next.exe's driver profile.".to_owned())
        }
        "gpupref" => {
            let status = std::process::Command::new("reg.exe")
                .args(["add", GPU_PREFS_KEY, "/v", &exe.to_string_lossy(), "/t", "REG_SZ", "/d", "GpuPreference=2;", "/f"])
                .status()?;
            if !status.success() {
                bail!("Windows refused the setting");
            }
            Ok("chocolate-next.exe runs on the high-performance card.".to_owned())
        }
        "hags" => {
            let reg = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join(r"System32\reg.exe");
            elevated(&reg, &format!("add {GRAPHICS_KEY} /v HwSchMode /t REG_DWORD /d 2 /f"))?;
            Ok("Hardware-accelerated GPU scheduling is on after Windows restarts.".to_owned())
        }
        other => bail!("{other}: nothing pc-setup changes"),
    }
}

/// `chocolate-next pc-setup`.
#[cfg(windows)]
pub fn command(game: Option<PathBuf>, apply: Option<String>, approve: bool, as_json: bool) -> Result<()> {
    let facts = gather(game);
    let list = checks(&facts);
    let Some(id) = apply else {
        if as_json {
            println!("{}", json(&list));
        } else {
            print(&list);
        }
        return Ok(());
    };
    let Some(c) = list.iter().find(|c| c.id == id) else { bail!("no check named {id}") };
    let Some(change) = &c.change else { bail!("{}: nothing to change ({})", c.title, c.detail) };
    println!("{}", change.what);
    let typed = if change.system_wide && !approve {
        use std::io::Write;
        print!("This changes a setting outside chocolate-next's folder. Type yes to make it: ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).ok();
        Some(line)
    } else {
        None
    };
    if !approved(change, approve, typed.as_deref()) {
        bail!("not changed");
    }
    println!("{}", make(&id, &facts)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nvidia(gpu: &str, vram_mb: u64) -> Facts {
        Facts {
            gpu: gpu.into(),
            vendor: Some(Vendor::Nvidia),
            vram_mb,
            ram_gb: 32,
            driver: Some((32 << 48) | (15 << 16) | 7216),
            cards: 1,
            bin: PathBuf::from(r"C:\Games\Chocolate\bin"),
            game: Some(PathBuf::from(r"E:\Games\Title\game_scarlett_master.exe")),
            ttdb_size: Some(TTDB_SIZE),
            game_exe_there: true,
            appdata_there: true,
            free_gb: Some(200),
            shader_files: SHIPPED.iter().map(|s| format!("{s}.dxil")).collect(),
            runtimes: vec![
                ("D3D12", "D3D12", false, false, false, State::Installed),
                ("SDL3", "SDL3", false, false, false, State::Installed),
                ("Streamline", "Streamline", true, true, true, State::Installed),
            ],
            nv_heap: Some(Some(2048)),
            hags: Some(2),
            ..Facts::default()
        }
    }

    fn by_id<'a>(list: &'a [Check], id: &str) -> &'a Check {
        list.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no {id} check"))
    }

    #[test]
    fn a_ready_rtx_pc_needs_nothing_fixed() {
        let list = checks(&nvidia("NVIDIA GeForce RTX 5070 Ti", 16303));
        let fix: Vec<&str> = list.iter().filter(|c| matches!(c.status, Status::Fix | Status::Bad)).map(|c| c.id).collect();
        assert_eq!(fix, Vec::<&str>::new());
        assert_eq!(by_id(&list, "driver").detail, "NVIDIA 572.16.");
        assert_eq!(by_id(&list, "framegen").status, Status::Ok);
    }

    #[test]
    fn a_short_texture_database_and_a_missing_archive_are_named() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        f.ttdb_size = Some(1000);
        f.appdata_there = false;
        let g = game(&f);
        assert_eq!(g.status, Status::Bad);
        assert!(g.detail.contains("appdata0.rpf") && g.detail.contains("1000 bytes"), "{}", g.detail);
        f.game = None;
        assert_eq!(game(&f).status, Status::Bad);
    }

    #[test]
    fn an_8_gb_card_is_told_series_s_and_little_ram_or_disk_is_a_fix() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        assert!(memory(&f).detail.contains("series-s.cmd"));
        f.ram_gb = 8;
        f.free_gb = Some(5);
        assert_eq!((memory(&f).status, storage(&f).status), (Status::Fix, Status::Fix));
    }

    #[test]
    fn an_old_nvidia_driver_is_a_fix() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        f.driver = Some((32 << 48) | (15 << 16) | 6094);
        assert_eq!(driver(&f).map(|c| c.status), Some(Status::Fix));
    }

    #[test]
    fn missing_required_runtimes_are_bad_and_optional_ones_are_listed() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        f.runtimes[0].5 = State::Missing;
        let list = runtime_checks(&f);
        assert_eq!(list[0].status, Status::Bad);
        assert!(list[0].detail.starts_with("D3D12 (Missing)"));
        assert_eq!(list[1].detail, "Streamline installed. Install what this card can use: runtimes.cmd -Action All");
    }

    #[test]
    fn an_override_folder_is_reported_as_in_force_and_foreign_files_are_never_removed() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        f.shader_override = Some(r"D:\old-pack".into());
        let c = shaders(&f);
        assert_eq!((c.status, c.active.as_deref()), (Status::Fix, Some(r"D:\old-pack")));
        assert_eq!(c.change, None, "pc-setup changes no shader folder");
        f.shader_override = Some("0".into());
        f.shader_files.push("0123456789abcdef.pixel.dxil".into());
        f.shader_files.push(".shader-pack-version".into());
        let c = shaders(&f);
        assert_eq!(c.status, Status::Fix);
        assert!(c.detail.starts_with("2 file(s) that are not this build's"), "{}", c.detail);
        assert_eq!(c.change, None);
    }

    #[test]
    fn the_builds_variant_folders_count_as_its_own() {
        let Some(first) = SHIPPED.first() else { return };
        for rel in [format!("{first}.dxil"), format!(r"heap-2097152\{first}.dxil"), format!("rt-counts/heap-2097152/{first}.dxil")] {
            assert!(shipped(&rel), "{rel}");
        }
        assert!(!shipped(&format!(r"other\{first}.dxil")));
        assert!(!shipped("0123456789abcdef.pixel.dxil") || SHIPPED.contains(&"0123456789abcdef.pixel"));
    }

    #[test]
    fn frame_generation_is_offered_only_where_it_runs_and_says_what_it_lacks() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        assert!(frame_generation(&f).detail.starts_with("Needs an NVIDIA RTX 40 or 50"));
        assert_eq!(hags(&f), None, "scheduling is not raised for a card that cannot use it");
        f.gpu = "NVIDIA GeForce RTX 4060 Laptop GPU".into();
        f.hags = Some(1);
        let c = frame_generation(&f);
        assert!(c.detail.contains("pc-setup --apply hags") && c.detail.contains("Off unless you turn it on"), "{}", c.detail);
        let h = hags(&f).expect("asked about on an RTX 40");
        let change = h.change.expect("a change");
        assert!(change.system_wide && change.admin && change.reboot);
    }

    #[test]
    fn system_wide_changes_need_a_yes() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        f.nv_heap = Some(None);
        let c = nv_heap(&f).expect("NVIDIA");
        let change = c.change.expect("a fix");
        assert!(change.what.contains("nvprofile; 1024 MiB"), "{}", change.what);
        assert!(!approved(&change, false, None));
        assert!(!approved(&change, false, Some("y")));
        assert!(approved(&change, false, Some("Yes\r\n")));
        assert!(approved(&change, true, None));
        let local = Change { what: String::new(), system_wide: false, admin: false, reboot: false };
        assert!(approved(&local, false, None));
    }

    #[test]
    fn a_second_card_asks_for_the_high_performance_one() {
        let mut f = nvidia("NVIDIA GeForce RTX 4060 Laptop GPU", 8192);
        assert_eq!(gpu_preference(&f), None);
        f.cards = 2;
        assert_eq!(gpu_preference(&f).map(|c| c.status), Some(Status::Fix));
        f.gpu_pref = Some("GpuPreference=2;".into());
        assert_eq!(gpu_preference(&f).map(|c| c.status), Some(Status::Ok));
    }

    #[test]
    fn remappers_and_overlays_are_named() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        assert_eq!(programs(&f), None);
        f.processes = vec!["ds4windows.exe".into(), "rtss.exe".into()];
        let c = programs(&f).expect("both");
        assert!(c.detail.contains("DS4Windows") && c.detail.contains("RivaTuner"), "{}", c.detail);
    }

    #[test]
    fn windows_listings_and_options_are_read() {
        let listing = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\r\n    HwSchMode    REG_DWORD    0x2\r\n";
        assert_eq!(reg_value(listing, "HwSchMode").as_deref().and_then(dword), Some(2));
        let ini = "; Chocolate\r\ngame_exe = E:\\Games\\Title\\game_scarlett_master.exe\r\ncache_dir=\r\n";
        assert_eq!(ini_value(ini, "game_exe"), Some(r"E:\Games\Title\game_scarlett_master.exe"));
        assert_eq!(ini_value(ini, "cache_dir"), None);
    }

    #[test]
    fn json_is_escaped_and_carries_the_change() {
        let mut f = nvidia("NVIDIA GeForce RTX 3060", 8192);
        f.nv_heap = Some(None);
        let text = json(&[nv_heap(&f).unwrap()]);
        assert!(text.starts_with("[{\"id\":\"nvprofile\""), "{text}");
        assert!(text.contains("\"systemWide\":true,\"admin\":true,\"reboot\":false"), "{text}");
        assert_eq!(json_text("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
    }
}
