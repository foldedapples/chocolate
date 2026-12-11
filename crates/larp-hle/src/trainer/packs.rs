//! Community character packs: folders of data under one folder of the
//! player's (`%LOCALAPPDATA%\chocolate-next\packs`, the same however the game
//! was started, and outside the runner's own files so that an update of
//! the runner leaves it alone).
//!
//! A pack is `<id>\character.json`, optional `outfits\*.json`, and
//! nothing that runs. `character.json` is the trainer engine's own
//! character file (its `schema_version` 1: the rig, the base look, the
//! clothes, the body), which the engine's loader reads and applies, with
//! one member more that the engine passes over: `"chocolate"`, this
//! format's (`"format": 1`): a licence, a base actor in place of a rig,
//! and abilities. An ability names one of the powers this file has
//! ([`Power`]); a pack cannot bring code, only choose, bind and tune them.
//!
//! [`read`] is the one reader: the menu's, the importer's and
//! `chocolate-next.exe pack-check`'s. `docs/packs/` has the schema and the guide.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use m0_trainer_engine::MainThreadCmd as Cmd;
use m0_trainer_engine::hook;

use super::actions::{Facts, Lead, Session};
use super::engine::{Flag, World};
use super::json::{self, Json};
use super::prefs;

/// The pack's file.
pub(super) const FILE: &str = "character.json";
/// The `"format"` of the `"chocolate"` member this build reads.
pub(super) const FORMAT: u32 = 1;
/// The folder, in the packs folder, whose packs Import takes in.
pub(super) const IMPORT: &str = "import";
/// The ids switched off, one a line, in the packs folder.
const OFF_FILE: &str = "disabled.txt";
const MOST_ABILITIES: usize = 8;
const MOST_OUTFITS: usize = 64;
/// The largest JSON file read.
const LARGEST: u64 = 256 * 1024;
/// What a pack's files may be: data and its notes.
const KINDS: [&str; 5] = ["json", "md", "txt", "png", "jpg"];

/// What an ability does. Each is the engine's own effect, switched on and
/// off; none is code of the pack's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Power {
    /// The engine's no-clip flight: the player moves where the camera
    /// looks. `speed` 0.2 to 6.
    Flight,
    /// The player's body is held where it is.
    Hover,
    /// The engine's fast run; `jump` 1 adds its super jump.
    SuperSpeed,
    /// The engine's super punch and its damage multiplier. `damage` 1 to 100.
    SuperStrength,
    /// One strike where the player aims.
    EnergyBeam,
}

impl Power {
    const ALL: [(Power, &'static str); 5] =
        [(Power::Flight, "flight"), (Power::Hover, "hover"), (Power::SuperSpeed, "super_speed"), (Power::SuperStrength, "super_strength"), (Power::EnergyBeam, "energy_beam")];

    pub(super) fn word(self) -> &'static str {
        Power::ALL.iter().find(|p| p.0 == self).map_or("", |p| p.1)
    }

    /// The parameters it takes: name, least, most, and the value without one.
    fn params(self) -> &'static [(&'static str, f32, f32, f32)] {
        match self {
            Power::Flight => &[("speed", 0.2, 6.0, 1.5)],
            Power::SuperSpeed => &[("jump", 0.0, 1.0, 0.0)],
            Power::SuperStrength => &[("damage", 1.0, 100.0, 5.0)],
            Power::Hover | Power::EnergyBeam => &[],
        }
    }

    /// The shortest cooldown: a strike is not sent every poll.
    fn least_cooldown(self) -> f32 {
        if self == Power::EnergyBeam { 0.5 } else { 0.0 }
    }
}

/// How an ability's key works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// A press turns it on, the next one off.
    Toggle,
    /// On while held.
    Hold,
    /// Once per press.
    Press,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ability {
    pub id: String,
    pub name: String,
    pub power: Power,
    pub mode: Mode,
    /// The key (its virtual-key code) and its name.
    pub key: Option<(u8, String)>,
    /// Pad buttons held together (GameInput's bits) and their names.
    pub buttons: Option<(u32, String)>,
    pub cooldown: Duration,
    /// The power's one parameter, within its range.
    pub amount: f32,
}

impl Ability {
    /// What to press, for a row: "F", "LB+X", or both.
    pub(super) fn binding(&self) -> String {
        match (&self.key, &self.buttons) {
            (Some((_, k)), Some((_, b))) => format!("{k} / {b}"),
            (Some((_, k)), None) => k.clone(),
            (None, Some((_, b))) => b.clone(),
            (None, None) => "unbound".into(),
        }
    }
}

/// Who a pack's character is built on.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Base {
    /// One of the story's leads: the engine applies the look to them.
    Rig(Lead),
    /// A model of the running game, by its own name: played as, with
    /// the look it has.
    Actor(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pack {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub license: String,
    pub about: String,
    pub base: Base,
    pub abilities: Vec<Ability>,
    pub folder: PathBuf,
}

/// What [`read`] found: the pack if nothing is wrong, what is wrong
/// (each with where), and what is merely worth a look.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub(super) pack: Option<Pack>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }

    /// The pack's name and version, when it read.
    pub fn title(&self) -> Option<String> {
        self.pack.as_ref().map(|p| format!("{} {} by {} ({} abilities)", p.name, p.version, p.author, p.abilities.len()))
    }
}

/// The keys an ability may have: name and virtual-key code. Not the
/// menus' own (F9 to F12, Insert, Home, End, Delete), nor Escape or Enter.
const KEYS: [(&str, u8); 18] = [
    ("Space", 0x20),
    ("Tab", 0x09),
    ("CapsLock", 0x14),
    ("Shift", 0x10),
    ("Ctrl", 0x11),
    ("Alt", 0x12),
    ("F1", 0x70),
    ("F2", 0x71),
    ("F3", 0x72),
    ("F4", 0x73),
    ("F5", 0x74),
    ("F6", 0x75),
    ("F7", 0x76),
    ("F8", 0x77),
    ("Mouse4", 0x05),
    ("Mouse5", 0x06),
    ("Backquote", 0xC0),
    ("Backslash", 0xDC),
];

