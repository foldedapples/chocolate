//! The menu's own settings (`chocolate-menu.toml`, beside the layer's
//! settings file): the key and the pad buttons that open it, its side of
//! the screen, the game speed to start at, the amount a deposit is, the
//! vehicle the first page spawns and the favorites. Saved and loaded from
//! the menu's Settings page (favorites and choices as they change); read at
//! the start.

use super::toml::{self, Value};

/// The keys that may open the menu: none the layer or its diagnostics
/// take (F7 to F10). Name and virtual key.
pub const KEYS: [(&str, u8); 12] = [
    ("F11", 0x7A),
    ("F12", 0x7B),
    ("F6", 0x75),
    ("F5", 0x74),
    ("F4", 0x73),
    ("F3", 0x72),
    ("F2", 0x71),
    ("F1", 0x70),
    ("Insert", 0x2D),
    ("Home", 0x24),
    ("End", 0x23),
    ("Delete", 0x2E),
];

/// Pad buttons (GameInput's bits).
#[allow(dead_code)] // the whole set, for combinations to come
pub mod pad {
    pub const MENU: u32 = 0x1;
    pub const VIEW: u32 = 0x2;
    pub const A: u32 = 0x4;
    pub const B: u32 = 0x8;
    pub const X: u32 = 0x10;
    pub const Y: u32 = 0x20;
    pub const UP: u32 = 0x40;
    pub const DOWN: u32 = 0x80;
    pub const LEFT: u32 = 0x100;
    pub const RIGHT: u32 = 0x200;
    pub const LB: u32 = 0x400;
    pub const RB: u32 = 0x800;
    pub const LS: u32 = 0x1000;
    pub const RS: u32 = 0x2000;
}

/// The pad combinations that may open the menu: held together. `0` is
/// none (the pad does not open it).
pub const COMBOS: [(&str, u32); 5] = [
    ("RB + Left", pad::RB | pad::LEFT),
    ("LB + RB + Down", pad::LB | pad::RB | pad::DOWN),
    ("View + RS", pad::VIEW | pad::RS),
    ("View + LB", pad::VIEW | pad::LB),
    ("none", 0),
];

/// The game speeds offered.
pub const SPEEDS: [f64; 11] = [0.1, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0];

/// What a favorite is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FavKind {
    Vehicle,
    Weapon,
    Place,
    Outfit,
}

impl FavKind {
    const ALL: [(FavKind, &'static str); 4] =
        [(FavKind::Vehicle, "vehicle"), (FavKind::Weapon, "weapon"), (FavKind::Place, "place"), (FavKind::Outfit, "outfit")];

    pub fn word(self) -> &'static str {
        FavKind::ALL.iter().find(|k| k.0 == self).map_or("", |k| k.1)
    }
}

/// A favorite: a row of a catalog (by the catalog's own key for it) and
/// the name it had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fav {
    pub kind: FavKind,
    pub key: u64,
    pub name: String,
}

impl Fav {
    /// As the file has it: `vehicle:1A2B:Name`.
    pub fn text(&self) -> String {
        format!("{}:{:X}:{}", self.kind.word(), self.key, self.name)
    }

    pub fn parse(text: &str) -> Option<Fav> {
        let mut parts = text.splitn(3, ':');
        let (kind, key, name) = (parts.next()?, parts.next()?, parts.next()?);
        let kind = FavKind::ALL.iter().find(|k| k.1 == kind)?.0;
        let key = u64::from_str_radix(key, 16).ok()?;
        (!name.trim().is_empty()).then(|| Fav { kind, key, name: name.trim().to_owned() })
    }
}

