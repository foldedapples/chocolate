//! The cheat-definition file (`cheats.toml`): named entries the menu lists
//! on its pages, each a write of a value to the title's memory (once, or
//! kept there: frozen), a number the player sets, or a call of one of the
//! title's functions. Nothing here knows the game: every address comes
//! from the file, found at the start by a byte pattern in the title's
//! image, an offset into it, or a hash in a table of the title's
//! functions, then optionally through a chain of pointers.
//!
//! The format, key by key, is in `docs/CHOCOLATE-MENU.md`; the template
//! written beside the settings file on the first start is
//! [`TEMPLATE`]. An entry with `enabled = false` is listed, dimmed, with
//! only its name, page and kind checked: the template's entries are such,
//! waiting for the game's addresses.

use super::toml::{self, Table, Value};

/// The template the menu writes when there is no file.
pub const TEMPLATE: &str = include_str!("cheats.template.toml");

/// `file` with the template's entries it lacks (by id) added after its
/// own: a file written by an older version lists the new pages' entries
/// too. They are the template's placeholders, so nothing new is done.
pub fn with_template(mut file: File) -> File {
    let Ok(template) = parse(TEMPLATE) else { return file };
    for c in template.cheats {
        if !file.cheats.iter().any(|own| own.id == c.id) {
            file.cheats.push(c);
        }
    }
    file
}

/// The format this reader takes (`[meta] format`).
pub const FORMAT: i64 = 1;

/// The most pointers an address goes through, and the longest pattern.
const MOST_POINTERS: usize = 8;
const LONGEST_PATTERN: usize = 256;
/// The most arguments a call takes (the four of the x64 calling
/// convention's registers).
const MOST_ARGS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Player,
    Clothing,
    Character,
    Teleport,
    Vehicle,
    World,
    Weapons,
    Fun,
    Misc,
}

impl Page {
    pub const ALL: [Page; 9] =
        [Page::Player, Page::Clothing, Page::Character, Page::Teleport, Page::Vehicle, Page::World, Page::Weapons, Page::Fun, Page::Misc];

    pub fn key(self) -> &'static str {
        match self {
            Page::Player => "player",
            Page::Clothing => "clothing",
            Page::Character => "character",
            Page::Teleport => "teleport",
            Page::Vehicle => "vehicle",
            Page::World => "world",
            Page::Weapons => "weapons",
            Page::Fun => "fun",
            Page::Misc => "misc",
        }
    }

    fn parse(s: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.key() == s)
    }
}

/// How the menu shows an entry and what selecting it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// On and off: `on` written when switched on, `off` (or the bytes that
    /// were there) when switched off.
    Toggle,
    /// Done once when selected: a write, or a call.
    Button,
    /// A number the player chooses between `min` and `max`, written when
    /// set.
    Value,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "toggle" => Kind::Toggle,
            "button" => Kind::Button,
            "value" => Kind::Value,
            _ => return None,
        })
    }
}

/// The type of what is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    F32,
    F64,
    /// Raw bytes, as many as `on` has.
    Bytes,
}

impl Type {
    pub const NUMBERS: [Type; 10] =
        [Type::U8, Type::I8, Type::U16, Type::I16, Type::U32, Type::I32, Type::U64, Type::I64, Type::F32, Type::F64];