fn key_named(name: &str) -> Option<(u8, String)> {
    let n = name.trim();
    if n.len() == 1 && n.is_ascii() {
        let c = n.as_bytes()[0].to_ascii_uppercase();
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some((c, (c as char).to_string()));
        }
    }
    KEYS.iter().find(|k| k.0.eq_ignore_ascii_case(n)).map(|k| (k.1, k.0.to_owned()))
}

/// "LB+X": the bits of the buttons and their names as written for an
/// Xbox pad. One or two buttons.
fn buttons_named(text: &str) -> Option<(u32, String)> {
    let squash = |t: &str| t.replace([' ', '-'], "").to_ascii_lowercase();
    let mut bits = 0;
    let mut names = Vec::new();
    for part in text.split('+') {
        let b = prefs::BUTTONS.iter().find(|b| squash(b.0) == squash(part) || squash(b.1) == squash(part))?;
        if bits & b.2 != 0 {
            return None;
        }
        bits |= b.2;
        names.push(b.0);
    }
    (1..=2).contains(&names.len()).then(|| (bits, names.join("+")))
}

/// A hash as the engine's loader takes one: a number, or text in decimal
/// or `0x` hex.
fn hash(v: &Json) -> Option<u64> {
    match v {
        Json::Number(n) if *n >= 0.0 && n.fract() == 0.0 && *n < 9_007_199_254_740_992.0 => Some(*n as u64),
        Json::Text(s) => {
            let t = s.trim();
            match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                Some(hex) => u64::from_str_radix(hex, 16).ok(),
                None => t.parse().ok(),
            }
        }
        _ => None,
    }
}

