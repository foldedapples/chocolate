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

/// The buttons the pad shortcut may be made of: the name on an Xbox pad
/// (and in the file), the name on a PlayStation pad, the bit.
pub const BUTTONS: [(&str, &str, u32); 14] = [
    ("View", "Create", pad::VIEW),
    ("RS", "R3", pad::RS),
    ("LS", "L3", pad::LS),
    ("LB", "L1", pad::LB),
    ("RB", "R1", pad::RB),
    ("Menu", "Options", pad::MENU),
    ("D-pad Up", "D-pad Up", pad::UP),
    ("D-pad Down", "D-pad Down", pad::DOWN),
    ("D-pad Left", "D-pad Left", pad::LEFT),
    ("D-pad Right", "D-pad Right", pad::RIGHT),
    ("A", "\u{2715}", pad::A),
    ("B", "\u{25CB}", pad::B),
    ("X", "\u{25A1}", pad::X),
    ("Y", "\u{25B3}", pad::Y),
];

/// The shortcut's two buttons at first, indexes into [`BUTTONS`]: Menu
/// and Y (Options and Triangle). Not the two sticks' clicks: the game has
/// its Focus / Special on those two together.
pub const SHORTCUT: (usize, usize) = (5, 13);

/// Whether the two of [`BUTTONS`] may be the shortcut: two buttons, and
/// not View with Menu, which opens the layer's settings menu (F10's).
pub fn pair_allowed(first: usize, second: usize) -> bool {
    let bits = BUTTONS[first].2 | BUTTONS[second].2;
    first != second && bits != pad::VIEW | pad::MENU
}

/// The button of [`BUTTONS`] with this name, on either pad; the
/// PlayStation face buttons also by the word for their symbol.
fn button_named(name: &str) -> Option<usize> {
    let squash = |t: &str| t.replace([' ', '-'], "").to_ascii_lowercase();
    let name = match squash(name).as_str() {
        "cross" => "A".to_owned(),
        "circle" => "B".to_owned(),
        "square" => "X".to_owned(),
        "triangle" => "Y".to_owned(),
        _ => name.to_owned(),
    };
    BUTTONS
        .iter()
        .position(|b| squash(b.0) == squash(&name) || squash(b.1) == squash(&name))
}

/// The game speeds offered.
pub const SPEEDS: [f64; 11] = [0.1, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0];

/// What a favorite is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FavKind {
    Vehicle,
    Weapon,
    Place,
    Outfit,
    /// A character or animal to play as, or to spawn.
    Actor,
}

impl FavKind {
    const ALL: [(FavKind, &'static str); 5] = [
        (FavKind::Vehicle, "vehicle"),
        (FavKind::Weapon, "weapon"),
        (FavKind::Place, "place"),
        (FavKind::Outfit, "outfit"),
        (FavKind::Actor, "actor"),
    ];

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

/// A vehicle as this menu built it: its model, and what the menu gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Build {
    pub name: String,
    pub hash64: u64,
    pub paint: Option<[u8; 3]>,
    pub maxed: bool,
}

impl Build {
    /// As the file has it: `model:paint:maxed:name`, the paint `RRGGBB` or `-`.
    pub fn text(&self) -> String {
        let paint = self.paint.map_or("-".to_owned(), |[r, g, b]| format!("{r:02X}{g:02X}{b:02X}"));
        format!("{:X}:{paint}:{}:{}", self.hash64, u8::from(self.maxed), self.name)
    }