    pub fn key(self) -> &'static str {
        match self {
            Type::U8 => "u8",
            Type::I8 => "i8",
            Type::U16 => "u16",
            Type::I16 => "i16",
            Type::U32 => "u32",
            Type::I32 => "i32",
            Type::U64 => "u64",
            Type::I64 => "i64",
            Type::F32 => "f32",
            Type::F64 => "f64",
            Type::Bytes => "bytes",
        }
    }

    pub fn parse(s: &str) -> Option<Type> {
        Type::NUMBERS.into_iter().chain([Type::Bytes]).find(|t| t.key() == s)
    }

    /// Its size in bytes; 0 for [`Type::Bytes`].
    pub fn size(self) -> usize {
        match self {
            Type::U8 | Type::I8 => 1,
            Type::U16 | Type::I16 => 2,
            Type::U32 | Type::I32 | Type::F32 => 4,
            Type::U64 | Type::I64 | Type::F64 => 8,
            Type::Bytes => 0,
        }
    }

    pub fn float(self) -> bool {
        matches!(self, Type::F32 | Type::F64)
    }

    /// The bytes of `n` as this type (little-endian), if it fits.
    pub fn encode(self, n: Num) -> Option<Vec<u8>> {
        let int = |lo: i128, hi: i128| match n {
            Num::Int(i) if (lo..=hi).contains(&i128::from(i)) => Some(i),
            Num::Float(f) if f.fract() == 0.0 && (lo as f64..=hi as f64).contains(&f) => Some(f as i64),
            _ => None,
        };
        Some(match self {
            Type::U8 => vec![int(0, 0xFF)? as u8],
            Type::I8 => vec![int(-0x80, 0x7F)? as i8 as u8],
            Type::U16 => (int(0, 0xFFFF)? as u16).to_le_bytes().to_vec(),
            Type::I16 => (int(-0x8000, 0x7FFF)? as i16).to_le_bytes().to_vec(),
            Type::U32 => (int(0, 0xFFFF_FFFF)? as u32).to_le_bytes().to_vec(),
            Type::I32 => (int(i32::MIN.into(), i32::MAX.into())? as i32).to_le_bytes().to_vec(),
            // An integer of the file is an i64: a u64 above its range is
            // given as its bits (0xFFFF_FFFF_FFFF_FFFF reads as -1).
            Type::U64 => (int(i64::MIN.into(), i64::MAX.into())? as u64).to_le_bytes().to_vec(),
            Type::I64 => int(i64::MIN.into(), i64::MAX.into())?.to_le_bytes().to_vec(),
            Type::F32 => {
                let f = n.float();
                (f.is_finite() && f.abs() <= f64::from(f32::MAX)).then(|| (f as f32).to_le_bytes().to_vec())?
            }
            Type::F64 => n.float().is_finite().then(|| n.float().to_le_bytes().to_vec())?,
            Type::Bytes => return None,
        })
    }

    /// `bytes` (at least [`Type::size`] of them) read as this type.
    pub fn decode(self, bytes: &[u8]) -> Option<Num> {
        let b = bytes.get(..self.size())?;
        Some(match self {
            Type::U8 => Num::Int(i64::from(b[0])),
            Type::I8 => Num::Int(i64::from(b[0] as i8)),
            Type::U16 => Num::Int(i64::from(u16::from_le_bytes(b.try_into().ok()?))),
            Type::I16 => Num::Int(i64::from(i16::from_le_bytes(b.try_into().ok()?))),
            Type::U32 => Num::Int(i64::from(u32::from_le_bytes(b.try_into().ok()?))),
            Type::I32 => Num::Int(i64::from(i32::from_le_bytes(b.try_into().ok()?))),
            Type::U64 | Type::I64 => Num::Int(i64::from_le_bytes(b.try_into().ok()?)),
            Type::F32 => Num::Float(f64::from(f32::from_le_bytes(b.try_into().ok()?))),
            Type::F64 => Num::Float(f64::from_le_bytes(b.try_into().ok()?)),
            Type::Bytes => return None,
        })
    }
}

/// A number of the file: integers keep all their 64 bits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    pub fn float(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(f) => f,
        }
    }
}

impl std::fmt::Display for Num {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Num::Int(i) => write!(f, "{i}"),
            Num::Float(v) => {
                let t = format!("{v:.3}");
                f.write_str(t.trim_end_matches('0').trim_end_matches('.'))
            }
        }
    }
}

/// The image an address is in: the title's executable, or one of its DLLs
/// by file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Module {
    Main,
    Named(String),
}

/// Where an address starts.
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// The one place in the module's image where `pattern` matches (`None`
    /// a byte that may be anything), plus `offset`; with `rip_relative`,
    /// the 32-bit displacement there is followed as an instruction's
    /// (the address after it plus the displacement).
    Pattern { module: Module, pattern: Vec<Option<u8>>, offset: i64, rip_relative: bool },
    /// The module's base plus `rva`.
    Rva { module: Module, rva: u64 },
    /// The function of the natives table (`[natives]`) whose hash this is.
    Native { hash: u64 },
}

/// An address: where it starts, then for each pointer offset `o`, the
/// pointer read there plus `o`.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub start: Start,
    pub pointers: Vec<i64>,
}