fn valid_id(id: &str) -> bool {
    (2..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-') && id.as_bytes()[0].is_ascii_alphanumeric()
}

/// A line of text for the menu: short, of one line.
fn line(v: Option<&Json>, most: usize) -> Option<String> {
    let t = v?.text()?.trim();
    (!t.is_empty() && t.chars().count() <= most && !t.chars().any(char::is_control)).then(|| t.to_owned())
}

/// `text` (a `character.json`) read as a pack that would live in a folder
/// named `folder_name`. Pure: the files beside it are [`check`]'s.
pub(super) fn read(text: &str, folder_name: &str) -> Report {
    let mut r = Report::default();
    let root = match json::parse(text) {
        Ok(j @ Json::Object(_)) => j,
        Ok(other) => {
            r.errors.push(format!("{FILE}: an object expected, not {}", other.kind()));
            return r;
        }
        Err(e) => {
            r.errors.push(format!("{FILE}: {e}"));
            return r;
        }
    };
    let mut wrong = |what: String| r.errors.push(what);
    match root.get("schema_version").and_then(Json::number) {
        Some(n) if n == 1.0 => {}
        Some(n) => wrong(format!("schema_version: {n} is not read by this build (1 is)")),
        None => wrong("schema_version: missing (1)".into()),
    }
    let id = root.get("id").and_then(Json::text).map(str::trim).unwrap_or("").to_owned();
    if !valid_id(&id) {
        wrong(format!("id: \"{id}\" must be 2 to 40 of a-z, 0-9, _ and -, starting with a letter or digit"));
    } else if id != folder_name {
        wrong(format!("id: \"{id}\" must be the folder's name (\"{folder_name}\")"));
    }
    let name = line(root.get("name"), 40).unwrap_or_else(|| {
        wrong("name: missing, empty, or longer than 40 characters".into());
        String::new()
    });
    let author = line(root.get("author"), 40).unwrap_or_else(|| {
        wrong("author: missing, empty, or longer than 40 characters".into());
        String::new()
    });
    let version = line(root.get("version"), 20).unwrap_or_else(|| "1.0.0".into());
    let rig = match root.get("rig").map(|v| v.text().map(|t| t.trim().to_ascii_lowercase())) {
        None => None,
        Some(Some(t)) if ["female", "f", "lucia"].contains(&t.as_str()) => Some(Lead::Lucia),
        Some(Some(t)) if ["male", "m", "jason"].contains(&t.as_str()) => Some(Lead::Jason),
        Some(_) => {
            wrong("rig: \"lucia\" or \"jason\" expected".into());
            None
        }
    };
    // The engine's members: checked for what its loader would pass over
    // in silence (a hash that does not read is dropped there).
    if let Some(bm) = root.get("base_model") {
        for key in ["key64", "base_look_hash"] {
            if bm.get(key).is_some_and(|v| hash(v).is_none()) {
                wrong(format!("base_model.{key}: not a hash (a number, or \"0x..\")"));
            }
        }
        if let Some(list) = bm.get("strip_components") {
            if list.list().is_none_or(|l| l.iter().any(|v| hash(v).is_none())) {
                wrong("base_model.strip_components: a list of hashes expected".into());
            }
        }
    }
    if let Some(items) = root.get("wardrobe_additions") {
        match items.list() {
            None => wrong("wardrobe_additions: a list expected".into()),
            Some(list) => {
                for (i, item) in list.iter().enumerate() {
                    if item.get("item_hash").or_else(|| item.get("item")).and_then(hash).is_none_or(|h| h == 0) {
                        wrong(format!("wardrobe_additions[{i}]: item_hash missing or not a hash"));
                    }
                    if item.get("var_hash").or_else(|| item.get("var")).is_some_and(|v| hash(v).is_none()) {
                        wrong(format!("wardrobe_additions[{i}]: var_hash is not a hash"));
                    }
                }
            }
        }
    }
    if let Some(body) = root.get("body_profile") {
        for (key, least, most) in [("fat", -1.5, 2.0), ("muscle", -1.0, 2.0), ("height_cm", 120.0, 240.0), ("scale", 0.35, 3.0)] {
            match body.get(key).map(Json::number) {
                None => {}
                Some(Some(n)) if (least..=most).contains(&n) => {}
                Some(Some(n)) => r.warnings.push(format!("body_profile.{key}: {n} is outside {least} to {most} and will be clamped")),
                Some(None) => r.errors.push(format!("body_profile.{key}: a number expected")),
            }
        }
    }
    let mut wrong = |what: String| r.errors.push(what);
    let mut license = String::new();
    let mut about = String::new();
    let mut actor = None;
    let mut abilities: Vec<Ability> = Vec::new();
    match root.get("chocolate") {
        None => r.warnings.push("chocolate: no such member, so no licence is stated and the pack has no abilities".into()),
        Some(c) if c.members().is_none() => wrong("chocolate: an object expected".into()),
        Some(c) => {
            match c.get("format").and_then(Json::number) {
                Some(n) if n == f64::from(FORMAT) => {}
                Some(n) => wrong(format!("chocolate.format: {n} is not read by this build ({FORMAT} is)")),
                None => wrong(format!("chocolate.format: missing ({FORMAT})")),
            }
            for (k, _) in c.members().unwrap_or(&[]) {
                if !["format", "license", "description", "base_actor", "abilities"].contains(&k.as_str()) {
                    wrong(format!("chocolate.{k}: not a member of format {FORMAT}"));
                }
            }
            match line(c.get("license"), 60) {
                Some(l) => license = l,
                None => wrong("chocolate.license: missing: name the licence the pack's content is shared under (an SPDX id such as \"CC0-1.0\")".into()),
            }
            about = match c.get("description") {
                None => String::new(),
                Some(v) => line(Some(v), 120).unwrap_or_else(|| {
                    wrong("chocolate.description: one line of at most 120 characters expected".into());
                    String::new()
                }),
            };
            if let Some(v) = c.get("base_actor") {
                match line(Some(v), 64).filter(|m| m.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
                    Some(model) => actor = Some(model),
                    None => wrong("chocolate.base_actor: a model's own name expected (letters, digits and _)".into()),
                }
            }
            match c.get("abilities").map(Json::list) {
                None => {}
                Some(None) => wrong("chocolate.abilities: a list expected".into()),
                Some(Some(list)) => {
                    if list.len() > MOST_ABILITIES {
                        wrong(format!("chocolate.abilities: {} given, at most {MOST_ABILITIES} are read", list.len()));
                    }
                    for (i, a) in list.iter().take(MOST_ABILITIES).enumerate() {
                        match ability(a) {
                            Ok(a) => {
                                if abilities.iter().any(|b| b.id == a.id) {
                                    wrong(format!("chocolate.abilities[{i}].id: \"{}\" is given twice", a.id));
                                }
                                if a.key.is_some() && abilities.iter().any(|b| b.key.as_ref().map(|k| k.0) == a.key.as_ref().map(|k| k.0)) {
                                    wrong(format!("chocolate.abilities[{i}].key: {} is another ability's key", a.key.as_ref().map_or("", |k| &k.1)));
                                }
                                if a.buttons.is_some() && abilities.iter().any(|b| b.buttons.as_ref().map(|k| k.0) == a.buttons.as_ref().map(|k| k.0)) {
                                    wrong(format!("chocolate.abilities[{i}].button: {} is another ability's", a.buttons.as_ref().map_or("", |k| &k.1)));
                                }
                                abilities.push(a);
                            }
                            Err(e) => wrong(format!("chocolate.abilities[{i}].{e}")),
                        }
                    }
                }
            }
        }
    }
    let base = match (actor, rig) {
        (Some(_), Some(_)) => {
            r.errors.push("rig and chocolate.base_actor are both given: a pack is built on one of them".into());
            return r;
        }
        (Some(model), None) => Base::Actor(model),
        (None, Some(lead)) => Base::Rig(lead),
        (None, None) => {
            r.errors.push("rig: missing: \"lucia\" or \"jason\" (or chocolate.base_actor, a model of the game)".into());
            return r;
        }
    };
    if r.errors.is_empty() {
        r.pack = Some(Pack { id, name, author, version, license, about, base, abilities, folder: PathBuf::new() });
    }
    r
}

/// One of `chocolate.abilities`, or which member is wrong and how.
fn ability(a: &Json) -> Result<Ability, String> {
    let Some(members) = a.members() else { return Err(": an object expected".into()) };
    for (k, _) in members {
        if !["id", "name", "power", "mode", "key", "button", "cooldown_s", "params"].contains(&k.as_str()) {
            return Err(format!("{k}: not a member of an ability"));
        }
    }
    let id = a.get("id").and_then(Json::text).filter(|id| valid_id(id)).ok_or("id: 2 to 40 of a-z, 0-9, _ and - expected")?.to_owned();
    let word = a.get("power").and_then(Json::text).unwrap_or("");
    let power = Power::ALL.iter().find(|p| p.1 == word).map(|p| p.0).ok_or_else(|| format!("power: \"{word}\" is not one of {}", Power::ALL.map(|p| p.1).join(", ")))?;
    let name = match a.get("name") {
        None => id.replace(['_', '-'], " "),
        Some(v) => line(Some(v), 24).ok_or("name: one line of at most 24 characters expected")?,
    };
    let mode = match (a.get("mode").map(|m| m.text().unwrap_or("")), power) {
        (None | Some("press"), Power::EnergyBeam) => Mode::Press,
        (Some(_), Power::EnergyBeam) => return Err("mode: energy_beam is \"press\"".into()),
        (None | Some("toggle"), _) => Mode::Toggle,
        (Some("hold"), _) => Mode::Hold,
        (Some(other), _) => return Err(format!("mode: \"{other}\" is not \"toggle\" or \"hold\"")),
    };
    let key = match a.get("key") {
        None => None,
        Some(v) => Some(v.text().and_then(key_named).ok_or("key: a letter, a digit, F1 to F8, Space, Tab, CapsLock, Shift, Ctrl, Alt, Mouse4, Mouse5, Backquote or Backslash expected")?),
    };
    let buttons = match a.get("button") {
        None => None,
        Some(v) => Some(v.text().and_then(buttons_named).ok_or("button: one pad button or two joined by + expected (\"LB+X\")")?),
    };
    if key.is_none() && buttons.is_none() {
        return Err("key: an ability needs a key or a button".into());
    }
    let least = power.least_cooldown();
    let cooldown = match a.get("cooldown_s").map(Json::number) {
        None => least,
        Some(Some(n)) if (f64::from(least)..=600.0).contains(&n) => n as f32,
        Some(_) => return Err(format!("cooldown_s: a number from {least} to 600 expected")),
    };
    let known = power.params();
    let mut amount = known.first().map_or(0.0, |p| p.3);
    if let Some(params) = a.get("params") {
        let members = params.members().ok_or("params: an object expected")?;
        for (k, v) in members {
            let Some(p) = known.iter().find(|p| p.0 == k) else {
                return Err(format!("params.{k}: {} takes {}", power.word(), if known.is_empty() { "no parameters".to_owned() } else { known.iter().map(|p| p.0).collect::<Vec<_>>().join(", ") }));
            };
            match v.number() {
                Some(n) if (f64::from(p.1)..=f64::from(p.2)).contains(&n) => amount = n as f32,
                _ => return Err(format!("params.{k}: a number from {} to {} expected", p.1, p.2)),
            }
        }
    }
    Ok(Ability { id, name, power, mode, key, buttons, cooldown: Duration::from_secs_f32(cooldown), amount })
}

/// The pack in `folder`, with its files checked: only data, of a sane size.
pub fn check(folder: &Path) -> Report {
    let mut r = Report::default();
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
    let file = folder.join(FILE);
    match std::fs::metadata(&file) {
        Err(e) => {
            r.errors.push(format!("{FILE}: not found in {} ({e})", folder.display()));
            return r;
        }
        Ok(m) if m.len() > LARGEST => {
            r.errors.push(format!("{FILE}: {} bytes; at most {LARGEST} are read", m.len()));
            return r;
        }
        Ok(_) => {}
    }
    match std::fs::read_to_string(&file) {
        Ok(text) => r = read(&text, &name),
        Err(e) => {
            r.errors.push(format!("{FILE}: not read ({e})"));
            return r;
        }
    }
    // Data only: nothing that could run, nothing but the outfits' folder.
    let listed = |dir: &Path| -> Vec<PathBuf> { std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default() };
    let mut outfits = 0;
    for path in listed(folder) {
        let leaf = path.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_owned();
        if path.is_dir() {
            if leaf != "outfits" {
                r.errors.push(format!("{leaf}\\: a pack has one folder, outfits\\"));
                continue;
            }
            for outfit in listed(&path) {
                let leaf = outfit.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_owned();
                if outfit.is_dir() || !leaf.to_ascii_lowercase().ends_with(".json") {
                    r.errors.push(format!("outfits\\{leaf}: only .json files belong here"));
                    continue;
                }
                outfits += 1;
                match std::fs::metadata(&outfit).map(|m| m.len()) {
                    Ok(n) if n > LARGEST => r.errors.push(format!("outfits\\{leaf}: {n} bytes; at most {LARGEST} are read")),
                    _ => match std::fs::read_to_string(&outfit).map_err(|e| e.to_string()).and_then(|t| json::parse(&t)) {
                        Ok(Json::Object(_)) => {}
                        Ok(_) => r.errors.push(format!("outfits\\{leaf}: an object expected")),
                        Err(e) => r.errors.push(format!("outfits\\{leaf}: {e}")),
                    },
                }
            }
        } else if !KINDS.iter().any(|k| leaf.to_ascii_lowercase().ends_with(&format!(".{k}"))) {
            r.errors.push(format!("{leaf}: packs are data only ({} files); this file is not read and the pack is refused", KINDS.join(", ")));
        }
    }
    if outfits > MOST_OUTFITS {
        r.errors.push(format!("outfits\\: {outfits} files; at most {MOST_OUTFITS}"));
    }
    if r.errors.is_empty() {
        if let Some(p) = &mut r.pack {
            p.folder = folder.to_owned();
        }
    } else {
        r.pack = None;
    }
    r
}

/// A folder of the packs folder: a pack, or why it is not one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Found {
    pub id: String,
    pub pack: Result<Pack, String>,
    pub on: bool,
}