/// The most favorites kept.
pub const MOST_FAVORITES: usize = 64;
/// The amounts a deposit steps through.
pub const DEPOSITS: [i64; 7] = [1_000, 10_000, 50_000, 100_000, 500_000, 1_000_000, 10_000_000];

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// Index into [`KEYS`].
    pub key: usize,
    /// Index into [`COMBOS`].
    pub combo: usize,
    /// On the right of the screen (else the left).
    pub right: bool,
    /// Start at `speed` (else at 1x).
    pub keep_speed: bool,
    pub speed: f64,
    /// What one press of "Add to BuckMe Bank" deposits.
    pub deposit: i64,
    /// The player is seated in a vehicle spawned.
    pub enter: bool,
    /// The vehicle the first page's "Spawn Vehicle" spawns.
    pub vehicle: Option<Fav>,
    pub favorites: Vec<Fav>,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { key: 0, combo: 0, right: true, keep_speed: false, speed: 1.0, deposit: 100_000, enter: true, vehicle: None, favorites: Vec::new() }
    }
}

impl Prefs {
    pub fn key_name(&self) -> &'static str {
        KEYS[self.key].0
    }

    pub fn virtual_key(&self) -> u8 {
        KEYS[self.key].1
    }

    pub fn combo_name(&self) -> &'static str {
        COMBOS[self.combo].0
    }

    pub fn combo_bits(&self) -> u32 {
        COMBOS[self.combo].1
    }

    /// The file's text.
    pub fn text(&self) -> String {
        format!(
            "# Chocolate Menu settings: written by the menu (Settings > Save menu settings).\n\
             # open_key: {keys}\n\
             open_key = {}\n\
             # pad_combo: {combos}\n\
             pad_combo = {}\n\
             # side: right or left\n\
             side = {}\n\
             # Start at game_speed (else at 1x); 0.1 to 4.\n\
             keep_game_speed = {}\n\
             game_speed = {}\n\
             # What one press of Add to BuckMe Bank deposits, in dollars.\n\
             deposit = {}\n\
             # Seat the player in a vehicle spawned.\n\
             enter_after_spawn = {}\n\
             {vehicle}\
             # Favorites: kind:key:name (the menu writes them; Tab or Y on a row).\n\
             favorites = [{favorites}]\n",
            toml::quote(self.key_name()),
            toml::quote(self.combo_name()),
            toml::quote(if self.right { "right" } else { "left" }),
            self.keep_speed,
            format_speed(self.speed),
            self.deposit,
            self.enter,
            vehicle = self.vehicle.as_ref().map_or(String::new(), |v| format!("spawn_vehicle = {}\n", toml::quote(&v.text()))),
            favorites = self.favorites.iter().map(|f| toml::quote(&f.text())).collect::<Vec<_>>().join(", "),
            keys = KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", "),
            combos = COMBOS.iter().map(|c| c.0).collect::<Vec<_>>().join(", "),
        )
    }

    /// Reads the file's text: the values it gives over the defaults, and a
    /// line for each one that is wrong.
    pub fn parse(text: &str) -> (Prefs, Vec<String>) {
        let mut p = Prefs::default();
        let mut wrong = Vec::new();
        let root = match toml::parse(text) {
            Ok(r) => r,
            Err(e) => return (p, vec![e.to_string()]),
        };
        for (key, value, line) in &root.entries {
            let mut bad = |what: &str| wrong.push(format!("line {line}: {key}: {what}"));
            match (key.as_str(), value) {
                ("open_key", Value::Str(s)) => match KEYS.iter().position(|k| k.0.eq_ignore_ascii_case(s)) {
                    Some(i) => p.key = i,
                    None => bad("not one of the keys offered"),
                },
                ("pad_combo", Value::Str(s)) => {
                    let squash = |t: &str| t.replace(' ', "").to_ascii_lowercase();
                    match COMBOS.iter().position(|c| squash(c.0) == squash(s)) {
                        Some(i) => p.combo = i,
                        None => bad("not one of the combinations offered"),
                    }
                }
                ("side", Value::Str(s)) if s == "right" || s == "left" => p.right = s == "right",
                ("keep_game_speed", Value::Bool(b)) => p.keep_speed = *b,
                ("game_speed", v) => match v.as_number() {
                    Some(s) if (super::clock::SLOWEST..=super::clock::FASTEST).contains(&s) => p.speed = s,
                    _ => bad("a number from 0.1 to 4"),
                },
                ("deposit", v) => match v.as_int() {
                    Some(n) if (1..=super::actions::MOST_DEPOSIT).contains(&n) => p.deposit = n,
                    _ => bad("a whole number of dollars from 1 to 2,000,000,000"),
                },
                ("enter_after_spawn", Value::Bool(b)) => p.enter = *b,
                ("spawn_vehicle", Value::Str(s)) => match Fav::parse(s).filter(|f| f.kind == FavKind::Vehicle) {
                    Some(f) => p.vehicle = Some(f),
                    None => bad("not a vehicle as the menu writes it"),
                },
                ("favorites", Value::Array(list)) => {
                    for item in list.iter().take(MOST_FAVORITES) {
                        match item.as_str().and_then(Fav::parse) {
                            Some(f) if !p.favorites.contains(&f) => p.favorites.push(f),
                            Some(_) => {}
                            None => bad("an entry is not a favorite as the menu writes it"),
                        }
                    }
                }
                ("open_key" | "pad_combo" | "side" | "keep_game_speed" | "enter_after_spawn" | "spawn_vehicle" | "favorites", _) => {
                    bad("not a value it takes")
                }
                _ => bad("not a setting of the menu"),
            }
        }
        (p, wrong)
    }
}