    pub fn parse(text: &str) -> Option<Build> {
        let mut parts = text.splitn(4, ':');
        let hash64 = u64::from_str_radix(parts.next()?, 16).ok().filter(|&h| h != 0)?;
        let paint = match parts.next()? {
            "-" => None,
            hex if hex.len() == 6 => {
                let n = u32::from_str_radix(hex, 16).ok()?;
                Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
            }
            _ => return None,
        };
        let maxed = match parts.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let name = parts.next()?.trim();
        (!name.is_empty()).then(|| Build { name: name.to_owned(), hash64, paint, maxed })
    }
}

/// The most favorites kept.
pub const MOST_FAVORITES: usize = 64;
/// The most actors kept as used lately, vehicle builds, and weapons of the loadout.
pub const MOST_RECENT: usize = 12;
pub const MOST_BUILDS: usize = 24;
pub const MOST_LOADOUT: usize = 16;
/// The amounts a deposit steps through.
pub const DEPOSITS: [i64; 7] = [1_000, 10_000, 50_000, 100_000, 500_000, 1_000_000, 10_000_000];

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// Index into [`KEYS`].
    pub key: usize,
    /// The pad shortcut opens and closes the menu.
    pub shortcut: bool,
    /// Its two buttons, indexes into [`BUTTONS`].
    pub first: usize,
    pub second: usize,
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
    /// The actors played as or spawned last, the latest first.
    pub recent: Vec<Fav>,
    /// Vehicles saved with what this menu gave them.
    pub builds: Vec<Build>,
    /// The weapons "Give Saved Loadout" gives.
    pub loadout: Vec<Fav>,
    /// Lucia's and Jason's saved physiques (Body & Physique), as
    /// `actions::Physique::text` writes them; empty: none saved.
    pub physiques: [String; 2],
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            key: 0,
            shortcut: true,
            first: SHORTCUT.0,
            second: SHORTCUT.1,
            right: true,
            keep_speed: false,
            speed: 1.0,
            deposit: 100_000,
            enter: true,
            vehicle: None,
            favorites: Vec::new(),
            recent: Vec::new(),
            builds: Vec::new(),
            loadout: Vec::new(),
            physiques: [String::new(), String::new()],
        }
    }
}