fn off_list(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join(OFF_FILE)).map(|t| t.lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()).unwrap_or_default()
}

/// The packs in `dir`, by id. A folder without [`FILE`] is not listed.
pub(super) fn discover(dir: &Path) -> Vec<Found> {
    let off = off_list(dir);
    let mut folders: Vec<PathBuf> =
        std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.join(FILE).is_file()).collect()).unwrap_or_default();
    folders.sort();
    folders
        .into_iter()
        .filter(|f| f.file_name().is_some_and(|n| n != IMPORT))
        .map(|folder| {
            let id = folder.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
            let mut report = check(&folder);
            let pack = report.pack.take().ok_or_else(|| report.errors.first().cloned().unwrap_or_else(|| "not read".into()));
            Found { on: !off.contains(&id), id, pack }
        })
        .collect()
}

/// Switches the pack `id` on or off: kept in the packs folder, so that
/// it holds however the game is started.
pub(super) fn set_on(dir: &Path, id: &str, on: bool) -> std::io::Result<()> {
    let mut off = off_list(dir);
    off.retain(|x| x != id);
    if !on {
        off.push(id.to_owned());
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(OFF_FILE), off.iter().map(|l| format!("{l}\n")).collect::<String>())
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Takes in the packs waiting in `dir\import`: each folder there that
/// checks out is copied into `dir` (in place of an older one of its id)
/// and removed from `import`; one that does not is left, with why.
/// Returns a line per folder.
pub(super) fn import(dir: &Path) -> Vec<String> {
    let waiting = dir.join(IMPORT);
    if let Err(e) = std::fs::create_dir_all(&waiting) {
        return vec![format!("{} not made ({e})", waiting.display())];
    }
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&waiting).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    folders.sort();
    let mut out = Vec::new();
    for folder in folders {
        let id = folder.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_owned();
        let report = check(&folder);
        let Some(pack) = &report.pack else {
            out.push(format!("{id}: refused: {}", report.errors.first().map_or("not read", |e| e.as_str())));
            continue;
        };
        let target = dir.join(&id);
        let fresh = dir.join(format!("{id}.new"));
        let _ = std::fs::remove_dir_all(&fresh);
        let done = copy_folder(&folder, &fresh).and_then(|()| {
            if target.exists() {
                std::fs::remove_dir_all(&target)?;
            }
            std::fs::rename(&fresh, &target)
        });
        match done {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(&folder);
                out.push(format!("{id}: imported ({} {})", pack.name, pack.version));
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&fresh);
                out.push(format!("{id}: not copied ({e})"));
            }
        }
    }
    out
}