/// What an entry does.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Writes `on` (when switched on or selected), and `off` when switched
    /// off (`None`: the bytes that were there before). Frozen: written
    /// again every tick while on.
    Write { at: Place, ty: Type, on: Vec<u8>, off: Option<Vec<u8>>, freeze: bool },
    /// A number between `min` and `max` in steps of `step`, `default` at
    /// first.
    Number { at: Place, ty: Type, min: Num, max: Num, step: Num, default: Num, freeze: bool },
    /// Calls the function at `at` with up to four integer arguments.
    Call { at: Place, args: Vec<i64> },
    /// A disabled entry: listed, nothing done.
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cheat {
    pub id: String,
    pub name: String,
    pub about: String,
    pub page: Page,
    pub kind: Kind,
    pub enabled: bool,
    pub effect: Effect,
    /// The line of its `[[cheat]]`.
    pub line: usize,
}

/// The table of the title's functions by hash, for `native =` entries.
#[derive(Debug, Clone, PartialEq)]
pub struct Natives {
    /// Where the table starts.
    pub at: Place,
    /// Bytes from one entry to the next; where in an entry its hash (a
    /// u64) and its function's address (a u64) are; how many entries.
    pub stride: u64,
    pub hash_at: u64,
    pub function_at: u64,
    pub count: u64,
}

/// A file read: its entries, and what was wrong with the others.
#[derive(Debug, Clone, Default)]
pub struct File {
    /// `[meta] build`: what the file's addresses were found in, shown by
    /// the menu (it cannot tell builds apart itself).
    pub build: String,
    pub game: String,
    pub natives: Option<Natives>,
    pub cheats: Vec<Cheat>,
    /// One line per entry left out, and per other mistake.
    pub problems: Vec<String>,
}

const COMMON: &[&str] = &["id", "name", "about", "page", "kind", "enabled"];
const PLACE: &[&str] = &["module", "pattern", "offset", "rip_relative", "rva", "native", "pointers"];
const WRITE: &[&str] = &["type", "on", "off", "freeze"];
const NUMBER: &[&str] = &["type", "min", "max", "step", "default", "freeze"];
const CALL: &[&str] = &["call"];

/// One entry's reader: its table and the mistakes found.
struct Entry<'a> {
    t: &'a Table,
    what: String,
}