impl Prefs {
    pub fn key_name(&self) -> &'static str {
        KEYS[self.key].0
    }

    pub fn virtual_key(&self) -> u8 {
        KEYS[self.key].1
    }

    /// The shortcut's two bits; `None` when it is off.
    pub fn pair(&self) -> Option<(u32, u32)> {
        self.shortcut.then_some((BUTTONS[self.first].2, BUTTONS[self.second].2))
    }

    /// The shortcut as shown: `Menu + Y`, on a PlayStation pad
    /// `Options + △`; `off` when it is off.
    pub fn shortcut_name(&self, playstation: bool) -> String {
        if !self.shortcut {
            return "off".into();
        }
        format!("{} + {}", button_name(self.first, playstation), button_name(self.second, playstation))
    }

    /// The file's text.
    pub fn text(&self) -> String {
        format!(
            "# Chocolate Menu settings: written by the menu (Settings > Save menu settings).\n\
             # open_key: {keys}\n\
             open_key = {}\n\
             # The pad shortcut: two buttons pressed together open and close the menu.\n\
             # pad_button_1, pad_button_2: {buttons}\n\
             # (not View with Menu: that is the F10 settings menu's)\n\
             pad_shortcut = {}\n\
             pad_button_1 = {}\n\
             pad_button_2 = {}\n\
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
             favorites = [{favorites}]\n\
             # The actors used last (Play As), vehicle builds saved (model:paint:maxed:name)\n\
             # and the weapons of the saved loadout: all written by the menu.\n\
             recent_actors = [{recent}]\n\
             vehicle_builds = [{builds}]\n\
             loadout = [{loadout}]\n\
             # Saved physiques (Body & Physique): fat,muscle;morph=value... written by the menu.\n\
             physique_lucia = {}\n\
             physique_jason = {}\n",
            toml::quote(self.key_name()),
            self.shortcut,
            toml::quote(BUTTONS[self.first].0),
            toml::quote(BUTTONS[self.second].0),
            toml::quote(if self.right { "right" } else { "left" }),
            self.keep_speed,
            format_speed(self.speed),
            self.deposit,
            self.enter,
            toml::quote(&self.physiques[0]),
            toml::quote(&self.physiques[1]),
            vehicle = self.vehicle.as_ref().map_or(String::new(), |v| format!("spawn_vehicle = {}\n", toml::quote(&v.text()))),
            favorites = self.favorites.iter().map(|f| toml::quote(&f.text())).collect::<Vec<_>>().join(", "),
            recent = self.recent.iter().map(|f| toml::quote(&f.text())).collect::<Vec<_>>().join(", "),
            builds = self.builds.iter().map(|b| toml::quote(&b.text())).collect::<Vec<_>>().join(", "),
            loadout = self.loadout.iter().map(|f| toml::quote(&f.text())).collect::<Vec<_>>().join(", "),
            keys = KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", "),
            buttons = BUTTONS.iter().map(|b| b.0).collect::<Vec<_>>().join(", "),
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
                ("pad_shortcut", Value::Bool(b)) => p.shortcut = *b,
                ("pad_button_1" | "pad_button_2", Value::Str(s)) => match button_named(s) {
                    Some(i) if key == "pad_button_1" => p.first = i,
                    Some(i) => p.second = i,
                    None => bad("not one of the buttons offered"),
                },
                // An older file's combination: only its "none" still says something.
                ("pad_combo", Value::Str(s)) => {
                    if s.trim().eq_ignore_ascii_case("none") {
                        p.shortcut = false;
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
                ("recent_actors", Value::Array(list)) => {
                    for item in list.iter().take(MOST_RECENT) {
                        match item.as_str().and_then(Fav::parse).filter(|f| f.kind == FavKind::Actor) {
                            Some(f) if !p.recent.iter().any(|x| x.key == f.key) => p.recent.push(f),
                            Some(_) => {}
                            None => bad("an entry is not an actor as the menu writes it"),
                        }
                    }
                }
                ("vehicle_builds", Value::Array(list)) => {
                    for item in list.iter().take(MOST_BUILDS) {
                        match item.as_str().and_then(Build::parse) {
                            Some(b) => p.builds.push(b),
                            None => bad("an entry is not a build as the menu writes it"),
                        }
                    }
                }
                ("loadout", Value::Array(list)) => {
                    for item in list.iter().take(MOST_LOADOUT) {
                        match item.as_str().and_then(Fav::parse).filter(|f| f.kind == FavKind::Weapon) {
                            Some(f) if !p.loadout.iter().any(|x| x.key == f.key) => p.loadout.push(f),
                            Some(_) => {}
                            None => bad("an entry is not a weapon as the menu writes it"),
                        }
                    }
                }
                ("physique_lucia" | "physique_jason", Value::Str(text)) => {
                    let at = usize::from(key == "physique_jason");
                    if text.trim().is_empty() || super::actions::Physique::parse(text).is_some() {
                        p.physiques[at] = text.trim().to_owned();
                    } else {
                        bad("not a physique as the menu writes it");
                    }
                }
                (
                    "open_key" | "pad_combo" | "pad_shortcut" | "pad_button_1" | "pad_button_2"
                    | "side" | "keep_game_speed" | "enter_after_spawn" | "spawn_vehicle"
                    | "favorites" | "recent_actors" | "vehicle_builds" | "loadout"
                    | "physique_lucia" | "physique_jason",
                    _,
                ) => {
                    bad("not a value it takes")
                }
                _ => bad("not a setting of the menu"),
            }
        }
        if !pair_allowed(p.first, p.second) {
            wrong.push("pad_button_1, pad_button_2: two different buttons, and not View with Menu".into());
            (p.first, p.second) = SHORTCUT;
        }
        (p, wrong)
    }
}