/// A setting of the engine's that an ability tunes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Tune {
    FlightSpeed(f32),
    Damage(f32),
}

/// Why the powers stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stopped {
    Restored,
    Died,
    /// The game left the world: loading, another session.
    Session,
    /// The player became someone else.
    Changed,
    AllOff,
}

impl Stopped {
    fn why(self) -> &'static str {
        match self {
            Stopped::Restored => "the original character is back",
            Stopped::Died => "the character died",
            Stopped::Session => "the game left the world",
            Stopped::Changed => "the character changed",
            Stopped::AllOff => "switched off",
        }
    }
}

#[derive(Debug, Clone)]
struct Slot {
    ability: Ability,
    on: bool,
    /// The key or the buttons were held at the last step.
    held: bool,
    ready_at: Option<Instant>,
    /// The flags this ability turned on that were off before it.
    took: Vec<Flag>,
}

/// How long the game has to put the pack's character in place before the
/// model it then has is taken to be the pack's.
const SETTLE: Duration = Duration::from_secs(6);

/// The abilities of the pack played as: their keys read at each poll
/// while the menu is closed, their effects on and off through the same
/// game-thread queue and flags the menu's rows use, and everything put
/// back when the character is restored, dies, changes, or the session ends.
#[derive(Debug, Clone, Default)]
pub(super) struct Powers {
    /// The pack's id and name.
    pack: Option<(String, String)>,
    slots: Vec<Slot>,
    since: Option<Instant>,
    /// The player's model once the pack's character is in place.
    model: Option<u64>,
}

impl Powers {
    pub(super) fn pack(&self) -> Option<&str> {
        self.pack.as_ref().map(|p| p.0.as_str())
    }

    /// The abilities that are on, by name.
    pub(super) fn on(&self) -> Vec<&str> {
        self.slots.iter().filter(|s| s.on).map(|s| s.ability.name.as_str()).collect()
    }

    /// The keys the abilities have: the game is not given them.
    pub(super) fn keys(&self) -> Vec<u8> {
        self.slots.iter().filter_map(|s| s.ability.key.as_ref().map(|k| k.0)).collect()
    }

    /// `pack` is played as from `now`: its abilities are armed, all off.
    pub(super) fn start(&mut self, pack: &Pack, g: &mut dyn World, now: Instant) {
        self.stop(g, Stopped::Changed);
        self.pack = Some((pack.id.clone(), pack.name.clone()));
        self.slots = pack.abilities.iter().cloned().map(|ability| Slot { ability, on: false, held: false, ready_at: None, took: Vec::new() }).collect();
        self.since = Some(now);
        self.model = None;
    }

    /// Every ability off and the engine's settings as they were; no pack
    /// is played as. Says what was stopped, if a pack was.
    pub(super) fn stop(&mut self, g: &mut dyn World, why: Stopped) -> Option<String> {
        let (_, name) = self.pack.take()?;
        let mut n = 0;
        for slot in &mut self.slots {
            if slot.on {
                n += 1;
                turn(slot, false, g);
            }
        }
        self.slots.clear();
        self.since = None;
        self.model = None;
        Some(format!("{name}: powers off ({}){}.", why.why(), if n == 0 { String::new() } else { format!(", {n} stopped") }))
    }

    /// One poll: `keys` and `buttons` (every pad's, together) as held
    /// now, with the menu closed. Returns a line when something is to be
    /// said.
    pub(super) fn step(&mut self, keys: &[u8], buttons: u32, f: &Facts, now: Instant, g: &mut dyn World) -> Option<String> {
        self.pack.as_ref()?;
        if f.session != Session::Ready {
            return self.stop(g, Stopped::Session);
        }
        if f.dead {
            return self.stop(g, Stopped::Died);
        }
        match self.model {
            None if self.since.is_some_and(|at| now.duration_since(at) >= SETTLE) && f.model != 0 => self.model = Some(f.model),
            Some(model) if f.model != 0 && f.model != model => return self.stop(g, Stopped::Changed),
            _ => {}
        }
        let mut said = None;
        for i in 0..self.slots.len() {
            let slot = &self.slots[i];
            let held = slot.ability.key.as_ref().is_some_and(|k| keys.contains(&k.0)) || slot.ability.buttons.as_ref().is_some_and(|b| buttons & b.0 == b.0);
            let pressed = held && !slot.held;
            let released = !held && slot.held;
            self.slots[i].held = held;
            let cooling = self.slots[i].ready_at.is_some_and(|at| now < at);
            let (name, mode, on, power) = (self.slots[i].ability.name.clone(), self.slots[i].ability.mode, self.slots[i].on, self.slots[i].ability.power);
            let want = match mode {
                Mode::Press if pressed && !cooling => {
                    self.slots[i].ready_at = Some(now + self.slots[i].ability.cooldown);
                    if power == Power::EnergyBeam {
                        g.send(Cmd::OrbitalStrikeAtCrosshair);
                    }
                    said = Some(format!("{name}: queued for the game."));
                    continue;
                }
                Mode::Press => continue,
                Mode::Toggle if pressed && on => Some(false),
                Mode::Toggle if pressed && !cooling => Some(true),
                Mode::Hold if pressed && !cooling => Some(true),
                Mode::Hold if released && on => Some(false),
                _ => None,
            };
            let Some(want) = want else { continue };
            if want {
                // Flying and hovering are one or the other.
                let other = match power {
                    Power::Flight => Some(Power::Hover),
                    Power::Hover => Some(Power::Flight),
                    _ => None,
                };
                for j in 0..self.slots.len() {
                    if j != i && self.slots[j].on && Some(self.slots[j].ability.power) == other {
                        turn(&mut self.slots[j], false, g);
                    }
                }
            } else {
                self.slots[i].ready_at = Some(now + self.slots[i].ability.cooldown);
            }
            turn(&mut self.slots[i], want, g);
            said = Some(format!("{name} {}.", if want { "on" } else { "off" }));
        }
        said
    }
}