impl Entry<'_> {
    fn fail<T>(&self, key: &str, why: impl std::fmt::Display) -> Result<T, String> {
        let line = self.t.line_of(key).unwrap_or(self.t.line);
        Err(format!("{} (line {line}): {key}: {why}", self.what))
    }

    fn string(&self, key: &str) -> Result<Option<String>, String> {
        match self.t.get(key) {
            None => Ok(None),
            Some(Value::Str(s)) => Ok(Some(s.clone())),
            Some(v) => self.fail(key, format!("a string was expected, not {}", v.kind())),
        }
    }

    fn need_string(&self, key: &str) -> Result<String, String> {
        match self.string(key)? {
            Some(s) if !s.trim().is_empty() => Ok(s),
            _ => self.fail(key, "missing"),
        }
    }

    fn int(&self, key: &str) -> Result<Option<i64>, String> {
        match self.t.get(key) {
            None => Ok(None),
            Some(Value::Int(i)) => Ok(Some(*i)),
            Some(v) => self.fail(key, format!("an integer was expected, not {}", v.kind())),
        }
    }

    fn bool(&self, key: &str) -> Result<Option<bool>, String> {
        match self.t.get(key) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(v) => self.fail(key, format!("true or false was expected, not {}", v.kind())),
        }
    }

    fn num(&self, key: &str) -> Result<Option<Num>, String> {
        match self.t.get(key) {
            None => Ok(None),
            Some(Value::Int(i)) => Ok(Some(Num::Int(*i))),
            Some(Value::Float(f)) => Ok(Some(Num::Float(*f))),
            Some(v) => self.fail(key, format!("a number was expected, not {}", v.kind())),
        }
    }

    fn only(&self, allowed: &[&[&str]]) -> Result<(), String> {
        for key in self.t.keys() {
            if !allowed.iter().any(|set| set.contains(&key)) {
                return self.fail(key, "not a key of this kind of entry (a typo?)");
            }
        }
        Ok(())
    }

    fn place(&self) -> Result<Place, String> {
        let module = match self.string("module")?.as_deref() {
            None | Some("main") => Module::Main,
            Some(name) => Module::Named(name.to_ascii_lowercase()),
        };
        let pattern = self.string("pattern")?;
        let rva = self.int("rva")?;
        let native = self.int("native")?;
        let start = match (pattern, rva, native) {
            (Some(p), None, None) => {
                let pattern = parse_pattern(&p).or_else(|why| self.fail("pattern", why))?;
                Start::Pattern {
                    module,
                    pattern,
                    offset: self.int("offset")?.unwrap_or(0),
                    rip_relative: self.bool("rip_relative")?.unwrap_or(false),
                }
            }
            (None, Some(rva), None) if rva >= 0 => Start::Rva { module, rva: rva as u64 },
            (None, Some(_), None) => return self.fail("rva", "below zero"),
            (None, None, Some(hash)) => Start::Native { hash: hash as u64 },
            (None, None, None) => return self.fail("pattern", "where it is: one of pattern, rva or native"),
            _ => return self.fail("pattern", "only one of pattern, rva and native"),
        };
        if !matches!(start, Start::Pattern { .. }) {
            for key in ["offset", "rip_relative"] {
                if self.t.get(key).is_some() {
                    return self.fail(key, "only with pattern");
                }
            }
        }
        if matches!(start, Start::Native { .. }) && self.t.get("module").is_some() {
            return self.fail("module", "not with native (the natives table says where)");
        }
        let pointers = match self.t.get("pointers") {
            None => Vec::new(),
            Some(Value::Array(items)) => {
                let mut out = Vec::new();
                for v in items {
                    match v.as_int() {
                        Some(i) => out.push(i),
                        None => return self.fail("pointers", "integers (offsets) were expected"),
                    }
                }
                if out.len() > MOST_POINTERS {
                    return self.fail("pointers", format!("at most {MOST_POINTERS}"));
                }
                out
            }
            Some(v) => return self.fail("pointers", format!("an array was expected, not {}", v.kind())),
        };
        Ok(Place { start, pointers })
    }

    fn ty(&self) -> Result<Type, String> {
        let t = self.need_string("type")?;
        Type::parse(&t).ok_or(()).or_else(|()| self.fail("type", format!("`{t}` is not one of u8 i8 u16 i16 u32 i32 u64 i64 f32 f64 bytes")))
    }

    /// `on` or `off` as bytes of `ty`.
    fn data(&self, key: &str, ty: Type) -> Result<Option<Vec<u8>>, String> {
        let Some(v) = self.t.get(key) else { return Ok(None) };
        if ty == Type::Bytes {
            let bytes = match v {
                Value::Str(s) => parse_pattern(s)
                    .ok()
                    .and_then(|p| p.into_iter().collect::<Option<Vec<u8>>>()),
                Value::Array(items) => items
                    .iter()
                    .map(|i| i.as_int().and_then(|b| u8::try_from(b).ok()))
                    .collect(),
                _ => None,
            };
            return match bytes {
                Some(b) if !b.is_empty() && b.len() <= LONGEST_PATTERN => Ok(Some(b)),
                _ => self.fail(key, "bytes as \"90 90 EB\" or [0x90, 0x90, 0xEB], 1 to 256 of them"),
            };
        }
        let n = self.num(key)?.expect("present");
        match ty.encode(n) {
            Some(b) => Ok(Some(b)),
            None => self.fail(key, format!("{n} is not a value of {}", ty.key())),
        }
    }
}

/// `"48 8B 05 ?? ?? ?? ??"`: two hex digits a byte, `?` or `??` any byte.
pub fn parse_pattern(text: &str) -> Result<Vec<Option<u8>>, String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        match word {
            "?" | "??" => out.push(None),
            w if w.len() == 2 => match u8::from_str_radix(w, 16) {
                Ok(b) => out.push(Some(b)),
                Err(_) => return Err(format!("`{w}` is not a byte (two hex digits, or ??)")),
            },
            w => return Err(format!("`{w}` is not a byte (two hex digits, or ??)")),
        }
    }
    if out.is_empty() {
        return Err("empty".into());
    }
    if out.len() > LONGEST_PATTERN {
        return Err(format!("longer than {LONGEST_PATTERN} bytes"));
    }
    if out.iter().all(Option::is_none) {
        return Err("only wildcards: it would match anywhere".into());
    }
    Ok(out)
}