/// The name of a button of [`BUTTONS`] on an Xbox or a PlayStation pad.
pub fn button_name(button: usize, playstation: bool) -> &'static str {
    if playstation { BUTTONS[button].1 } else { BUTTONS[button].0 }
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
            shortcut: false,
            first: 3,
            second: 7,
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
            recent: vec![Fav { kind: FavKind::Actor, key: 0xD06, name: "Boxer Dog".into() }],
            builds: vec![
                Build { name: "Coupe: mine".into(), hash64: 0x1A2B, paint: Some([74, 44, 26]), maxed: true },
                Build { name: "Bike".into(), hash64: 0x77, paint: None, maxed: false },
            ],
            loadout: vec![Fav {
                kind: FavKind::Weapon,
                key: 0x51,
                name: "Pistol".into(),
            }],
            physiques: [
                "0.20,0.00;6771D74B=1.50;15D0A4A8=0.80".into(),
                String::new(),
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
        let (p, wrong) = Prefs::parse("open_key = \"F9\"\npad_button_1 = \"guide\"\ngame_speed = 9\nside = 3\nfoo = 1\n");
        assert_eq!(p.key, 0);
        assert_eq!((p.shortcut, p.first, p.second), (true, SHORTCUT.0, SHORTCUT.1));
        assert_eq!(p.speed, 1.0);
        assert_eq!(wrong.len(), 5, "{wrong:?}");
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
        // A build is model:paint:maxed:name, and nothing else.
        assert_eq!(Build::parse("C0:4A2C1A:1:Coupe: mine"), Some(Build { name: "Coupe: mine".into(), hash64: 0xC0, paint: Some([0x4A, 0x2C, 0x1A]), maxed: true }));
        for wrong in ["0:-:0:Coupe", "C0:red:0:Coupe", "C0:-:2:Coupe", "C0:-:1:", "C0:-:1"] {
            assert_eq!(Build::parse(wrong), None, "{wrong}");
        }
        let (p, wrong) = Prefs::parse("recent_actors = [\"vehicle:1:Coupe\", \"actor:D06:Boxer Dog\"]\nloadout = [\"weapon:51:Pistol\", \"weapon:51:Pistol\"]\nvehicle_builds = [\"nonsense\"]\n");
        assert_eq!(p.recent.len(), 1);
        assert_eq!(p.loadout.len(), 1);
        assert!(p.builds.is_empty());
        assert_eq!(wrong.len(), 2, "{wrong:?}");
    }

    #[test]
    fn the_pad_shortcut_is_two_buttons_by_either_pads_names_and_never_f10s() {
        let d = Prefs::default();
        assert_eq!(
            d.pair(),
            Some((pad::MENU, pad::Y)),
            "not the two stick clicks: the game's Focus"
        );
        assert_eq!(
            (d.shortcut_name(false), d.shortcut_name(true)),
            ("Menu + Y".to_owned(), "Options + \u{25B3}".to_owned())
        );
        // PlayStation names are read too; the file is written with Xbox's.
        let (p, wrong) = Prefs::parse("pad_button_1 = \"L3\"\npad_button_2 = \"d-pad down\"\n");
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(p.pair(), Some((pad::LS, pad::DOWN)));
        assert!(p.text().contains("pad_button_1 = \"LS\"\npad_button_2 = \"D-pad Down\"\n"));
        // The face buttons by the word for their symbol.
        let (p, wrong) = Prefs::parse("pad_button_1 = \"Options\"\npad_button_2 = \"Triangle\"\n");
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(p.pair(), d.pair());
        for (word, bit) in [("cross", pad::A), ("Circle", pad::B), ("SQUARE", pad::X)] {
            assert_eq!(
                button_named(word).map(|i| BUTTONS[i].2),
                Some(bit),
                "{word}"
            );
        }
        // Off; and an older file's "none".
        let (p, _) = Prefs::parse("pad_shortcut = false\n");
        assert_eq!((p.pair(), p.shortcut_name(true)), (None, "off".to_owned()));
        let (p, wrong) = Prefs::parse("pad_combo = \"none\"\n");
        assert!(wrong.is_empty() && p.pair().is_none());
        let (p, wrong) = Prefs::parse("pad_combo = \"RB + Left\"\n");
        assert!(wrong.is_empty());
        assert_eq!(p.pair(), d.pair());
        // The same button twice, or F10's View with Menu: the default, and said.
        for text in [
            "pad_button_1 = \"Y\"\n",
            "pad_button_1 = \"Menu\"\npad_button_2 = \"View\"\n",
        ] {
            let (p, wrong) = Prefs::parse(text);
            assert_eq!(p.pair(), d.pair(), "{text}");
            assert_eq!(wrong.len(), 1, "{text}");
        }
        assert!(!pair_allowed(0, 5) && !pair_allowed(5, 0) && !pair_allowed(2, 2) && pair_allowed(2, 1));
        // Each button once, each a single bit.
        let all = BUTTONS.iter().fold(0, |all, b| all | b.2);
        assert_eq!(all.count_ones() as usize, BUTTONS.len());
    }

    #[test]
    fn no_key_the_layer_takes() {
        for (name, vk) in KEYS {
            assert!(!(0x76..=0x79).contains(&vk), "{name} is one of F7 to F10");
        }
    }
}