pub fn format_speed(s: f64) -> String {
    let t = format!("{s:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let p = Prefs {
            key: 8,
            combo: 2,
            right: false,
            keep_speed: true,
            speed: 0.5,
            deposit: 250_000,
            enter: false,
            vehicle: Some(Fav { kind: FavKind::Vehicle, key: 0xAB54_A98C_EB1F_0AD2, name: "Vapid: \"GT\"".into() }),
            favorites: vec![
                Fav { kind: FavKind::Vehicle, key: 0x1A2B, name: "Coupe".into() },
                Fav { kind: FavKind::Place, key: 7, name: "Vice Beach: pier".into() },
            ],
        };
        let (q, wrong) = Prefs::parse(&p.text());
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(p, q);
        let (d, wrong) = Prefs::parse(&Prefs::default().text());
        assert!(wrong.is_empty());
        assert_eq!(d, Prefs::default());
    }

    #[test]
    fn mistakes_keep_defaults() {
        let (p, wrong) = Prefs::parse("open_key = \"F9\"\npad_combo = \"rb+left\"\ngame_speed = 9\nside = 3\nfoo = 1\n");
        assert_eq!(p.key, 0);
        assert_eq!(p.combo, 0);
        assert_eq!(p.speed, 1.0);
        assert_eq!(wrong.len(), 4, "{wrong:?}");
        assert!(wrong[0].contains("line 1"));
        let (_, wrong) = Prefs::parse("open_key = ");
        assert_eq!(wrong.len(), 1);
    }

    #[test]
    fn favorites_and_amounts_that_are_wrong_are_left_out() {
        let text = "deposit = 0\nspawn_vehicle = \"place:1:Pier\"\nfavorites = [\"vehicle:1F:Coupe\", \"boat\", \"vehicle:1F:Coupe\", 3]\n";
        let (p, wrong) = Prefs::parse(text);
        assert_eq!(p.deposit, 100_000);
        assert_eq!(p.vehicle, None);
        assert_eq!(p.favorites, [Fav { kind: FavKind::Vehicle, key: 0x1F, name: "Coupe".into() }]);
        assert_eq!(wrong.len(), 4, "{wrong:?}");
        assert_eq!(Fav::parse("weapon:zz:Bat"), None);
        assert_eq!(Fav::parse("outfit:9:"), None);
    }

    #[test]
    fn no_key_the_layer_takes() {
        for (name, vk) in KEYS {
            assert!(!(0x76..=0x79).contains(&vk), "{name} is one of F7 to F10");
        }
    }
}