fn cheat(t: &Table, index: usize) -> Result<Cheat, String> {
    let what = match t.get("id").and_then(Value::as_str) {
        Some(id) => format!("cheat `{id}`"),
        None => format!("cheat #{}", index + 1),
    };
    let e = Entry { t, what };
    let id = e.need_string("id")?;
    if !id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'.' | b'-')) {
        return e.fail("id", "lower-case letters, digits, `_`, `.` and `-` only");
    }
    let name = e.need_string("name")?;
    let about = e.string("about")?.unwrap_or_default();
    let page_text = e.need_string("page")?;
    let page = Page::parse(&page_text)
        .ok_or(())
        .or_else(|()| e.fail("page", format!("`{page_text}` is not one of player, vehicle, world, weapons, misc")))?;
    let kind_text = e.need_string("kind")?;
    let kind = Kind::parse(&kind_text)
        .ok_or(())
        .or_else(|()| e.fail("kind", format!("`{kind_text}` is not one of toggle, button, value")))?;
    let enabled = e.bool("enabled")?.unwrap_or(true);
    if !enabled {
        // Waiting for its addresses: only the keys are checked.
        e.only(&[COMMON, PLACE, WRITE, NUMBER, CALL])?;
        return Ok(Cheat { id, name, about, page, kind, enabled, effect: Effect::None, line: t.line });
    }
    let call = t.get("call").is_some();
    let effect = match kind {
        Kind::Button if call => {
            e.only(&[COMMON, PLACE, CALL])?;
            let at = e.place()?;
            let args = match t.get("call") {
                Some(Value::Table(c)) => {
                    let ce = Entry { t: c, what: e.what.clone() };
                    ce.only(&[&["args"]])?;
                    match c.get("args") {
                        None => Vec::new(),
                        Some(Value::Array(items)) => {
                            let args: Option<Vec<i64>> = items.iter().map(Value::as_int).collect();
                            match args {
                                Some(a) if a.len() <= MOST_ARGS => a,
                                _ => return e.fail("call", format!("args: at most {MOST_ARGS} integers")),
                            }
                        }
                        Some(_) => return e.fail("call", "args: an array of integers"),
                    }
                }
                _ => return e.fail("call", "a table: call = { args = [...] }"),
            };
            Effect::Call { at, args }
        }
        Kind::Toggle | Kind::Button => {
            if call {
                return e.fail("call", "only a button calls");
            }
            e.only(&[COMMON, PLACE, WRITE])?;
            let at = e.place()?;
            let ty = e.ty()?;
            let Some(on) = e.data("on", ty)? else { return e.fail("on", "missing: the value written") };
            let off = e.data("off", ty)?;
            if ty == Type::Bytes && off.as_ref().is_some_and(|o| o.len() != on.len()) {
                return e.fail("off", "as many bytes as on");
            }
            let freeze = e.bool("freeze")?.unwrap_or(false);
            if kind == Kind::Button && (freeze || off.is_some()) {
                return e.fail(if freeze { "freeze" } else { "off" }, "only for a toggle");
            }
            Effect::Write { at, ty, on, off, freeze }
        }
        Kind::Value => {
            e.only(&[COMMON, PLACE, NUMBER])?;
            let at = e.place()?;
            let ty = e.ty()?;
            if ty == Type::Bytes {
                return e.fail("type", "a value is a number type");
            }
            let get = |key: &str| -> Result<Num, String> {
                match e.num(key)? {
                    Some(n) if ty.encode(n).is_some() => Ok(n),
                    Some(n) => e.fail(key, format!("{n} is not a value of {}", ty.key())),
                    None => e.fail(key, "missing"),
                }
            };
            let (min, max) = (get("min")?, get("max")?);
            let step = match e.num("step")? {
                None => Num::Int(1),
                Some(s) if s.float() > 0.0 && s.float().is_finite() => s,
                Some(_) => return e.fail("step", "above zero"),
            };
            if !ty.float() && matches!(step, Num::Float(f) if f.fract() != 0.0) {
                return e.fail("step", "whole for an integer type");
            }
            let default = match e.num("default")? {
                None => min,
                Some(d) => d,
            };
            if min.float() > max.float() {
                return e.fail("min", "above max");
            }
            if !(min.float()..=max.float()).contains(&default.float()) {
                return e.fail("default", "outside min..max");
            }
            Effect::Number { at, ty, min, max, step, default, freeze: e.bool("freeze")?.unwrap_or(false) }
        }
    };
    Ok(Cheat { id, name, about, page, kind, enabled, effect, line: t.line })
}