/// Turns one ability's effect on or off. A flag that was on before the
/// ability took it (the player's own toggle) is left on when it ends.
fn turn(slot: &mut Slot, on: bool, g: &mut dyn World) {
    let a = &slot.ability;
    let flags: Vec<Flag> = match a.power {
        Power::Flight => vec![Flag::Loop(hook::LOOP_FREECAM_NOCLIP)],
        Power::SuperSpeed if a.amount >= 0.5 => vec![Flag::Loop(hook::LOOP_SUPER_RUN), Flag::Loop(hook::LOOP_SUPER_JUMP)],
        Power::SuperSpeed => vec![Flag::Loop(hook::LOOP_SUPER_RUN)],
        Power::SuperStrength => vec![Flag::Ex(hook::LOOP_EX_SUPER_PUNCH), Flag::Loop(hook::LOOP_DAMAGE_MULT)],
        Power::Hover | Power::EnergyBeam => Vec::new(),
    };
    if on {
        match a.power {
            Power::Flight => g.tune(Tune::FlightSpeed(a.amount)),
            Power::SuperStrength => g.tune(Tune::Damage(a.amount)),
            Power::Hover => {
                g.send(Cmd::SetEntityFrozen(true));
            }
            _ => {}
        }
        slot.took = flags.into_iter().filter(|f| !g.flag(*f)).collect();
        for f in &slot.took {
            g.set_flag(*f, true);
        }
    } else {
        for f in std::mem::take(&mut slot.took) {
            g.set_flag(f, false);
        }
        match a.power {
            Power::SuperStrength => g.tune(Tune::Damage(1.0)),
            Power::Hover => {
                g.send(Cmd::SetEntityFrozen(false));
            }
            _ => {}
        }
    }
    slot.on = on;
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::engine::tests::Stage;
    use super::*;

    /// The sample pack that ships in `docs/packs/sample`.
    pub(in super::super) const SAMPLE: &str = include_str!("../../../../docs/packs/sample/nova-flare/character.json");

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chocolate-packs-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub(in super::super) fn sample() -> Pack {
        read(SAMPLE, "nova-flare").pack.expect("the sample pack reads")
    }

    #[test]
    fn the_sample_pack_reads_whole() {
        let r = read(SAMPLE, "nova-flare");
        assert_eq!((r.errors.clone(), r.warnings.clone()), (Vec::<String>::new(), Vec::<String>::new()));
        let p = r.pack.unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.license.as_str()), ("nova-flare", "Nova Flare", "CC0-1.0"));
        assert_eq!(p.base, Base::Rig(Lead::Lucia));
        let powers: Vec<(Power, Mode, String)> = p.abilities.iter().map(|a| (a.power, a.mode, a.binding())).collect();
        assert_eq!(
            powers,
            [
                (Power::Flight, Mode::Toggle, "F / LB+A".to_owned()),
                (Power::Hover, Mode::Toggle, "H / LB+B".to_owned()),
                (Power::SuperSpeed, Mode::Hold, "CapsLock / LB+X".to_owned()),
                (Power::SuperStrength, Mode::Toggle, "G / LB+Y".to_owned()),
                (Power::EnergyBeam, Mode::Press, "B / LB+RB".to_owned()),
            ]
        );
        assert_eq!(p.abilities[0].amount, 2.5);
        assert_eq!(p.abilities[4].cooldown, Duration::from_secs(3));
    }

    /// The published schema says what the reader reads: the same powers,
    /// modes, keys, limits and ranges, and the sample is in its form.
    #[test]
    fn the_published_schema_agrees_with_the_reader() {
        let schema = json::parse(include_str!("../../../../docs/packs/character.schema.json")).expect("the schema is JSON");
        let ability = schema.get("$defs").and_then(|d| d.get("ability")).and_then(|a| a.get("properties")).expect("the ability's members");
        let words = |v: Option<&Json>| -> Vec<String> {
            v.and_then(|v| v.get("enum")).and_then(Json::list).map(|l| l.iter().filter_map(|w| w.text().map(str::to_owned)).collect()).unwrap_or_default()
        };
        assert_eq!(words(ability.get("power")), Power::ALL.map(|p| p.1.to_owned()));
        assert_eq!(words(ability.get("mode")), ["toggle", "hold", "press"]);
        let keys = ability.get("key").and_then(|k| k.get("pattern")).and_then(Json::text).expect("the keys' pattern");
        for (name, _) in KEYS {
            assert!(keys.contains(&format!("|{name}")), "{name} is not in the schema's keys");
        }
        let chocolate = schema.get("properties").and_then(|p| p.get("chocolate")).and_then(|c| c.get("properties")).expect("chocolate's members");
        assert_eq!(chocolate.get("format").and_then(|f| f.get("const")).and_then(Json::number), Some(f64::from(FORMAT)));
        assert_eq!(chocolate.get("abilities").and_then(|a| a.get("maxItems")).and_then(Json::number), Some(MOST_ABILITIES as f64));
        let text = include_str!("../../../../docs/packs/character.schema.json");
        for (power, _) in Power::ALL {
            for (name, least, most, usual) in power.params() {
                let range = format!("\"{name}\": {{ \"minimum\": {least}, \"maximum\": {most}, \"default\": {usual} }}");
                let either = format!("\"{name}\": {{ \"enum\": [{least}, {most}], \"default\": {usual} }}");
                assert!(text.contains(&range) || text.contains(&either), "{name} of {} is not in the schema as the reader has it", power.word());
            }
        }
    }

    #[test]
    fn mistakes_are_named_with_their_place() {
        let with = |from: &str, to: &str| {
            assert!(SAMPLE.contains(from), "{from}");
            read(&SAMPLE.replacen(from, to, 1), "nova-flare").errors
        };
        assert_eq!(with("\"format\": 1", "\"format\": 2"), ["chocolate.format: 2 is not read by this build (1 is)"]);
        assert_eq!(with("\"id\": \"nova-flare\"", "\"id\": \"Nova Flare\""), ["id: \"Nova Flare\" must be 2 to 40 of a-z, 0-9, _ and -, starting with a letter or digit"]);
        assert_eq!(read(SAMPLE, "other").errors, ["id: \"nova-flare\" must be the folder's name (\"other\")"]);
        assert_eq!(with("\"power\": \"flight\"", "\"power\": \"laser_eyes\""), ["chocolate.abilities[0].power: \"laser_eyes\" is not one of flight, hover, super_speed, super_strength, energy_beam"]);
        assert_eq!(with("\"speed\": 2.5", "\"speed\": 60"), ["chocolate.abilities[0].params.speed: a number from 0.2 to 6 expected"]);
        assert_eq!(with("\"speed\": 2.5", "\"thrust\": 2"), ["chocolate.abilities[0].params.thrust: flight takes speed"]);
        assert_eq!(with("\"key\": \"H\"", "\"key\": \"F\""), ["chocolate.abilities[1].key: F is another ability's key"]);
        assert_eq!(with("\"key\": \"H\"", "\"key\": \"F11\""), ["chocolate.abilities[1].key: a letter, a digit, F1 to F8, Space, Tab, CapsLock, Shift, Ctrl, Alt, Mouse4, Mouse5, Backquote or Backslash expected"]);
        assert_eq!(with("\"cooldown_s\": 3", "\"cooldown_s\": 0"), ["chocolate.abilities[4].cooldown_s: a number from 0.5 to 600 expected"]);
        assert_eq!(with("\"license\": \"CC0-1.0\",", ""), ["chocolate.license: missing: name the licence the pack's content is shared under (an SPDX id such as \"CC0-1.0\")"]);
        assert_eq!(with("\"rig\": \"lucia\",", ""), ["rig: missing: \"lucia\" or \"jason\" (or chocolate.base_actor, a model of the game)"]);
        assert_eq!(with("\"format\": 1,", "\"format\": 1, \"script\": \"run.lua\","), ["chocolate.script: not a member of format 1"]);
        assert_eq!(read("[]", "x").errors, ["character.json: an object expected, not a list"]);
        // The engine's own packs read too, with a note that they state no licence.
        let plain = read(r#"{"schema_version": 1, "id": "plain", "name": "Plain", "author": "A", "rig": "male"}"#, "plain");
        assert_eq!((plain.errors.len(), plain.warnings.len()), (0, 1));
        assert_eq!(plain.pack.unwrap().base, Base::Rig(Lead::Jason));
    }

    #[test]
    fn a_pack_with_anything_that_could_run_is_refused() {
        let d = folder("data-only");
        let pack = d.join("nova-flare");
        std::fs::create_dir_all(pack.join("outfits")).unwrap();
        std::fs::write(pack.join(FILE), SAMPLE).unwrap();
        std::fs::write(pack.join("outfits").join("night.json"), "{\"name\": \"Night\"}").unwrap();
        std::fs::write(pack.join("README.md"), "notes").unwrap();
        assert_eq!(check(&pack).errors, Vec::<String>::new());
        assert_eq!(check(&pack).pack.unwrap().folder, pack);
        std::fs::write(pack.join("powers.dll"), [0u8; 4]).unwrap();
        let r = check(&pack);
        assert_eq!(r.errors, ["powers.dll: packs are data only (json, md, txt, png, jpg files); this file is not read and the pack is refused"]);
        assert!(r.pack.is_none());
        std::fs::remove_file(pack.join("powers.dll")).unwrap();
        std::fs::write(pack.join("outfits").join("bad.json"), "{").unwrap();
        assert_eq!(check(&pack).errors, ["outfits\\bad.json: line 1: a member's name in quotes expected"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn import_takes_good_packs_and_leaves_bad_ones_and_off_is_kept_in_the_folder() {
        let d = folder("import");
        let good = d.join(IMPORT).join("nova-flare");
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(good.join(FILE), SAMPLE).unwrap();
        let bad = d.join(IMPORT).join("broken");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join(FILE), "{}").unwrap();
        assert_eq!(import(&d), ["broken: refused: schema_version: missing (1)", "nova-flare: imported (Nova Flare 1.0.0)"]);
        assert!(bad.exists() && !good.exists());
        let found = discover(&d);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id.as_str(), found[0].on, found[0].pack.as_ref().map(|p| p.name.as_str())), ("nova-flare", true, Ok("Nova Flare")));
        // Imported again over itself: still one, and its state is kept.
        set_on(&d, "nova-flare", false).unwrap();
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(good.join(FILE), SAMPLE.replace("\"version\": \"1.0.0\"", "\"version\": \"1.1.0\"")).unwrap();
        assert_eq!(import(&d), ["broken: refused: schema_version: missing (1)", "nova-flare: imported (Nova Flare 1.1.0)"]);
        let found = discover(&d);
        assert_eq!((found.len(), found[0].on, found[0].pack.as_ref().unwrap().version.as_str()), (1, false, "1.1.0"));
        set_on(&d, "nova-flare", true).unwrap();
        assert!(discover(&d)[0].on);
        // A folder that is not a pack is listed with why.
        std::fs::create_dir_all(d.join("broken")).unwrap();
        std::fs::write(d.join("broken").join(FILE), "{}").unwrap();
        assert_eq!(discover(&d)[0].pack, Err("schema_version: missing (1)".to_owned()));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn ready() -> Facts {
        Facts { session: Session::Ready, model: 0xA, original: 0xA, ..Facts::default() }
    }

    #[test]
    fn abilities_turn_on_and_off_by_their_keys_and_cooldowns_hold() {
        let (mut g, mut p, t) = (Stage::ready(), Powers::default(), Instant::now());
        let f = ready();
        p.start(&sample(), &mut g, t);
        assert_eq!(p.keys(), [b'F', b'H', 0x14, b'G', b'B']);
        // Flight: a toggle.
        assert_eq!(p.step(&[b'F'], 0, &f, t, &mut g).as_deref(), Some("Flight on."));
        assert!(g.flag(Flag::Loop(hook::LOOP_FREECAM_NOCLIP)));
        assert_eq!(g.tuned, [Tune::FlightSpeed(2.5)]);
        // Held on: nothing more. Let go and pressed again: off.
        assert_eq!(p.step(&[b'F'], 0, &f, t, &mut g), None);
        assert_eq!(p.step(&[], 0, &f, t, &mut g), None);
        assert_eq!(p.step(&[b'F'], 0, &f, t, &mut g).as_deref(), Some("Flight off."));
        assert!(!g.flag(Flag::Loop(hook::LOOP_FREECAM_NOCLIP)));
        // Hover ends flight, and the other way round.
        p.step(&[], 0, &f, t, &mut g);
        p.step(&[b'F'], 0, &f, t, &mut g);
        assert_eq!(p.step(&[b'H'], 0, &f, t, &mut g).as_deref(), Some("Hover on."));
        assert_eq!(p.on(), ["Hover"]);
        assert!(!g.flag(Flag::Loop(hook::LOOP_FREECAM_NOCLIP)));
        assert!(matches!(g.game.sent.last(), Some(Cmd::SetEntityFrozen(true))));
        // Super speed is on while held, by the pad's two buttons as well.
        let (lb, x) = (prefs::pad::LB, prefs::pad::X);
        assert_eq!(p.step(&[], lb, &f, t, &mut g), None);
        assert_eq!(p.step(&[], lb | x, &f, t, &mut g).as_deref(), Some("Super Speed on."));
        assert!(g.flag(Flag::Loop(hook::LOOP_SUPER_RUN)) && !g.flag(Flag::Loop(hook::LOOP_SUPER_JUMP)));
        assert_eq!(p.step(&[], lb, &f, t, &mut g).as_deref(), Some("Super Speed off."));
        assert!(!g.flag(Flag::Loop(hook::LOOP_SUPER_RUN)));
        // The beam: once per press, and not again within its three seconds.
        let sent = |g: &Stage| g.game.sent.iter().filter(|c| matches!(c, Cmd::OrbitalStrikeAtCrosshair)).count();
        assert_eq!(p.step(&[b'B'], 0, &f, t, &mut g).as_deref(), Some("Energy Beam: queued for the game."));
        p.step(&[], 0, &f, t, &mut g);
        assert_eq!(p.step(&[b'B'], 0, &f, t + Duration::from_secs(2), &mut g), None);
        p.step(&[], 0, &f, t + Duration::from_secs(2), &mut g);
        assert!(p.step(&[b'B'], 0, &f, t + Duration::from_secs(3), &mut g).is_some());
        assert_eq!(sent(&g), 2);
    }

    #[test]
    fn powers_stop_and_restore_on_death_session_change_and_another_character() {
        for (why, change) in [
            ("the character died", (|f: &mut Facts| f.dead = true) as fn(&mut Facts)),
            ("the game left the world", |f: &mut Facts| f.session = Session::Loading),
            ("the character changed", |f: &mut Facts| f.model = 0xB),
        ] {
            let (mut g, mut p, t) = (Stage::ready(), Powers::default(), Instant::now());
            let mut f = ready();
            // The player had Fast Run on from the menu: it is theirs to keep.
            g.set_flag(Flag::Loop(hook::LOOP_SUPER_RUN), true);
            p.start(&sample(), &mut g, t);
            p.step(&[b'G', 0x14, b'H'], 0, &f, t, &mut g);
            assert_eq!(p.on(), ["Hover", "Super Speed", "Super Strength"]);
            assert!(g.flag(Flag::Ex(hook::LOOP_EX_SUPER_PUNCH)) && g.flag(Flag::Loop(hook::LOOP_DAMAGE_MULT)));
            // The model seen once the pack's character has settled is its own.
            assert_eq!(p.step(&[b'G', 0x14, b'H'], 0, &f, t + SETTLE, &mut g), None);
            change(&mut f);
            let said = p.step(&[b'G', 0x14, b'H'], 0, &f, t + SETTLE, &mut g).unwrap();
            assert_eq!(said, format!("Nova Flare: powers off ({why}), 3 stopped."));
            assert_eq!(p.pack(), None);
            assert!(!g.flag(Flag::Ex(hook::LOOP_EX_SUPER_PUNCH)) && !g.flag(Flag::Loop(hook::LOOP_DAMAGE_MULT)));
            assert!(g.flag(Flag::Loop(hook::LOOP_SUPER_RUN)), "the player's own toggle stays");
            assert_eq!(g.tuned.last(), Some(&Tune::Damage(1.0)));
            assert!(matches!(g.game.sent.last(), Some(Cmd::SetEntityFrozen(false))));
            // Stopped: the keys do nothing more.
            assert_eq!(p.step(&[b'F'], 0, &ready(), t + SETTLE, &mut g), None);
            assert!(!g.flag(Flag::Loop(hook::LOOP_FREECAM_NOCLIP)));
        }
    }
}