fn natives(t: &Table) -> Result<Natives, String> {
    let e = Entry { t, what: "[natives]".into() };
    e.only(&[PLACE, &["stride", "hash_at", "function_at", "count"]])?;
    let at = e.place()?;
    if matches!(at.start, Start::Native { .. }) {
        return e.fail("native", "the table cannot be found through itself");
    }
    let need = |key: &str| -> Result<u64, String> {
        match e.int(key)? {
            Some(v) if v >= 0 => Ok(v as u64),
            Some(_) => e.fail(key, "below zero"),
            None => e.fail(key, "missing"),
        }
    };
    let (stride, hash_at, function_at, count) = (need("stride")?, need("hash_at")?, need("function_at")?, need("count")?);
    // At most 4 KiB an entry: each lookup reads one into a buffer of that
    // size, so a huge stride would ask for more memory than there is.
    if !(8..=4096).contains(&stride) || hash_at > stride - 8 || function_at > stride - 8 {
        return e.fail("stride", "an entry (8 to 4096 bytes) holds its 8-byte hash and 8-byte address");
    }
    if count == 0 || count > 1 << 20 {
        return e.fail("count", "1 to 1048576");
    }
    Ok(Natives { at, stride, hash_at, function_at, count })
}

/// Reads a cheat file. A mistake in an entry leaves that entry out (and is
/// listed in [`File::problems`]); a file that is not TOML gives an error.
pub fn parse(text: &str) -> Result<File, toml::Error> {
    let root = toml::parse(text)?;
    let mut file = File::default();
    for key in root.keys() {
        if !matches!(key, "meta" | "natives" | "cheat") {
            file.problems.push(format!("line {}: `{key}` is not a part of a cheat file (meta, natives, cheat)", root.line_of(key).unwrap_or(0)));
        }
    }
    if let Some(meta) = root.table("meta") {
        let format = meta.get("format").and_then(Value::as_int);
        if format != Some(FORMAT) {
            return Err(toml::Error {
                line: meta.line_of("format").unwrap_or(meta.line),
                what: format!("[meta] format = {FORMAT} is the format this menu reads"),
            });
        }
        file.build = meta.get("build").and_then(Value::as_str).unwrap_or_default().to_owned();
        file.game = meta.get("game").and_then(Value::as_str).unwrap_or_default().to_owned();
    } else if root.get("meta").is_some() {
        return Err(toml::Error { line: root.line_of("meta").unwrap_or(0), what: "meta must be a [meta] table".into() });
    } else {
        return Err(toml::Error { line: 1, what: format!("no [meta] table with format = {FORMAT}") });
    }
    if let Some(n) = root.table("natives") {
        match natives(n) {
            Ok(n) => file.natives = Some(n),
            Err(why) => file.problems.push(why),
        }
    }
    for (i, t) in root.tables("cheat").into_iter().enumerate() {
        match cheat(t, i) {
            Ok(c) if file.cheats.iter().any(|o| o.id == c.id) => {
                file.problems.push(format!("cheat `{}` (line {}): the id is used twice; the second is left out", c.id, c.line));
            }
            Ok(c) if matches!(c.effect, Effect::Call { at: Place { start: Start::Native { .. }, .. }, .. } | Effect::Write { at: Place { start: Start::Native { .. }, .. }, .. } | Effect::Number { at: Place { start: Start::Native { .. }, .. }, .. })
                && file.natives.is_none() =>
            {
                file.problems.push(format!("cheat `{}` (line {}): native = needs a [natives] table", c.id, c.line));
            }
            Ok(c) => file.cheats.push(c),
            Err(why) => file.problems.push(why),
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "[meta]\nformat = 1\ngame = \"test\"\n";

    fn one(body: &str) -> Result<Cheat, String> {
        let f = parse(&format!("{HEAD}[[cheat]]\n{body}")).map_err(|e| e.to_string())?;
        match (f.cheats.first(), f.problems.first()) {
            (Some(c), None) => Ok(c.clone()),
            (_, Some(p)) => Err(p.clone()),
            (None, None) => Err("nothing".into()),
        }
    }

    #[test]
    fn template_reads_cleanly() {
        let f = parse(TEMPLATE).expect("the template is TOML");
        assert!(f.problems.is_empty(), "{:?}", f.problems);
        assert!(!f.cheats.is_empty());
        // Every entry of the template waits for the game's addresses.
        assert!(f.cheats.iter().all(|c| !c.enabled && c.effect == Effect::None));
        for page in [Page::Player, Page::Clothing, Page::Character, Page::Teleport, Page::Vehicle, Page::World, Page::Weapons, Page::Fun] {
            assert!(f.cheats.iter().any(|c| c.page == page), "{page:?}");
        }
        // Nothing of online play.
        assert!(f.cheats.iter().all(|c| !c.name.to_ascii_lowercase().contains("online")));
    }

    #[test]
    fn an_older_file_gets_the_new_pages_placeholders() {
        // A file of its own: one set-up entry, and none of the new pages.
        let own = "[meta]\nformat = 1\n[[cheat]]\nid = \"player.god_mode\"\nname = \"Mine\"\npage = \"player\"\nkind = \"toggle\"\nrva = 0x10\ntype = \"u8\"\non = 1\n";
        let f = with_template(parse(own).unwrap());
        let mine: Vec<_> = f.cheats.iter().filter(|c| c.id == "player.god_mode").collect();
        assert_eq!(mine.len(), 1, "its own entry is kept, not doubled");
        assert_eq!(mine[0].name, "Mine");
        assert!(mine[0].enabled);
        for page in [Page::Clothing, Page::Character, Page::Teleport, Page::Fun] {
            assert!(f.cheats.iter().any(|c| c.page == page && !c.enabled), "{page:?}");
        }
        assert_eq!(f.cheats[0].id, "player.god_mode", "its own first");
    }

    #[test]
    fn toggle_with_pattern_and_pointers() {
        let c = one("id = \"p.god\"\nname = \"God\"\npage = \"player\"\nkind = \"toggle\"\npattern = \"48 8B 05 ?? ?? ?? ??\"\noffset = 3\nrip_relative = true\npointers = [0x8, 0x280]\ntype = \"f32\"\non = 1000.0\nfreeze = true\n").unwrap();
        assert_eq!(c.page, Page::Player);
        match c.effect {
            Effect::Write { at, ty, on, off, freeze } => {
                assert_eq!(ty, Type::F32);
                assert_eq!(on, 1000.0f32.to_le_bytes());
                assert_eq!(off, None);
                assert!(freeze);
                assert_eq!(at.pointers, vec![8, 0x280]);
                assert_eq!(
                    at.start,
                    Start::Pattern { module: Module::Main, pattern: vec![Some(0x48), Some(0x8B), Some(5), None, None, None, None], offset: 3, rip_relative: true }
                );
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn value_and_bytes_and_call() {
        let v = one("id = \"w.hour\"\nname = \"Hour\"\npage = \"world\"\nkind = \"value\"\nrva = 0x1000\ntype = \"i32\"\nmin = 0\nmax = 23\ndefault = 12\n").unwrap();
        assert!(matches!(v.effect, Effect::Number { min: Num::Int(0), max: Num::Int(23), default: Num::Int(12), step: Num::Int(1), .. }));
        let b = one("id = \"x\"\nname = \"N\"\npage = \"misc\"\nkind = \"toggle\"\nmodule = \"Other.DLL\"\nrva = 16\ntype = \"bytes\"\non = \"90 90\"\noff = [0x74, 0x05]\n").unwrap();
        match b.effect {
            Effect::Write { at, on, off, .. } => {
                assert_eq!(at.start, Start::Rva { module: Module::Named("other.dll".into()), rva: 16 });
                assert_eq!(on, vec![0x90, 0x90]);
                assert_eq!(off, Some(vec![0x74, 0x05]));
            }
            e => panic!("{e:?}"),
        }
        let c = one("id = \"c\"\nname = \"C\"\npage = \"vehicle\"\nkind = \"button\"\nrva = 0x20\ncall = { args = [1, -2] }\n").unwrap();
        assert_eq!(c.effect, Effect::Call { at: Place { start: Start::Rva { module: Module::Main, rva: 0x20 }, pointers: vec![] }, args: vec![1, -2] });
    }

    #[test]
    fn mistakes_leave_the_entry_out() {
        let base = "id = \"a\"\nname = \"A\"\npage = \"player\"\nkind = \"toggle\"\ntype = \"u8\"\non = 1\n";
        for (extra, says) in [
            ("", "where it is"),
            ("rva = 1\npattern = \"90\"\n", "only one of"),
            ("rva = 1\ntyp = \"u8\"\n", "typo"),
            ("pattern = \"?? ??\"\n", "only wildcards"),
            ("pattern = \"9\"\n", "not a byte"),
            ("rva = -1\n", "below zero"),
            ("rva = 1\noffset = 2\n", "only with pattern"),
            ("rva = 1\npointers = [1,2,3,4,5,6,7,8,9]\n", "at most"),
        ] {
            let err = one(&format!("{base}{extra}")).unwrap_err();
            assert!(err.contains(says), "{extra:?}: {err}");
        }
        assert!(one("id = \"a\"\nname = \"A\"\npage = \"player\"\nkind = \"toggle\"\nrva = 1\ntype = \"u8\"\non = 256\n").unwrap_err().contains("not a value of u8"));
        assert!(one("id = \"a\"\nname = \"A\"\npage = \"lobby\"\nkind = \"toggle\"\n").unwrap_err().contains("page"));
        assert!(one("id = \"A\"\nname = \"A\"\npage = \"player\"\nkind = \"toggle\"\n").unwrap_err().contains("lower-case"));
        assert!(one("id = \"a\"\nname = \"A\"\npage = \"world\"\nkind = \"value\"\nrva = 1\ntype = \"i32\"\nmin = 5\nmax = 1\n").unwrap_err().contains("above max"));
        assert!(one("id = \"a\"\nname = \"A\"\npage = \"world\"\nkind = \"value\"\nrva = 1\ntype = \"u8\"\nmin = 0\nmax = 9\nstep = 0.5\n").unwrap_err().contains("whole"));
        assert!(one("id = \"a\"\nname = \"A\"\npage = \"world\"\nkind = \"button\"\nrva = 1\ncall = { args = [1,2,3,4,5] }\n").unwrap_err().contains("at most 4"));
        assert!(one("id = \"a\"\nname = \"A\"\npage = \"world\"\nkind = \"button\"\nrva = 1\ntype = \"u8\"\non = 1\nfreeze = true\n").unwrap_err().contains("only for a toggle"));
    }

    #[test]
    fn duplicates_natives_and_meta() {
        let entry = "[[cheat]]\nid = \"a\"\nname = \"A\"\npage = \"player\"\nkind = \"button\"\nnative = 0x1234\ncall = {}\n";
        let f = parse(&format!("{HEAD}{entry}{entry}")).unwrap();
        assert!(f.cheats.is_empty());
        assert!(f.problems.iter().all(|p| p.contains("[natives]") || p.contains("twice")), "{:?}", f.problems);
        let natives = "[natives]\npattern = \"48 8D 0D ?? ?? ?? ??\"\noffset = 3\nrip_relative = true\nstride = 16\nhash_at = 0\nfunction_at = 8\ncount = 100\n";
        let f = parse(&format!("{HEAD}{natives}{entry}")).unwrap();
        assert_eq!(f.cheats.len(), 1, "{:?}", f.problems);
        assert_eq!(f.natives.as_ref().unwrap().stride, 16);
        assert!(parse("[meta]\nformat = 2\n").is_err());
        assert!(parse("x = 1\n").is_err());
        let f = parse(&format!("{HEAD}[natives]\nrva = 1\nstride = 8\nhash_at = 0\nfunction_at = 8\ncount = 1\n")).unwrap();
        assert!(f.natives.is_none() && f.problems[0].contains("stride"));
        // A huge stride or an offset past the entry is refused.
        for bad in ["stride = 16\nhash_at = 9223372036854775807\nfunction_at = 8", "stride = 9223372036854775807\nhash_at = 0\nfunction_at = 8"] {
            let f = parse(&format!("{HEAD}[natives]\nrva = 1\n{bad}\ncount = 1\n")).unwrap();
            assert!(f.natives.is_none() && f.problems[0].contains("stride"), "{bad}");
        }
    }

    #[test]
    fn encode_decode() {
        assert_eq!(Type::I8.encode(Num::Int(-1)), Some(vec![0xFF]));
        assert_eq!(Type::U16.encode(Num::Float(2.0)), Some(vec![2, 0]));
        assert_eq!(Type::U16.encode(Num::Float(2.5)), None);
        assert_eq!(Type::U32.encode(Num::Int(-1)), None);
        assert_eq!(Type::U64.encode(Num::Int(-1)), Some(vec![0xFF; 8]));
        assert_eq!(Type::F32.encode(Num::Float(f64::NAN)), None);
        for t in Type::NUMBERS {
            let b = t.encode(Num::Int(5)).unwrap();
            assert_eq!(b.len(), t.size());
            assert_eq!(t.decode(&b).unwrap().float(), 5.0, "{t:?}");
        }
        assert_eq!(Num::Float(2.50).to_string(), "2.5");
    }
}
