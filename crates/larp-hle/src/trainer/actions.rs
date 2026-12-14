//! The menu's checked actions: each is sent to the game through the
//! engine's queue (run on the game's own main thread), and reported as
//! done only when what is read back from the game says so.
//!
//! Nothing here touches the game: a [`Game`] reads it ([`Facts`]) and
//! queues commands. The engine's is `engine::Real`; the tests' is a game
//! made up here, so that the whole of this runs without one.
//!
//! An action is refused unless the session is ready ([`Session::Ready`]):
//! the engine attached to the story build it knows, the player's character
//! in the world, and the game's main tick running (it stands still while
//! the game loads or is paused).

use std::time::{Duration, Instant};

use m0_trainer_engine::MainThreadCmd as Cmd;

/// Where the game is, for an action.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) enum Session {
    /// A story-mode session with the player in the world.
    Ready,
    /// The engine is switched off (`LARP_NO_MENU_ENGINE=1`).
    Off,
    /// It did not start: why.
    NotStarted(String),
    /// It has not found the game build it knows: what it says.
    Searching(String),
    /// Attached, but no character in the world yet, or the game's tick
    /// stands still (loading, paused).
    #[default]
    Loading,
}

impl Session {
    /// Why an action cannot run now; none when it can.
    pub(super) fn why_not(&self) -> Option<String> {
        Some(match self {
            Session::Ready => return None,
            Session::Off => "Unavailable: the menu's engine is switched off (LARP_NO_MENU_ENGINE=1).".into(),
            Session::NotStarted(e) => format!("Unavailable: the menu's engine did not start ({e})."),
            Session::Searching(note) => {
                let note = if note.is_empty() { "looking for the game".to_owned() } else { note.clone() };
                format!("Unavailable: no verified bindings for this game build ({note}).")
            }
            Session::Loading => "Not now: the game is loading or paused. Try again in the world.".into(),
        })
    }

    /// A word for the footer and the title's badge.
    pub(super) fn word(&self) -> &'static str {
        match self {
            Session::Ready => "LIVE",
            Session::Off => "engine off",
            Session::NotStarted(_) => "not started",
            Session::Searching(_) => "no bindings",
            Session::Loading => "standby",
        }
    }
}

/// One of the story's two leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lead {
    Lucia,
    Jason,
}

impl Lead {
    /// Its place in a pair kept for both leads.
    pub(super) fn at(self) -> usize {
        match self {
            Lead::Lucia => 0,
            Lead::Jason => 1,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Lead::Lucia => "Lucia",
            Lead::Jason => "Jason",
        }
    }

    /// Whether an outfit of `gender` ("F", "M" or "U", the catalog's) is
    /// this lead's.
    pub(super) fn wears(self, gender: &str) -> bool {
        match gender {
            "F" => self == Lead::Lucia,
            "M" => self == Lead::Jason,
            _ => true,
        }
    }
}

/// What is read from the game for the actions. A value the game does not
/// give yet is none (or zero for a pointer or a count).
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Facts {
    pub session: Session,
    /// The game's main ticks the engine has run.
    pub ticks: u64,
    /// The BuckMe bank balance (the wallet and bank slots of the
    /// character's cash), and the pocket cash, as the game's inventory
    /// gives them.
    pub bank: i64,
    pub pocket: i64,
    /// The wanted level the game's wanted component holds.
    pub wanted: Option<i32>,
    /// The vehicle the player is in, and its model.
    pub vehicle: u64,
    pub vehicle_model: u64,
    /// A vehicle's parts, as the game read them last.
    pub parts: Parts,
    /// The vehicle spawned last, and how many spawns have succeeded.
    pub spawned: u64,
    pub spawns: u64,
    /// A spawn is still waiting for its model.
    pub spawn_pending: bool,
    /// The outfit the character wears, as the game gives it.
    pub outfit: u32,
    pub lead: Option<Lead>,
    /// The model the player is (its 64-bit hash), and the one the engine
    /// kept as the original when it was first changed (zero before that).
    pub model: u64,
    pub original: u64,
    /// The player is an animal the engine steers.
    pub animal: bool,
    /// How many actors, and props, the engine has spawned.
    pub actors: u64,
    pub props: u64,
    /// The character has no health left.
    pub dead: bool,
    /// The character's health and its most, as the game gives them.
    pub health: Option<(f32, f32)>,
    /// How many items the game's inventory has taken from the engine (each
    /// a transaction it issued), and the last one's item.
    pub items_given: u32,
    pub last_item: u32,
    /// How many of the engine's checks of a weapon (`ProbeRefreshDiag`
    /// with a weapon's hash) found it in the character's inventory.
    pub weapon_hits: u32,
}

/// A vehicle's parts as the game read them last (the engine's scan of
/// the vehicle's mod categories, on the game's thread).
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Parts {
    /// The vehicle read; zero before any was.
    pub vehicle: u64,
    pub slots: Vec<Slot>,
}

/// One category of parts (the hood, the tyres): the game's hash of it, its
/// name, the parts it offers with their names, and the part fitted (zero:
/// none).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Slot {
    pub cat: u32,
    pub name: String,
    pub parts: Vec<(u32, String)>,
    pub fitted: u32,
}

impl Parts {
    pub(super) fn slot(&self, cat: u32) -> Option<&Slot> {
        self.slots.iter().find(|s| s.cat == cat)
    }

    /// The parts of `vehicle` from a scan (`now`), with what the scan before
    /// it saw of the same vehicle: the engine's scan leaves out a category
    /// whose one part is fitted (there is no other to choose), so one seen
    /// before with a single part and gone now is kept, that part fitted.
    pub(super) fn seen(before: &Parts, vehicle: u64, mut now: Vec<Slot>) -> Parts {
        if before.vehicle == vehicle {
            for s in &before.slots {
                if s.parts.len() == 1 && now.iter().all(|n| n.cat != s.cat) {
                    now.push(Slot {
                        fitted: s.parts[0].0,
                        ..s.clone()
                    });
                }
            }
        }
        // The engine's order: its preset composites first, then by name,
        // the categories it has no name for last.
        let rank = |s: &Slot| {
            (
                if s.name.eq_ignore_ascii_case("Preset Composites") {
                    0
                } else if s.name.starts_with("Mod Slot 0x") {
                    2
                } else {
                    1
                },
                s.name.clone(),
            )
        };
        now.sort_by_key(rank);
        Parts {
            vehicle,
            slots: now,
        }
    }
}

impl Facts {
    /// The player is not the character the story has.
    pub(super) fn playing_as_another(&self) -> bool {
        self.original != 0 && self.model != 0 && self.model != self.original
    }
}

pub(super) trait Game {
    fn facts(&mut self) -> Facts;
    /// Queues `cmd` for the game's main thread; false if the queue is full.
    fn send(&mut self, cmd: Cmd) -> bool;
}

/// How an action stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// Sent; the game's answer is awaited: it becomes `Confirmed` or
    /// `Failed` (or `Unavailable`) once read back.
    Working,
    /// The game's state was read back and says it happened (or, for the
    /// menu's own files and lists, they were written).
    Confirmed,
    /// Sent (an engine switch set, with its command if it has one, or the
    /// menu's game speed changed), and nothing is read back from the game
    /// for it: its effect is unverified.
    Sent,
    /// Sent, and the game's state does not say it happened.
    Failed,
    /// Not sent: it cannot be done now, or here.
    Unavailable,
}

impl Mark {
    /// The footer's word for it, and the log's.
    pub(super) fn word(self) -> &'static str {
        match self {
            Mark::Working => "QUEUED",
            Mark::Confirmed => "APPLIED",
            Mark::Sent => "SENT",
            Mark::Failed => "FAILED",
            Mark::Unavailable => "UNAVAILABLE",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Outcome {
    pub mark: Mark,
    pub text: String,
}

fn outcome(mark: Mark, text: impl Into<String>) -> Outcome {
    Outcome { mark, text: text.into() }
}

/// What this menu did to a vehicle: all that is known of its looks (the
/// engine has no verified reader of a vehicle's paint or upgrades).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Custom {
    pub paint: Option<[u8; 3]>,
    pub maxed: bool,
}

impl Custom {
    fn any(self) -> bool {
        self.paint.is_some() || self.maxed
    }
}

/// Ticks after a command before its effect is looked for (it runs on the
/// next tick).
const SETTLE: u64 = 2;
/// Ticks after which an effect not seen is given up on.
const GIVE_UP: u64 = 900;
/// Ticks between two askings of the game's thread for what confirms an
/// action under way (a `ProbeRefreshDiag` walks the inventory there): the
/// first comes as soon as the action has settled, the next no sooner than
/// this after, so one the game refuses costs a few reads, not one a tick.
const ASK_EVERY: u64 = 30;
/// Ticks after which a weapon the game's check does not find is given up
/// on: the inventory commits a give within 1-3 ticks, and while one is
/// checked no other is given ([`Actions::give_weapons`]).
const WEAPON_GIVE_UP: u64 = 4 * ASK_EVERY;
/// How long, by the menu's clock, an action is waited for: the game's
/// ticks stand still while it is paused or loading, so they alone never
/// give up on it.
const TIMEOUT: Duration = Duration::from_secs(60);
/// How long, by the menu's clock, an action just sent is looked for at
/// every poll of the input (so that it settles at the game's next tick);
/// after that, as often as one only watched.
const BRISK: Duration = Duration::from_millis(500);
/// The most a deposit can be.
pub(super) const MOST_DEPOSIT: i64 = 2_000_000_000;

#[derive(Debug, Clone, PartialEq)]
enum Pending {
    /// `before`: the bank and pocket read before the deposit was sent.
    Deposit { amount: i64, before: Option<(i64, i64)>, since: u64 },
    Wanted { was: Option<i32>, since: u64 },
    Outfit { handle: u32, name: String, since: u64 },
    Restore { to: Option<u32>, was: u32, since: u64 },
    Spawn {
        name: String,
        spawns: u64,
        enter: bool,
        /// Since when the player is being seated.
        seating: Option<u64>,
        /// What to give the new vehicle once the player is in it.
        custom: Custom,
        copy: bool,
        since: u64,
    },
    /// The player's model is being changed to `hash64`.
    Model { hash64: u64, name: String, was: u64, since: u64 },
    /// The original character is being put back.
    Unswap { to: u64, since: u64 },
    Actor { name: String, actors: u64, since: u64 },
    /// `part` (zero: none) is being fitted in category `cat` of `vehicle`;
    /// `again`: the parts were read once more after a first read said no.
    Part {
        cat: u32,
        part: u32,
        name: String,
        vehicle: u64,
        again: bool,
        since: u64,
    },
    /// `quantity` of the inventory item `item` is being given; `given`: the
    /// engine's count of items the inventory took, before.
    Item {
        item: u32,
        quantity: u32,
        name: String,
        given: u32,
        since: u64,
    },
    /// The weapons `hashes` are being given. Once their gives have run the
    /// game is asked whether the character has each (a round, sent at
    /// tick `round` with the checks' count then `hits`); their ammo is
    /// refilled once it has them all (every weapon's with `refill_all`,
    /// else the one in the hands).
    Weapons {
        hashes: Vec<u32>,
        name: String,
        refill_all: bool,
        hits: u32,
        round: Option<u64>,
        since: u64,
    },
}

impl Pending {
    /// The action, by name, for the log.
    fn what(&self) -> String {
        match self {
            Pending::Deposit { .. } => "Add to BuckMe Bank".into(),
            Pending::Wanted { .. } => "Clear Wanted Level".into(),
            Pending::Outfit { name, .. }
            | Pending::Model { name, .. }
            | Pending::Actor { name, .. }
            | Pending::Part { name, .. }
            | Pending::Item { name, .. }
            | Pending::Weapons { name, .. } => name.clone(),
            Pending::Restore { .. } => "Restore Original Outfit".into(),
            Pending::Spawn { name, copy, .. } => {
                if *copy {
                    format!("Copy of {name}")
                } else {
                    name.clone()
                }
            }
            Pending::Unswap { .. } => "Restore Original Character".into(),
        }
    }

    /// What asks the game anew for the state that confirms it, while it
    /// waits: the cash slots for a deposit once it was sent, the outfit
    /// and wanted reads for those. The menu no longer has the game read
    /// these on a timer of its own.
    fn probe(&self) -> Option<Cmd> {
        match self {
            Pending::Deposit {
                before: Some(_), ..
            } => Some(Cmd::RefreshCashBalances),
            Pending::Wanted { .. } | Pending::Outfit { .. } | Pending::Restore { .. } => {
                Some(Cmd::ProbeRefreshDiag {
                    check_weapon_hash: 0,
                })
            }
            _ => None,
        }
    }

    /// The tick its last step started at.
    fn since(&self) -> u64 {
        match self {
            Pending::Deposit { since, .. }
            | Pending::Wanted { since, .. }
            | Pending::Outfit { since, .. }
            | Pending::Restore { since, .. }
            | Pending::Spawn { since, .. }
            | Pending::Model { since, .. }
            | Pending::Unswap { since, .. }
            | Pending::Actor { since, .. }
            | Pending::Part { since, .. }
            | Pending::Item { since, .. }
            | Pending::Weapons { since, .. } => *since,
        }
    }
}

/// An action awaiting the game's answer, and when the menu first looked
/// for it (by the clock the menu polls with).
#[derive(Debug, Clone, PartialEq)]
struct Waiting {
    p: Pending,
    seen: Option<Instant>,
    /// The tick the game was last asked anew for what confirms it.
    probed: Option<u64>,
}

/// Whether an action whose step started at tick `since` asks the game
/// anew at tick `now`, last asked at `probed`: once its step has settled,
/// and then every [`ASK_EVERY`] ticks.
fn asks_anew(probed: Option<u64>, since: u64, now: u64) -> bool {
    if now < since + SETTLE {
        return false;
    }
    match probed {
        // Asked before this step settled: that read is not this step's.
        Some(at) if at >= since + SETTLE => now >= at + ASK_EVERY,
        _ => true,
    }
}

/// The actions under way and what the menu knows of the session.
#[derive(Debug, Default)]
pub(super) struct Actions {
    pending: Vec<Waiting>,
    /// The outfit worn before this menu first changed it.
    original_outfit: Option<u32>,
    /// What this menu did to vehicles, by vehicle.
    customs: Vec<(u64, Custom)>,
    /// This menu changed who the player is, and has not seen it undone.
    swapped: bool,
    /// Lucia's and Jason's physiques as this menu set them ([`Lead::at`]).
    bodies: [Physique; 2],
    /// The lead whose physique the game's body was last given; none before
    /// this menu changed a body. When the lead played changes, the other's
    /// is given (the engine keeps one body, the player's).
    body_lead: Option<Lead>,
}

/// A body as this menu sets it: the game's fat and muscle
/// (`ApplyBodyFatMuscle`, fat -1 to 1, muscle -0.5 to 1) and its body morphs
/// (`SetGranularBodyMorph`, by expression hash, each in the game's range).
/// The game gives no read-back of a shape: this is what was set.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Physique {
    pub fat: f32,
    pub muscle: f32,
    pub morphs: Vec<(u32, f32)>,
}

impl Physique {
    /// The value set for the morph `hash`; 0 where none is.
    pub(super) fn morph(&self, hash: u32) -> f32 {
        self.morphs
            .iter()
            .find(|m| m.0 == hash)
            .map_or(0.0, |m| m.1)
    }

    /// Sets the morph `hash` to `value` (0 takes it off the list).
    pub(super) fn set_morph(&mut self, hash: u32, value: f32) {
        self.morphs.retain(|m| m.0 != hash);
        if value.abs() >= 0.005 {
            self.morphs.push((hash, value));
        }
    }

    pub(super) fn is_default(&self) -> bool {
        self.fat.abs() < 0.005 && self.muscle.abs() < 0.005 && self.morphs.is_empty()
    }

    /// What gives the game's body this physique: every morph of this menu's
    /// cleared, then fat and muscle, then each morph.
    pub(super) fn commands(&self) -> Vec<Cmd> {
        let mut out = vec![
            Cmd::ResetAllGranularBodyMorphs { nearest_npc: false },
            Cmd::ApplyBodyFatMuscle {
                fat: self.fat,
                muscle: self.muscle,
            },
        ];
        out.extend(
            self.morphs
                .iter()
                .map(|&(expr_hash, value)| Cmd::SetGranularBodyMorph {
                    expr_hash,
                    value,
                    nearest_npc: false,
                }),
        );
        out
    }

    /// As the menu's settings file keeps it: `fat,muscle` then `;hash=value`.
    pub(super) fn text(&self) -> String {
        let mut out = format!("{:.2},{:.2}", self.fat, self.muscle);
        for (h, v) in &self.morphs {
            out.push_str(&format!(";{h:08X}={v:.2}"));
        }
        out
    }

    /// Reads [`Physique::text`]; none for anything else.
    pub(super) fn parse(text: &str) -> Option<Physique> {
        let mut parts = text.trim().split(';');
        let (fat, muscle) = parts.next()?.split_once(',')?;
        let mut p = Physique {
            fat: fat.trim().parse().ok()?,
            muscle: muscle.trim().parse().ok()?,
            morphs: Vec::new(),
        };
        if !p.fat.is_finite() || !p.muscle.is_finite() {
            return None;
        }
        p.fat = p.fat.clamp(-1.0, 1.0);
        p.muscle = p.muscle.clamp(-0.5, 1.0);
        for m in parts {
            let (h, v) = m.split_once('=')?;
            let v: f32 = v.trim().parse().ok().filter(|v: &f32| v.is_finite())?;
            p.set_morph(u32::from_str_radix(h.trim(), 16).ok()?, v.clamp(-1.0, 1.5));
        }
        Some(p)
    }
}

pub(super) fn dollars(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-$" } else { "$" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The refill of every weapon's ammo, or of the one in the hands.
fn refill(all: bool) -> Cmd {
    if all {
        Cmd::RefillAllAmmo
    } else {
        Cmd::InstantRefillWeaponAmmo
    }
}

fn stars(n: i32) -> String {
    format!("{n} star{}", if n == 1 { "" } else { "s" })
}

impl Actions {
    /// The session's facts, or why nothing can be done.
    fn ready(g: &mut (impl Game + ?Sized)) -> Result<Facts, Outcome> {
        let f = g.facts();
        match f.session.why_not() {
            Some(why) => Err(outcome(Mark::Unavailable, why)),
            None => Ok(f),
        }
    }

    fn busy(&self, with: impl Fn(&Pending) -> bool) -> bool {
        self.pending.iter().any(|w| with(&w.p))
    }

    fn wait(&mut self, p: Pending) {
        self.pending.push(Waiting {
            p,
            seen: None,
            probed: None,
        });
    }

    /// Whether anything awaits the game's answer.
    pub(super) fn working(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether an action sent less than [`BRISK`] ago at `now` awaits its
    /// answer: the menu then looks at every poll of the input, not only
    /// at its slower watch.
    pub(super) fn brisk(&self, now: Instant) -> bool {
        self.pending.iter().any(|w| {
            w.seen
                .is_none_or(|at| now.saturating_duration_since(at) < BRISK)
        })
    }

    /// Whether the game is to be looked at: an action awaits its answer,
    /// or the player is someone the game may change back itself.
    pub(super) fn watching(&self) -> bool {
        self.working() || self.swapped || self.body_lead.is_some()
    }

    /// The lead whose physique the body has, while either lead's is other
    /// than the game's own. With both the game's own there is nothing to
    /// give on a switch, and so nothing to watch the game for.
    fn body_given(&self, lead: Lead) -> Option<Lead> {
        if self.bodies.iter().all(Physique::is_default) {
            None
        } else {
            Some(lead)
        }
    }

    /// The physique this menu keeps for `lead`.
    pub(super) fn body(&self, lead: Lead) -> &Physique {
        &self.bodies[lead.at()]
    }

    /// Changes the physique of the lead played by `change`, and gives the
    /// game's body the result. Said as sent: the game gives no read-back of
    /// a shape. Only Lucia and Jason, in the world, as themselves.
    pub(super) fn change_body(
        &mut self,
        g: &mut (impl Game + ?Sized),
        what: &str,
        change: impl FnOnce(&mut Physique),
    ) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        let Some(lead) = f.lead.filter(|_| !f.animal) else {
            return outcome(
                Mark::Unavailable,
                "Body editing is for Lucia and Jason: play as one of them (Play As, Restore Original Character).",
            );
        };
        change(&mut self.bodies[lead.at()]);
        for cmd in self.bodies[lead.at()].commands() {
            if let Err(o) = Self::sent(g, cmd) {
                return o;
            }
        }
        self.body_lead = self.body_given(lead);
        outcome(
            Mark::Sent,
            format!(
                "{what}: set on {}'s body (the game gives no read-back of a shape).",
                lead.name()
            ),
        )
    }

    fn sent(g: &mut (impl Game + ?Sized), cmd: Cmd) -> Result<(), Outcome> {
        if g.send(cmd) { Ok(()) } else { Err(outcome(Mark::Unavailable, "Not sent: the game's queue is full. Try again.")) }
    }

    /// Credits `amount` to the BuckMe bank account. The balance is read
    /// first, and the deposit confirmed by reading it again.
    pub(super) fn deposit(&mut self, g: &mut (impl Game + ?Sized), amount: i64) -> Outcome {
        if let Err(o) = Self::ready(g).and_then(|f| {
            if !(1..=MOST_DEPOSIT).contains(&amount) {
                return Err(outcome(Mark::Unavailable, format!("An amount from $1 to {}.", dollars(MOST_DEPOSIT))));
            }
            if self.busy(|p| matches!(p, Pending::Deposit { .. })) {
                return Err(outcome(Mark::Working, "A deposit is still being confirmed."));
            }
            Self::sent(g, Cmd::RefreshCashBalances)?;
            self.wait(Pending::Deposit {
                amount,
                before: None,
                since: f.ticks,
            });
            Ok(())
        }) {
            return o;
        }
        outcome(Mark::Working, format!("BuckMe: depositing {}...", dollars(amount)))
    }

    /// Sets the wanted level to zero, if it is not.
    pub(super) fn clear_wanted(&mut self, g: &mut (impl Game + ?Sized)) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if self.busy(|p| matches!(p, Pending::Wanted { .. })) {
            return outcome(Mark::Working, "The wanted level is still being confirmed.");
        }
        // The engine reads the level on the game's thread and clears it only
        // if there is one (clearing at zero resets the world's prompts).
        if let Err(o) = Self::sent(g, Cmd::ClearWantedIfActive).and_then(|()| Self::sent(g, Cmd::ProbeRefreshDiag { check_weapon_hash: 0 })) {
            return o;
        }
        self.wait(Pending::Wanted {
            was: f.wanted,
            since: f.ticks,
        });
        outcome(Mark::Working, "Clearing the wanted level...")
    }

    /// Dresses the character in the outfit `handle`.
    pub(super) fn outfit(&mut self, g: &mut (impl Game + ?Sized), handle: u32, name: &str) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if handle == 0 {
            return outcome(Mark::Unavailable, format!("{name}: not an outfit of this game build."));
        }
        if f.outfit == handle {
            return outcome(Mark::Confirmed, format!("{name}: already worn."));
        }
        // The same outfit again while it is put on is not sent twice.
        if self.busy(|p| matches!(p, Pending::Outfit { handle: h, .. } if *h == handle)) {
            return outcome(Mark::Working, format!("{name}: still putting it on..."));
        }
        self.keep_outfit(&f);
        if let Err(o) = Self::sent(g, Cmd::ApplyPedOutfitHandle(handle)).and_then(|()| Self::sent(g, Cmd::ProbeRefreshDiag { check_weapon_hash: 0 })) {
            return o;
        }
        // The newest choice is the one confirmed.
        self.pending
            .retain(|w| !matches!(w.p, Pending::Outfit { .. } | Pending::Restore { .. }));
        self.wait(Pending::Outfit {
            handle,
            name: name.to_owned(),
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{name}: putting it on..."))
    }

    /// The character's own outfit again.
    pub(super) fn restore_outfit(&mut self, g: &mut (impl Game + ?Sized)) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if let Err(o) = Self::sent(g, Cmd::RestoreDefaultOutfit).and_then(|()| Self::sent(g, Cmd::ProbeRefreshDiag { check_weapon_hash: 0 })) {
            return o;
        }
        self.pending
            .retain(|w| !matches!(w.p, Pending::Outfit { .. } | Pending::Restore { .. }));
        self.wait(Pending::Restore {
            to: self.original_outfit,
            was: f.outfit,
            since: f.ticks,
        });
        outcome(Mark::Working, "Restoring the original outfit...")
    }

    /// Notes the outfit worn as the one to restore, before the first change.
    pub(super) fn keep_outfit(&mut self, f: &Facts) {
        if self.original_outfit.is_none() && f.outfit != 0 {
            self.original_outfit = Some(f.outfit);
        }
    }

    /// Makes the player the model `hash64` (an animal with `animal`). The
    /// engine keeps the character played before the first change, and the
    /// change is confirmed by the model the player is read to be after.
    pub(super) fn play_as(&mut self, g: &mut (impl Game + ?Sized), hash64: u64, name: &str, animal: bool, aquatic: bool) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if hash64 == 0 {
            return outcome(Mark::Unavailable, format!("{name}: not a model of this game build."));
        }
        if f.model == 0 {
            return outcome(Mark::Unavailable, "Who you play as could not be read; nothing is changed.");
        }
        if f.model == hash64 {
            return outcome(Mark::Confirmed, format!("You already play as {name}."));
        }
        if f.vehicle != 0 {
            return outcome(Mark::Unavailable, "Leave the vehicle first: a character is changed on foot.");
        }
        if self.busy(|p| matches!(p, Pending::Model { .. } | Pending::Unswap { .. })) {
            return outcome(Mark::Working, "A character is still being loaded.");
        }
        let cmd = if animal { Cmd::BecomeAnimalSkin { hash64, aquatic } } else { Cmd::SetPlayerSkinHash64(hash64) };
        if let Err(o) = Self::sent(g, cmd) {
            return o;
        }
        self.wait(Pending::Model {
            hash64,
            name: name.to_owned(),
            was: f.model,
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{name}: loading the model..."))
    }

    /// The character the story has again. Nothing is sent when the player
    /// already is that character.
    pub(super) fn restore_character(&mut self, g: &mut (impl Game + ?Sized)) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if !f.playing_as_another() {
            self.swapped = false;
            return outcome(Mark::Confirmed, "You are the original character already; nothing to restore.");
        }
        if self.busy(|p| matches!(p, Pending::Model { .. } | Pending::Unswap { .. })) {
            return outcome(Mark::Working, "A character is still being loaded.");
        }
        if let Err(o) = Self::sent(g, Cmd::RestoreOriginalPlayerSkin) {
            return o;
        }
        self.wait(Pending::Unswap {
            to: f.original,
            since: f.ticks,
        });
        outcome(Mark::Working, "Restoring the original character...")
    }

    /// Spawns the actor `hash64` near the player, apart from the player:
    /// kept on the engine's list of what it made, for Clean Up.
    pub(super) fn spawn_actor(&mut self, g: &mut (impl Game + ?Sized), hash64: u64, name: &str) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if hash64 == 0 {
            return outcome(Mark::Unavailable, format!("{name}: not a model of this game build."));
        }
        if self.busy(|p| matches!(p, Pending::Actor { .. })) {
            return outcome(Mark::Working, "An actor is still being spawned.");
        }
        if let Err(o) = Self::sent(g, Cmd::SpawnPedEx { hash64, role: 0, weapon_hash32: 0, invincible: false, add_to_spooner: true }) {
            return o;
        }
        self.wait(Pending::Actor {
            name: name.to_owned(),
            actors: f.actors,
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{name}: spawning nearby..."))
    }

    /// Fits `part` (named `name`; zero takes off what is fitted) in the
    /// category `cat` of the vehicle the player is in. The parts are read
    /// again right after, on the same tick, and the part fitted is what
    /// confirms it.
    pub(super) fn part(
        &mut self,
        g: &mut (impl Game + ?Sized),
        cat: u32,
        part: u32,
        name: &str,
    ) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if f.vehicle == 0 {
            return outcome(
                Mark::Unavailable,
                "Get in a vehicle first: its parts are changed while you are in it.",
            );
        }
        let Some(slot) = f.parts.slot(cat).filter(|_| f.parts.vehicle == f.vehicle) else {
            return outcome(
                Mark::Unavailable,
                "This vehicle's parts have not been read yet; try again in a moment.",
            );
        };
        let what = format!("{}: {name}", slot.name);
        if self.fitting(cat, f.vehicle) == Some(part) {
            return outcome(Mark::Working, format!("{what}: still fitting..."));
        }
        if slot.fitted == part && self.fitting(cat, f.vehicle).is_none() {
            return outcome(Mark::Confirmed, format!("{what} is fitted already."));
        }
        let cmd = if part == 0 {
            Cmd::RemoveVehicleLscItem {
                cat_hash: cat,
                // What is being fitted, if a part is: the read is of before.
                item_hash: self
                    .fitting(cat, f.vehicle)
                    .filter(|&p| p != 0)
                    .unwrap_or(slot.fitted),
            }
        } else {
            Cmd::ApplyVehicleLscItem {
                cat_hash: cat,
                item_hash: part,
            }
        };
        if let Err(o) = Self::sent(g, cmd).and_then(|()| Self::sent(g, Cmd::ScanVehicleLscMods)) {
            return o;
        }
        // The newest choice of a category is the one confirmed.
        self.pending
            .retain(|w| !matches!(w.p, Pending::Part { cat: c, .. } if c == cat));
        self.wait(Pending::Part {
            cat,
            part,
            name: what.clone(),
            vehicle: f.vehicle,
            again: false,
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{what}: fitting..."))
    }

    /// Gives `quantity` of the inventory item `item` (named `name`) to the
    /// character played, through the game's own inventory; confirmed when
    /// the inventory takes it (a transaction the game issues). How many of
    /// it the character then holds is not read: there is no verified count.
    pub(super) fn give_item(
        &mut self,
        g: &mut (impl Game + ?Sized),
        item: u32,
        quantity: u32,
        name: &str,
    ) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if item == 0 {
            return outcome(
                Mark::Unavailable,
                format!("{name}: not an item of this game build."),
            );
        }
        if self.busy(|p| matches!(p, Pending::Item { item: i, .. } if *i == item)) {
            return outcome(Mark::Working, format!("{name}: still being given."));
        }
        if self.busy(|p| matches!(p, Pending::Item { .. })) {
            return outcome(Mark::Working, "An item is still being given.");
        }
        if let Err(o) = Self::sent(
            g,
            Cmd::GiveInventoryItem {
                item_hash32: item,
                quantity,
            },
        ) {
            return o;
        }
        self.wait(Pending::Item {
            item,
            quantity,
            name: name.to_owned(),
            given: f.items_given,
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{name}: giving {quantity}..."))
    }

    /// Gives the weapons `gives` (each its hash and the command that gives
    /// it), named `name` together. With `readable` (the address table has
    /// the game's own check of a weapon) the game is asked once they have
    /// run whether the character has each, and their ammo refilled when it
    /// has them all (every weapon's with `refill_all`, else the one in the
    /// hands): confirmed then, and not before. Without it they are sent,
    /// with the refill, and said as sent.
    pub(super) fn give_weapons(
        &mut self,
        g: &mut (impl Game + ?Sized),
        gives: &[(u32, Cmd)],
        name: &str,
        refill_all: bool,
        readable: bool,
    ) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        let hashes: Vec<u32> = gives.iter().map(|w| w.0).filter(|&h| h != 0).collect();
        if hashes.is_empty() {
            return outcome(
                Mark::Unavailable,
                format!("{name}: not a weapon of this game build."),
            );
        }
        // The same again while it is under way is not given twice.
        if self.busy(|p| matches!(p, Pending::Weapons { hashes: h, .. } if *h == hashes)) {
            return outcome(Mark::Working, format!("{name}: still being given."));
        }
        if self.busy(|p| matches!(p, Pending::Weapons { .. })) {
            return outcome(Mark::Working, "A weapon is still being given.");
        }
        for &(h, cmd) in gives {
            if h != 0
                && let Err(o) = Self::sent(g, cmd)
            {
                return o;
            }
        }
        if !readable {
            if let Err(o) = Self::sent(g, refill(refill_all)) {
                return o;
            }
            return outcome(
                Mark::Sent,
                format!("{name}: given, with a refill of its ammo: sent, unverified."),
            );
        }
        self.wait(Pending::Weapons {
            hashes,
            name: name.to_owned(),
            refill_all,
            hits: f.weapon_hits,
            round: None,
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{name}: giving..."))
    }

    /// The part being fitted in category `cat` of `vehicle`, if one is.
    pub(super) fn fitting(&self, cat: u32, vehicle: u64) -> Option<u32> {
        self.pending.iter().find_map(|w| match &w.p {
            Pending::Part {
                cat: c,
                part,
                vehicle: v,
                ..
            } if *c == cat && *v == vehicle => Some(*part),
            _ => None,
        })
    }

    /// Spawns a vehicle saved with what this menu gave it, and seats the
    /// player in it; the paint and upgrades are given once the player is.
    pub(super) fn spawn_build(&mut self, g: &mut (impl Game + ?Sized), name: &str, hash64: u64, custom: Custom) -> Outcome {
        self.spawn_as(g, name, hash64, true, custom, false)
    }

    /// What this menu gave the vehicle `vehicle`.
    pub(super) fn custom(&self, vehicle: u64) -> Custom {
        self.custom_of(vehicle)
    }

    /// Spawns the vehicle `hash64` near the player; with `enter`, seats
    /// the player in it once the game has made it.
    pub(super) fn spawn(&mut self, g: &mut (impl Game + ?Sized), name: &str, hash64: u64, enter: bool) -> Outcome {
        self.spawn_as(g, name, hash64, enter, Custom::default(), false)
    }

    fn spawn_as(&mut self, g: &mut (impl Game + ?Sized), name: &str, hash64: u64, enter: bool, custom: Custom, copy: bool) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if hash64 == 0 {
            return outcome(Mark::Unavailable, format!("{name}: not a vehicle of this game build."));
        }
        if f.spawn_pending || self.busy(|p| matches!(p, Pending::Spawn { .. })) {
            return outcome(Mark::Working, "A vehicle is still being spawned.");
        }
        // A copy leaves the vehicle it is of where it is. The engine sets a
        // spawned vehicle down on clear ground in front of the player; the
        // player is seated here, once it is seen to be there.
        let cmd = Cmd::SpawnVehicleHash64 { hash64, keep_prev: copy, warp_inside: false, disable_alarm: true };
        if let Err(o) = Self::sent(g, cmd) {
            return o;
        }
        self.wait(Pending::Spawn {
            name: name.to_owned(),
            spawns: f.spawns,
            enter,
            seating: None,
            custom,
            copy,
            since: f.ticks,
        });
        outcome(Mark::Working, format!("{name}: spawning..."))
    }

    /// Spawns another of the vehicle the player is in (`name_of` names a
    /// model the game lists), with what this menu gave the first.
    pub(super) fn duplicate(&mut self, g: &mut (impl Game + ?Sized), name_of: impl Fn(u64) -> Option<String>, enter: bool) -> Outcome {
        let f = match Self::ready(g) {
            Ok(f) => f,
            Err(o) => return o,
        };
        if f.vehicle == 0 {
            return outcome(Mark::Unavailable, "No vehicle to duplicate: get in one first.");
        }
        if f.vehicle_model == 0 {
            return outcome(Mark::Unavailable, "This vehicle's model could not be read; it is not duplicated.");
        }
        let Some(name) = name_of(f.vehicle_model) else {
            return outcome(Mark::Unavailable, "This vehicle's model is not one the game lists for spawning; it is not duplicated.");
        };
        let custom = self.custom_of(f.vehicle);
        self.spawn_as(g, &name, f.vehicle_model, enter, custom, true)
    }

    fn custom_of(&self, vehicle: u64) -> Custom {
        self.customs.iter().find(|c| c.0 == vehicle).map(|c| c.1).unwrap_or_default()
    }

    /// Notes what the menu did to the vehicle the player is in.
    pub(super) fn note_custom(&mut self, vehicle: u64, change: impl FnOnce(&mut Custom)) {
        if vehicle == 0 {
            return;
        }
        match self.customs.iter_mut().find(|c| c.0 == vehicle) {
            Some(c) => change(&mut c.1),
            None => {
                let mut c = Custom::default();
                change(&mut c);
                self.customs.push((vehicle, c));
                // Vehicles come and go: the newest few are kept.
                if self.customs.len() > 32 {
                    self.customs.remove(0);
                }
            }
        }
    }

    /// Looks at the game for the actions under way; what was settled, each
    /// with the action's name. `now` is the menu's clock.
    pub(super) fn poll(
        &mut self,
        g: &mut (impl Game + ?Sized),
        now: Instant,
    ) -> Vec<(String, Outcome)> {
        if self.pending.is_empty() && !self.swapped && self.body_lead.is_none() {
            return Vec::new();
        }
        let f = g.facts();
        let mut done = Vec::new();
        // The lead played changed (the story's switch): the engine keeps one
        // body, so the other lead's physique is given to it.
        if let (Some(was), Some(now)) = (self.body_lead, f.lead)
            && was != now
            && f.session == Session::Ready
            && !f.animal
        {
            let body = self.bodies[now.at()].clone();
            if body.commands().into_iter().all(|cmd| g.send(cmd)) {
                self.body_lead = self.body_given(now);
                let what = if body.is_default() {
                    "the game's own"
                } else {
                    "the one this menu kept"
                };
                done.push((
                    "Body & Physique".to_owned(),
                    outcome(
                        Mark::Sent,
                        format!("Now {}: {what} physique given to the body.", now.name()),
                    ),
                ));
            }
        }
        // The game puts the story's character back itself at times (a
        // death, a cutscene, a mission's start): that is said, once.
        if self.swapped && f.session == Session::Ready && f.model != 0 && !f.playing_as_another() && !self.busy(|p| matches!(p, Pending::Model { .. } | Pending::Unswap { .. })) {
            self.swapped = false;
            done.push((
                "Play As".to_owned(),
                outcome(
                    Mark::Unavailable,
                    "The game put the original character back (a death, cutscene or mission does).",
                ),
            ));
        }
        // The engine detached or was switched off: the session the actions
        // were sent in is over, and nothing of it can be read back.
        let ended = match f.session {
            Session::Off | Session::NotStarted(_) | Session::Searching(_) => f.session.why_not(),
            Session::Ready | Session::Loading => None,
        };
        let mut keep = Vec::new();
        for mut w in std::mem::take(&mut self.pending) {
            let what = w.p.what();
            if let Some(why) = &ended {
                done.push((what.clone(), outcome(Mark::Unavailable, format!("{what}: not confirmed, the session ended before the game answered. {why}"))));
                continue;
            }
            let seen = *w.seen.get_or_insert(now);
            match self.step(g, &f, &mut w.p) {
                Some(o) => done.push((what, o)),
                // The ticks stand still while the game is paused or loads:
                // the clock gives up on it, and frees its guard.
                None if now.saturating_duration_since(seen) >= TIMEOUT => done.push((
                    what.clone(),
                    outcome(Mark::Failed, format!("{what}: timed out, no answer from the game in {} s (paused or loading); not confirmed.", TIMEOUT.as_secs())),
                )),
                None => {
                    // Not read back yet: the game is asked anew once its
                    // step has settled, then every [`ASK_EVERY`] ticks
                    // (never on a tick that stands still).
                    if let Some(cmd) = w.p.probe()
                        && asks_anew(w.probed, w.p.since(), f.ticks)
                        && g.send(cmd)
                    {
                        w.probed = Some(f.ticks);
                    }
                    keep.push(w);
                }
            }
        }
        self.pending = keep;
        done
    }

    fn step(&mut self, g: &mut (impl Game + ?Sized), f: &Facts, p: &mut Pending) -> Option<Outcome> {
        let settled = |since: u64| f.ticks >= since + SETTLE;
        let late = |since: u64| f.ticks >= since + GIVE_UP;
        match p {
            Pending::Deposit { amount, before, since } => {
                let Some((bank, pocket)) = *before else {
                    if settled(*since) {
                        if !g.send(Cmd::AddStoryCashAccount { amount: *amount, account: 1 }) {
                            return Some(outcome(Mark::Unavailable, "Not sent: the game's queue is full. Try again."));
                        }
                        *before = Some((f.bank, f.pocket));
                        *since = f.ticks;
                    }
                    return None;
                };
                if !settled(*since) {
                    return None;
                }
                let gained = f.bank - bank;
                let pocket_note = if f.pocket == pocket { "pocket cash unchanged".to_owned() } else { format!("pocket cash now {}", dollars(f.pocket)) };
                if gained >= *amount {
                    Some(outcome(Mark::Confirmed, format!("BuckMe +{} confirmed: {} to {}; {pocket_note}.", dollars(gained), dollars(bank), dollars(f.bank))))
                } else if gained > 0 {
                    Some(outcome(
                        Mark::Confirmed,
                        format!("BuckMe took {} of {} (the account's limit): {} to {}; {pocket_note}.", dollars(gained), dollars(*amount), dollars(bank), dollars(f.bank)),
                    ))
                } else if late(*since) {
                    Some(outcome(Mark::Failed, format!("BuckMe deposit not confirmed: the balance still reads {}.", dollars(f.bank))))
                } else {
                    None
                }
            }
            Pending::Wanted { was, since } => {
                if !settled(*since) {
                    return None;
                }
                match (f.wanted, *was) {
                    (Some(0), Some(n)) if n > 0 => Some(outcome(Mark::Confirmed, format!("Wanted level cleared (it was {}); the game reads 0.", stars(n)))),
                    (Some(0), _) => Some(outcome(Mark::Confirmed, "Wanted level is clear: the game reads 0.")),
                    (Some(n), _) if late(*since) => Some(outcome(Mark::Failed, format!("Wanted level not cleared: the game still reads {}.", stars(n)))),
                    (None, _) if late(*since) => Some(outcome(Mark::Failed, "Wanted level not confirmed: the game gave no wanted state to read.")),
                    _ => None,
                }
            }
            Pending::Outfit { handle, name, since } => {
                if !settled(*since) {
                    return None;
                }
                if f.outfit == *handle {
                    Some(outcome(Mark::Confirmed, format!("{name}: worn (the game reads it back).")))
                } else if late(*since) {
                    Some(outcome(Mark::Unavailable, format!("{name}: the game did not take it for this character; the outfit worn is kept.")))
                } else {
                    None
                }
            }
            Pending::Restore { to, was, since } => {
                if !settled(*since) {
                    return None;
                }
                match *to {
                    Some(original) if f.outfit == original => Some(outcome(Mark::Confirmed, "Original outfit restored (the game reads it back).")),
                    None if f.outfit != 0 && f.outfit != *was => Some(outcome(Mark::Confirmed, "The character's own outfit is worn (the game reads a different outfit than before).")),
                    None if late(*since) => {
                        Some(outcome(Mark::Unavailable, "Restore sent. Nothing to compare with: this menu had not changed the outfit, and the game reads the same one."))
                    }
                    Some(_) if late(*since) => Some(outcome(Mark::Failed, "Original outfit not confirmed: the game reads another outfit.")),
                    _ => None,
                }
            }
            Pending::Spawn { name, spawns, enter, seating, custom, copy, since } => {
                let what = if *copy { format!("Copy of {name}") } else { name.clone() };
                if let Some(seated_since) = *seating {
                    if f.spawned != 0 && f.vehicle == f.spawned {
                        let mut text = format!("{what}: spawned, and you are in it.");
                        if !*copy && custom.any() {
                            if let Some(rgb) = custom.paint {
                                g.send(Cmd::SetVehicleCustomRgb(rgb));
                            }
                            if custom.maxed {
                                g.send(Cmd::MaxUpgradeVehicle);
                            }
                            let c = *custom;
                            self.note_custom(f.vehicle, |to| *to = c);
                            text.push_str(" Its saved paint and upgrades were queued.");
                        }
                        if *copy {
                            if custom.any() {
                                if let Some(rgb) = custom.paint {
                                    g.send(Cmd::SetVehicleCustomRgb(rgb));
                                }
                                if custom.maxed {
                                    g.send(Cmd::MaxUpgradeVehicle);
                                }
                                let c = *custom;
                                self.note_custom(f.vehicle, |to| *to = c);
                                text.push_str(" The paint and upgrades this menu gave the first were given to it.");
                            } else {
                                text.push_str(" Same model; paint and upgrades set outside this menu cannot be read, and are not copied.");
                            }
                        }
                        return Some(outcome(Mark::Confirmed, text));
                    }
                    if f.ticks >= seated_since + GIVE_UP {
                        return Some(outcome(Mark::Failed, format!("{what}: spawned, but you were not seated in it.")));
                    }
                    return None;
                }
                if f.spawns > *spawns && f.spawned != 0 {
                    if !*enter {
                        let note = if *copy && custom.any() { " Enter it from this menu to copy the paint and upgrades." } else { "" };
                        return Some(outcome(Mark::Confirmed, format!("{what}: spawned beside you.{note}")));
                    }
                    if !g.send(Cmd::WarpIntoLastSpawnedVehicle) {
                        return Some(outcome(Mark::Failed, format!("{what}: spawned, but the game's queue is full; get in yourself.")));
                    }
                    *seating = Some(f.ticks);
                    return None;
                }
                // A model still loading is waited for.
                if late(*since) && !f.spawn_pending {
                    return Some(outcome(Mark::Failed, format!("{what}: the game did not spawn it (no clear ground, or the model did not load).")));
                }
                None
            }
            Pending::Model { hash64, name, was, since } => {
                if !settled(*since) {
                    return None;
                }
                // The model read is the one asked for, and the player is in
                // the world with it (the session is ready).
                if f.model == *hash64 && f.session == Session::Ready {
                    self.swapped = true;
                    return Some(outcome(Mark::Confirmed, format!("You play as {name} (the game reads the model back). Restore Original Character undoes it.")));
                }
                if late(*since) {
                    let still = if f.model == *was { "you are who you were" } else { "the game reads another model" };
                    return Some(outcome(Mark::Failed, format!("{name}: the game did not load the model; {still}.")));
                }
                None
            }
            Pending::Unswap { to, since } => {
                if !settled(*since) {
                    return None;
                }
                if f.model == *to && !f.animal && f.session == Session::Ready {
                    self.swapped = false;
                    return Some(outcome(Mark::Confirmed, "Original character restored (the game reads the model back)."));
                }
                late(*since).then(|| outcome(Mark::Failed, "The original character was not restored: the game reads another model. Try Restore again."))
            }
            Pending::Actor { name, actors, since } => {
                if f.actors > *actors {
                    return Some(outcome(Mark::Confirmed, format!("{name}: spawned nearby. Clean Up removes what this menu spawned.")));
                }
                late(*since).then(|| outcome(Mark::Failed, format!("{name}: the game did not spawn it (the model did not load).")))
            }
            Pending::Part {
                cat,
                part,
                name,
                vehicle,
                again,
                since,
            } => {
                if !settled(*since) {
                    return None;
                }
                let read = (f.parts.vehicle == *vehicle)
                    .then(|| f.parts.slot(*cat).map(|s| s.fitted))
                    .flatten();
                if read == Some(*part) {
                    let text = if *part == 0 {
                        format!("{name}: taken off (the game reads nothing fitted).")
                    } else {
                        format!("{name}: fitted (the game reads it back).")
                    };
                    return Some(outcome(Mark::Confirmed, text));
                }
                // One more read, in case the game took the part a tick late.
                if !*again {
                    *again = true;
                    *since = f.ticks;
                    if !g.send(Cmd::ScanVehicleLscMods) {
                        return Some(outcome(
                            Mark::Failed,
                            format!(
                                "{name}: not confirmed, and the game's queue is full to read the parts again."
                            ),
                        ));
                    }
                    return None;
                }
                Some(outcome(
                    Mark::Failed,
                    match read {
                        _ if f.parts.vehicle != *vehicle => {
                            format!("{name}: not confirmed, the parts read are of another vehicle.")
                        }
                        None => format!(
                            "{name}: not confirmed, the game no longer lists this category for the vehicle."
                        ),
                        Some(_) => format!(
                            "{name}: the game did not take it; it reads another part fitted."
                        ),
                    },
                ))
            }
            Pending::Weapons {
                hashes,
                name,
                refill_all,
                hits,
                round,
                since,
            } => {
                let n = hashes.len() as u32;
                let Some(at) = *round else {
                    // The gives have run: the game is asked whether the
                    // character has each.
                    if settled(*since) {
                        *hits = f.weapon_hits;
                        *round = Some(f.ticks);
                        for &h in hashes.iter() {
                            g.send(Cmd::ProbeRefreshDiag {
                                check_weapon_hash: h,
                            });
                        }
                    }
                    return None;
                };
                if f.ticks < at + SETTLE {
                    return None;
                }
                let has = f.weapon_hits.wrapping_sub(*hits).min(n);
                if has >= n {
                    g.send(refill(*refill_all));
                    let what = if n == 1 {
                        format!("{name}: given (the game reads it in your inventory)")
                    } else {
                        format!("{name}: all {n} given (the game reads each in your inventory)")
                    };
                    let refill = if *refill_all {
                        "a refill of every weapon's ammo"
                    } else {
                        "a refill of the weapon in your hands"
                    };
                    return Some(outcome(
                        Mark::Confirmed,
                        format!("{what}; {refill} was sent."),
                    ));
                }
                if f.ticks >= *since + WEAPON_GIVE_UP {
                    let text = if n == 1 {
                        format!(
                            "{name}: the game did not give it (the inventory does not read it)."
                        )
                    } else {
                        format!(
                            "{name}: the game reads {has} of the {n} weapons in your inventory."
                        )
                    };
                    return Some(outcome(Mark::Failed, text));
                }
                // Not all read yet: asked again, a round at a time, no
                // sooner than [`ASK_EVERY`] ticks after the last.
                if f.ticks < at + ASK_EVERY {
                    return None;
                }
                *hits = f.weapon_hits;
                *round = Some(f.ticks);
                for &h in hashes.iter() {
                    g.send(Cmd::ProbeRefreshDiag {
                        check_weapon_hash: h,
                    });
                }
                None
            }
            Pending::Item {
                item,
                quantity,
                name,
                given,
                since,
            } => {
                if f.items_given > *given && f.last_item == *item {
                    return Some(outcome(
                        Mark::Confirmed,
                        format!(
                            "{name}: given ({quantity} asked); the game's inventory took it. How many you hold is not read."
                        ),
                    ));
                }
                late(*since).then(|| {
                    outcome(
                        Mark::Failed,
                        format!("{name}: the game's inventory did not take it (full, or not this character's)."),
                    )
                })
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A game made up: commands change its state a tick after they are
    /// sent, as the engine's queue does.
    #[derive(Debug, Default)]
    pub(in super::super) struct Fake {
        pub facts: Facts,
        pub sent: Vec<Cmd>,
        queue: Vec<Cmd>,
        /// What the made-up game refuses.
        pub bank_limit: Option<i64>,
        pub no_spawn: bool,
        pub no_seat: bool,
        pub refuses_outfit: Option<u32>,
        pub full: bool,
        pub default_outfit: u32,
        pub level: i32,
        /// A model the made-up game cannot load.
        pub no_model: Option<u64>,
        /// The parts of the vehicle the player is in, as they are; a part
        /// the made-up game does not fit.
        pub garage: Vec<Slot>,
        pub refuses_part: Option<u32>,
        /// An item the made-up game's inventory does not take.
        pub refuses_item: Option<u32>,
        /// The weapons the character has, and one the game does not give.
        pub owned: Vec<u32>,
        pub refuses_weapon: Option<u32>,
        /// How many times the game's state was read.
        pub reads: u32,
    }

    /// The model the made-up game's player starts as.
    pub(in super::super) const LUCIA: u64 = 0x1C1A;

    impl Fake {
        pub(in super::super) fn ready() -> Fake {
            Fake {
                facts: Facts { session: Session::Ready, bank: 1_000, pocket: 250, outfit: 7, lead: Some(Lead::Lucia), model: LUCIA, ..Facts::default() },
                default_outfit: 7,
                ..Fake::default()
            }
        }

        /// One tick of the game: what was queued runs.
        pub(in super::super) fn tick(&mut self) {
            self.facts.ticks += 1;
            for cmd in std::mem::take(&mut self.queue) {
                match cmd {
                    Cmd::AddStoryCashAccount { amount, account: 1 } => {
                        let room = self.bank_limit.map_or(amount, |limit| (limit - self.facts.bank).clamp(0, amount));
                        self.facts.bank += room;
                    }
                    Cmd::AddStoryCashAccount { amount, account: 0 } => self.facts.pocket += amount,
                    Cmd::ClearWantedIfActive => self.level = 0,
                    Cmd::SetWantedLevel(n) => self.level = n,
                    Cmd::ProbeRefreshDiag { check_weapon_hash } => {
                        self.facts.wanted = Some(self.level);
                        if check_weapon_hash != 0 && self.owned.contains(&check_weapon_hash) {
                            self.facts.weapon_hits += 1;
                        }
                    }
                    Cmd::GiveWeapon { hash32, .. } if self.refuses_weapon != Some(hash32) => {
                        if !self.owned.contains(&hash32) {
                            self.owned.push(hash32);
                        }
                    }
                    Cmd::ApplyPedOutfitHandle(h) if self.refuses_outfit != Some(h) => self.facts.outfit = h,
                    Cmd::RestoreDefaultOutfit => self.facts.outfit = self.default_outfit,
                    Cmd::SpawnVehicleHash64 { .. } if !self.no_spawn => {
                        self.facts.spawns += 1;
                        self.facts.spawned = 0x5000_0000 + self.facts.spawns * 0x100;
                    }
                    Cmd::WarpIntoLastSpawnedVehicle if !self.no_seat => self.facts.vehicle = self.facts.spawned,
                    Cmd::SetPlayerSkinHash64(h) | Cmd::BecomeAnimalSkin { hash64: h, .. } if self.no_model != Some(h) => {
                        if self.facts.original == 0 {
                            self.facts.original = self.facts.model;
                        }
                        self.facts.model = h;
                        self.facts.animal = matches!(cmd, Cmd::BecomeAnimalSkin { .. });
                        self.facts.lead = None;
                    }
                    Cmd::RestoreOriginalPlayerSkin if self.facts.original != 0 => {
                        self.facts.model = self.facts.original;
                        self.facts.animal = false;
                        self.facts.lead = Some(Lead::Lucia);
                    }
                    Cmd::SpawnPedEx { hash64, .. } if self.no_model != Some(hash64) => self.facts.actors += 1,
                    // As the engine does, the parts last read are changed
                    // to what was asked at once, whether the game took it
                    // or not: only a read after says.
                    Cmd::ApplyVehicleLscItem {
                        cat_hash,
                        item_hash,
                    }
                    | Cmd::RemoveVehicleLscItem {
                        cat_hash,
                        item_hash,
                    } => {
                        let to = if matches!(cmd, Cmd::ApplyVehicleLscItem { .. }) {
                            item_hash
                        } else {
                            0
                        };
                        if let Some(s) = self
                            .facts
                            .parts
                            .slots
                            .iter_mut()
                            .find(|s| s.cat == cat_hash)
                        {
                            s.fitted = to;
                        }
                        if self.refuses_part != Some(item_hash)
                            && let Some(s) = self.garage.iter_mut().find(|s| s.cat == cat_hash)
                        {
                            s.fitted = to;
                        }
                    }
                    Cmd::ScanVehicleLscMods => {
                        self.facts.parts = Parts {
                            vehicle: self.facts.vehicle,
                            slots: self.garage.clone(),
                        }
                    }
                    Cmd::GiveInventoryItem { item_hash32, .. }
                        if self.refuses_item != Some(item_hash32) =>
                    {
                        self.facts.items_given += 1;
                        self.facts.last_item = item_hash32;
                    }
                    _ => {}
                }
            }
        }

    }

    impl Game for Fake {
        fn facts(&mut self) -> Facts {
            self.reads += 1;
            self.facts.clone()
        }

        fn send(&mut self, cmd: Cmd) -> bool {
            if self.full {
                return false;
            }
            self.sent.push(cmd);
            self.queue.push(cmd);
            true
        }
    }

    /// One fixed point of the menu's clock: the tests' time moves only
    /// when a test moves it.
    pub(in super::super) fn at() -> Instant {
        static AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *AT.get_or_init(Instant::now)
    }

    /// Runs the game until the actions under way are settled.
    fn settle(a: &mut Actions, g: &mut Fake) -> Vec<Outcome> {
        let mut out = Vec::new();
        for _ in 0..(3 * GIVE_UP) {
            g.tick();
            out.extend(a.poll(g, at()).into_iter().map(|(_, o)| o));
            if !a.working() {
                break;
            }
        }
        out
    }

    #[test]
    fn a_deposit_is_confirmed_by_the_balance_read_back() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        assert_eq!(a.deposit(&mut g, 100_000).mark, Mark::Working);
        // The balance is read before anything is added.
        assert!(matches!(g.sent[..], [Cmd::RefreshCashBalances]));
        let done = settle(&mut a, &mut g);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].mark, Mark::Confirmed);
        assert_eq!(done[0].text, "BuckMe +$100,000 confirmed: $1,000 to $101,000; pocket cash unchanged.");
        assert!(matches!(g.sent[..], [Cmd::RefreshCashBalances, Cmd::AddStoryCashAccount { amount: 100_000, account: 1 }]));
        assert_eq!((g.facts.bank, g.facts.pocket), (101_000, 250));
    }

    #[test]
    fn a_deposit_the_game_does_not_take_is_not_called_done() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.bank_limit = Some(1_000);
        a.deposit(&mut g, 5_000);
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].mark, Mark::Failed);
        assert!(done[0].text.contains("still reads $1,000"), "{}", done[0].text);
        // A limit part of the way is said as it is.
        g.bank_limit = Some(3_000);
        a.deposit(&mut g, 5_000);
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].mark, Mark::Confirmed);
        assert!(done[0].text.starts_with("BuckMe took $2,000 of $5,000"), "{}", done[0].text);
    }

    #[test]
    fn nothing_is_sent_unless_the_session_is_ready() {
        for session in [Session::Off, Session::NotStarted("no folder".into()), Session::Searching(String::new()), Session::Loading] {
            let (mut a, mut g) = (Actions::default(), Fake::ready());
            g.facts.session = session.clone();
            g.facts.vehicle = 0x4000;
            g.facts.vehicle_model = 9;
            for o in [
                a.deposit(&mut g, 100),
                a.clear_wanted(&mut g),
                a.outfit(&mut g, 9, "Suit"),
                a.restore_outfit(&mut g),
                a.spawn(&mut g, "Car", 9, true),
                a.duplicate(&mut g, |_| Some("Car".into()), true),
            ] {
                assert_eq!(o.mark, Mark::Unavailable, "{session:?}: {}", o.text);
            }
            assert!(g.sent.is_empty(), "{session:?}");
            assert!(!a.working());
        }
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        assert_eq!(a.deposit(&mut g, 0).mark, Mark::Unavailable);
        assert_eq!(a.deposit(&mut g, MOST_DEPOSIT + 1).mark, Mark::Unavailable);
        g.full = true;
        assert_eq!(a.deposit(&mut g, 100).mark, Mark::Unavailable);
        assert!(g.sent.is_empty() && !a.working());
    }

    #[test]
    fn wanted_is_cleared_and_read_back() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.level = 3;
        g.facts.wanted = Some(3);
        assert_eq!(a.clear_wanted(&mut g).mark, Mark::Working);
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].mark, Mark::Confirmed);
        assert_eq!(done[0].text, "Wanted level cleared (it was 3 stars); the game reads 0.");
        // At zero already it is read, and said to be clear.
        let done = {
            a.clear_wanted(&mut g);
            settle(&mut a, &mut g)
        };
        assert_eq!(done[0].text, "Wanted level is clear: the game reads 0.");
    }

    #[test]
    fn an_outfit_is_worn_only_if_the_game_reads_it_back() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        a.outfit(&mut g, 21, "Beach");
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Confirmed);
        assert_eq!(a.outfit(&mut g, 21, "Beach").text, "Beach: already worn.");
        // One the game refuses for this character.
        g.refuses_outfit = Some(33);
        a.outfit(&mut g, 33, "Uniform");
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].mark, Mark::Unavailable);
        assert_eq!(g.facts.outfit, 21, "the outfit worn is kept");
        // Back to the one worn before the menu changed anything.
        a.restore_outfit(&mut g);
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].text, "Original outfit restored (the game reads it back).");
        assert_eq!(g.facts.outfit, 7);
        assert_eq!(a.outfit(&mut g, 0, "Nothing").mark, Mark::Unavailable);
    }

    #[test]
    fn a_vehicle_is_entered_only_once_it_is_there() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        assert_eq!(a.spawn(&mut g, "Coupe", 0xC0, true).mark, Mark::Working);
        // Not seated by the spawn itself.
        assert!(matches!(g.sent[..], [Cmd::SpawnVehicleHash64 { hash64: 0xC0, keep_prev: false, warp_inside: false, .. }]));
        assert_eq!(a.spawn(&mut g, "Other", 0xC1, true).mark, Mark::Working, "one at a time");
        assert_eq!(g.sent.len(), 1);
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].text, "Coupe: spawned, and you are in it.");
        assert!(matches!(g.sent[..], [Cmd::SpawnVehicleHash64 { .. }, Cmd::WarpIntoLastSpawnedVehicle]));
        assert_eq!(g.facts.vehicle, g.facts.spawned);

        // No spawn: nothing is entered, and it is not called spawned.
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.no_spawn = true;
        a.spawn(&mut g, "Coupe", 0xC0, true);
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].mark, Mark::Failed);
        assert_eq!(g.sent.len(), 1, "no seating without a vehicle");

        // Spawned, not seated.
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.no_seat = true;
        a.spawn(&mut g, "Coupe", 0xC0, true);
        let done = settle(&mut a, &mut g);
        assert_eq!((done[0].mark, done[0].text.as_str()), (Mark::Failed, "Coupe: spawned, but you were not seated in it."));

        // Without entering.
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        a.spawn(&mut g, "Coupe", 0xC0, false);
        assert_eq!(settle(&mut a, &mut g)[0].text, "Coupe: spawned beside you.");
        assert_eq!(g.facts.vehicle, 0);
        assert_eq!(a.spawn(&mut g, "Ghost", 0, true).mark, Mark::Unavailable);
    }

    #[test]
    fn a_duplicate_keeps_the_first_and_carries_what_the_menu_gave_it() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        let name_of = |h: u64| (h == 0xC0).then(|| "Coupe".to_owned());
        assert_eq!(a.duplicate(&mut g, name_of, true).text, "No vehicle to duplicate: get in one first.");
        g.facts.vehicle = 0x4000;
        assert_eq!(a.duplicate(&mut g, name_of, true).mark, Mark::Unavailable, "a model not read");
        g.facts.vehicle_model = 0xEE;
        assert_eq!(a.duplicate(&mut g, name_of, true).mark, Mark::Unavailable, "a model not listed");
        assert!(g.sent.is_empty());

        g.facts.vehicle_model = 0xC0;
        a.note_custom(0x4000, |c| c.paint = Some([200, 30, 30]));
        a.note_custom(0x4000, |c| c.maxed = true);
        assert_eq!(a.duplicate(&mut g, name_of, true).mark, Mark::Working);
        assert!(matches!(g.sent[..], [Cmd::SpawnVehicleHash64 { hash64: 0xC0, keep_prev: true, warp_inside: false, .. }]));
        let done = settle(&mut a, &mut g);
        assert_eq!(done[0].mark, Mark::Confirmed);
        assert!(done[0].text.starts_with("Copy of Coupe: spawned, and you are in it."), "{}", done[0].text);
        assert!(matches!(g.sent[2..], [Cmd::SetVehicleCustomRgb([200, 30, 30]), Cmd::MaxUpgradeVehicle]));
        assert_ne!(g.facts.vehicle, 0x4000);
        // The copy has them now, for a copy of the copy.
        assert_eq!(a.custom_of(g.facts.vehicle), Custom { paint: Some([200, 30, 30]), maxed: true });

        // A vehicle this menu gave nothing: the model only, and it says so.
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.facts.vehicle = 0x4000;
        g.facts.vehicle_model = 0xC0;
        a.duplicate(&mut g, name_of, true);
        let done = settle(&mut a, &mut g);
        assert!(done[0].text.ends_with("are not copied."), "{}", done[0].text);
        assert_eq!(g.sent.len(), 2);
    }

    #[test]
    fn playing_as_another_is_confirmed_by_the_model_and_keeps_the_way_back() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        const DOG: u64 = 0xD06;
        const CAL: u64 = 0xCA1;
        assert_eq!(a.restore_character(&mut g).mark, Mark::Confirmed, "nothing to restore");
        assert!(g.sent.is_empty(), "and nothing sent for it");
        assert_eq!(a.play_as(&mut g, DOG, "Boxer Dog", true, false).mark, Mark::Working);
        assert_eq!(a.play_as(&mut g, CAL, "Cal", false, false).mark, Mark::Working, "one at a time");
        let said = settle(&mut a, &mut g);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].mark, Mark::Confirmed, "{}", said[0].text);
        assert!(matches!(g.sent[..], [Cmd::BecomeAnimalSkin { hash64: DOG, aquatic: false }]));
        assert!(g.facts.animal && g.facts.playing_as_another());
        // A second change keeps the first character as the one to go back to.
        a.play_as(&mut g, CAL, "Cal", false, false);
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Confirmed);
        assert_eq!((g.facts.model, g.facts.original), (CAL, LUCIA));
        assert_eq!(a.play_as(&mut g, CAL, "Cal", false, false).text, "You already play as Cal.");
        assert_eq!(a.restore_character(&mut g).mark, Mark::Working);
        let said = settle(&mut a, &mut g);
        assert_eq!(said[0].mark, Mark::Confirmed, "{}", said[0].text);
        assert_eq!(g.facts.model, LUCIA);
        assert!(!g.facts.animal);
        assert!(matches!(g.sent.last(), Some(Cmd::RestoreOriginalPlayerSkin)));
        let before = g.sent.len();
        assert_eq!(a.restore_character(&mut g).mark, Mark::Confirmed, "pressed again");
        assert_eq!(g.sent.len(), before);
    }

    #[test]
    fn a_model_that_does_not_load_and_a_character_the_game_puts_back_are_said() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.no_model = Some(0xBAD);
        a.play_as(&mut g, 0xBAD, "Ghost", false, false);
        let said = settle(&mut a, &mut g);
        assert_eq!(said[0].mark, Mark::Failed, "{}", said[0].text);
        assert_eq!(g.facts.model, LUCIA);
        g.facts.vehicle = 0x4000;
        assert_eq!(a.play_as(&mut g, 0xD06, "Boxer Dog", true, false).mark, Mark::Unavailable, "not in a vehicle");
        g.facts.vehicle = 0;
        g.facts.session = Session::Loading;
        assert_eq!(a.play_as(&mut g, 0xD06, "Boxer Dog", true, false).mark, Mark::Unavailable, "not while loading");
        g.facts.session = Session::Ready;
        a.play_as(&mut g, 0xD06, "Boxer Dog", true, false);
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Confirmed);
        // The game itself puts the story's character back (a death).
        g.facts.model = LUCIA;
        g.facts.animal = false;
        let said = a.poll(&mut g, at());
        assert_eq!(said.len(), 1);
        assert!(
            said[0]
                .1
                .text
                .starts_with("The game put the original character back"),
            "{}",
            said[0].1.text
        );
        assert!(a.poll(&mut g, at()).is_empty(), "said once");
    }

    #[test]
    fn an_actor_spawned_nearby_is_apart_from_the_player() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        assert_eq!(a.spawn_actor(&mut g, 0xD06, "Boxer Dog").mark, Mark::Working);
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Confirmed);
        assert!(matches!(g.sent[..], [Cmd::SpawnPedEx { hash64: 0xD06, role: 0, weapon_hash32: 0, invincible: false, add_to_spooner: true }]));
        assert_eq!((g.facts.model, g.facts.actors), (LUCIA, 1), "the player is who they were");
        g.no_model = Some(0xBAD);
        a.spawn_actor(&mut g, 0xBAD, "Ghost");
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Failed);
    }

    #[test]
    fn a_saved_build_is_given_its_paint_and_upgrades_once_the_player_is_in_it() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        a.spawn_build(&mut g, "Coupe: mine", 0xC0, Custom { paint: Some([1, 2, 3]), maxed: true });
        let said = settle(&mut a, &mut g);
        assert_eq!(said[0].mark, Mark::Confirmed, "{}", said[0].text);
        assert!(matches!(g.sent[g.sent.len() - 2..], [Cmd::SetVehicleCustomRgb([1, 2, 3]), Cmd::MaxUpgradeVehicle]));
        assert_eq!(a.custom(g.facts.vehicle), Custom { paint: Some([1, 2, 3]), maxed: true });
    }

    #[test]
    fn an_action_the_game_never_answers_times_out_by_the_clock() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        assert_eq!(a.deposit(&mut g, 100_000).mark, Mark::Working);
        // The game's tick stands still (paused): no tick ever passes.
        let t0 = at();
        assert!(a.poll(&mut g, t0).is_empty());
        assert!(
            a.poll(&mut g, t0 + TIMEOUT - Duration::from_millis(1))
                .is_empty()
        );
        assert_eq!(
            a.deposit(&mut g, 5).text,
            "A deposit is still being confirmed."
        );
        let said = a.poll(&mut g, t0 + TIMEOUT);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].0, "Add to BuckMe Bank");
        assert_eq!(said[0].1.mark, Mark::Failed);
        assert!(said[0].1.text.contains("timed out"), "{}", said[0].1.text);
        assert!(!a.working());
        // Its guard is gone: the next deposit is sent.
        assert_eq!(a.deposit(&mut g, 5).text, "BuckMe: depositing $5...");
    }

    #[test]
    fn a_session_that_ends_clears_what_waits() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        a.deposit(&mut g, 100_000);
        a.spawn(&mut g, "Coupe", 0xC0, true);
        assert!(a.working());
        g.facts.session = Session::Searching("the game build changed".into());
        let said = a.poll(&mut g, at());
        assert_eq!(
            said.iter()
                .map(|(what, _)| what.as_str())
                .collect::<Vec<_>>(),
            ["Add to BuckMe Bank", "Coupe"]
        );
        for (_, o) in &said {
            assert_eq!(o.mark, Mark::Unavailable, "{}", o.text);
            assert!(o.text.contains("session ended"), "{}", o.text);
        }
        assert!(!a.working());
        // Nothing more is said of them when the game is back.
        g.facts.session = Session::Ready;
        for _ in 0..10 {
            g.tick();
            assert!(a.poll(&mut g, at()).is_empty());
        }
    }

    #[test]
    fn amounts_read_as_dollars() {
        assert_eq!(dollars(0), "$0");
        assert_eq!(dollars(1_000), "$1,000");
        assert_eq!(dollars(10_000_000), "$10,000,000");
        assert_eq!(dollars(-1_250), "-$1,250");
    }

    /// The hood and the tyres of the made-up vehicle the player is in,
    /// their parts read once.
    pub(in super::super) const CAR: u64 = 0x4000;
    pub(in super::super) const HOOD: u32 = 0x659D_A09B;
    pub(in super::super) const TYRES: u32 = 0x85BE_39BE;

    pub(in super::super) fn in_a_car() -> Fake {
        let mut g = Fake::ready();
        g.facts.vehicle = CAR;
        let slot = |cat, name: &str, parts: &[(u32, &str)], fitted| Slot {
            cat,
            name: name.into(),
            parts: parts.iter().map(|&(h, n)| (h, n.into())).collect(),
            fitted,
        };
        g.garage = vec![
            slot(
                HOOD,
                "Hood / Bonnet",
                &[
                    (0xA1, "Stock Hood"),
                    (0xA2, "Carbon Hood"),
                    (0xA3, "Vented Hood"),
                ],
                0xA1,
            ),
            slot(
                TYRES,
                "Tyres",
                &[(0xB1, "Street"), (0xB2, "Off-Road")],
                0xB1,
            ),
        ];
        g.send(Cmd::ScanVehicleLscMods);
        g.tick();
        g.sent.clear();
        g
    }

    #[test]
    fn a_part_is_confirmed_by_the_parts_read_after_it_not_by_the_engines_own_note() {
        let (mut a, mut g) = (Actions::default(), in_a_car());
        let o = a.part(&mut g, HOOD, 0xA2, "Carbon Hood");
        assert_eq!(
            (o.mark, o.text.as_str()),
            (Mark::Working, "Hood / Bonnet: Carbon Hood: fitting...")
        );
        assert!(matches!(
            g.sent[..],
            [
                Cmd::ApplyVehicleLscItem {
                    cat_hash: HOOD,
                    item_hash: 0xA2
                },
                Cmd::ScanVehicleLscMods
            ]
        ));
        let done = settle(&mut a, &mut g);
        assert_eq!(
            done,
            [outcome(
                Mark::Confirmed,
                "Hood / Bonnet: Carbon Hood: fitted (the game reads it back)."
            )]
        );
        assert_eq!(g.facts.parts.slot(HOOD).map(|s| s.fitted), Some(0xA2));
        // Asked again: nothing sent.
        g.sent.clear();
        assert_eq!(
            a.part(&mut g, HOOD, 0xA2, "Carbon Hood").mark,
            Mark::Confirmed
        );
        assert!(g.sent.is_empty() && !a.working());
        // A part the game does not take: the engine notes it at once, the
        // read after says otherwise, and so does one more read.
        g.refuses_part = Some(0xB2);
        assert_eq!(a.part(&mut g, TYRES, 0xB2, "Off-Road").mark, Mark::Working);
        let done = settle(&mut a, &mut g);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].mark, Mark::Failed, "{}", done[0].text);
        assert!(
            done[0].text.contains("reads another part"),
            "{}",
            done[0].text
        );
        assert_eq!(
            g.sent
                .iter()
                .filter(|c| matches!(c, Cmd::ScanVehicleLscMods))
                .count(),
            2,
            "read once more before it is called failed"
        );
    }

    #[test]
    fn a_part_needs_the_vehicle_whose_parts_were_read() {
        let (mut a, mut g) = (Actions::default(), in_a_car());
        // Taken off: zero is none fitted; the part removed is the one fitted.
        assert_eq!(a.part(&mut g, HOOD, 0, "None").mark, Mark::Working);
        assert!(matches!(
            g.sent[..],
            [
                Cmd::RemoveVehicleLscItem {
                    cat_hash: HOOD,
                    item_hash: 0xA1
                },
                Cmd::ScanVehicleLscMods
            ]
        ));
        let done = settle(&mut a, &mut g);
        assert_eq!(
            done[0].text,
            "Hood / Bonnet: None: taken off (the game reads nothing fitted)."
        );
        // In another vehicle, or on foot: nothing is sent.
        g.sent.clear();
        g.facts.vehicle = CAR + 0x100;
        assert_eq!(
            a.part(&mut g, HOOD, 0xA2, "Carbon Hood").mark,
            Mark::Unavailable
        );
        g.facts.vehicle = 0;
        assert_eq!(
            a.part(&mut g, HOOD, 0xA2, "Carbon Hood").mark,
            Mark::Unavailable
        );
        g.facts.vehicle = CAR;
        g.facts.session = Session::Loading;
        assert_eq!(
            a.part(&mut g, HOOD, 0xA2, "Carbon Hood").mark,
            Mark::Unavailable
        );
        assert!(g.sent.is_empty() && !a.working());
    }

    #[test]
    fn a_category_the_scan_leaves_out_once_its_one_part_is_fitted_is_kept() {
        let slot = |cat, name: &str, parts: &[u32], fitted| Slot {
            cat,
            name: name.into(),
            parts: parts.iter().map(|&h| (h, format!("{h:X}"))).collect(),
            fitted,
        };
        let before = Parts {
            vehicle: CAR,
            slots: vec![
                slot(1, "Spoiler", &[0x51], 0),
                slot(2, "Hood / Bonnet", &[0xA1, 0xA2], 0xA1),
            ],
        };
        // The spoiler fitted: the scan has only the hood now.
        let now = Parts::seen(
            &before,
            CAR,
            vec![slot(2, "Hood / Bonnet", &[0xA1, 0xA2], 0xA2)],
        );
        assert_eq!(
            now,
            Parts {
                vehicle: CAR,
                slots: vec![
                    slot(2, "Hood / Bonnet", &[0xA1, 0xA2], 0xA2),
                    slot(1, "Spoiler", &[0x51], 0x51)
                ]
            }
        );
        // Kept while it stays out; a category of two parts that goes is gone.
        assert_eq!(
            Parts::seen(&now, CAR, Vec::new()).slots,
            [slot(1, "Spoiler", &[0x51], 0x51)]
        );
        // Another vehicle starts anew; and the engine's order is kept.
        let other = Parts::seen(
            &now,
            CAR + 1,
            vec![
                slot(3, "Wheels", &[1, 2], 1),
                slot(4, "Preset Composites", &[5, 6], 0),
                slot(5, "Mod Slot 0x00000005", &[7, 8], 0),
            ],
        );
        assert_eq!(
            other.slots.iter().map(|s| s.cat).collect::<Vec<_>>(),
            [4, 3, 5]
        );
    }

    /// Zombix and Adrenaline are items: given through the game's inventory,
    /// confirmed by its taking them, and refused said as such.
    pub(in super::super) const ZOMBIX: u32 = 0x2D06_662E;
    pub(in super::super) const ADRENALINE: u32 = 0x11B5_2F05;

    #[test]
    fn an_item_is_confirmed_when_the_games_inventory_takes_it() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        let o = a.give_item(&mut g, ZOMBIX, 5, "Zombix");
        assert_eq!(
            (o.mark, o.text.as_str()),
            (Mark::Working, "Zombix: giving 5...")
        );
        assert!(matches!(
            g.sent[..],
            [Cmd::GiveInventoryItem {
                item_hash32: ZOMBIX,
                quantity: 5
            }]
        ));
        // A second while the first is under way: not sent.
        assert_eq!(
            a.give_item(&mut g, ADRENALINE, 1, "Adrenaline").mark,
            Mark::Working
        );
        assert_eq!(g.sent.len(), 1);
        let done = settle(&mut a, &mut g);
        assert_eq!(
            done,
            [outcome(
                Mark::Confirmed,
                "Zombix: given (5 asked); the game's inventory took it. How many you hold is not read."
            )]
        );
        // Refused by the inventory: failed, not confirmed by another item's count.
        g.refuses_item = Some(ADRENALINE);
        assert_eq!(
            a.give_item(&mut g, ADRENALINE, 1, "Adrenaline").mark,
            Mark::Working
        );
        let done = settle(&mut a, &mut g);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].mark, Mark::Failed, "{}", done[0].text);
        // Not in the world, or no item: nothing sent.
        g.sent.clear();
        assert_eq!(a.give_item(&mut g, 0, 1, "Nothing").mark, Mark::Unavailable);
        g.facts.session = Session::Loading;
        assert_eq!(
            a.give_item(&mut g, ZOMBIX, 1, "Zombix").mark,
            Mark::Unavailable
        );
        assert!(g.sent.is_empty() && !a.working());
    }

    const PISTOL: u32 = 0x51;
    const CARBINE: u32 = 0x52;

    fn gives(hashes: &[u32]) -> Vec<(u32, Cmd)> {
        hashes
            .iter()
            .map(|&h| {
                (
                    h,
                    Cmd::GiveWeapon {
                        hash32: h,
                        award_hash32: 0,
                        ammo_award_hash32: 0,
                        equip: true,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn a_weapon_is_confirmed_by_the_games_check_of_the_inventory_and_refilled_after() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        let o = a.give_weapons(&mut g, &gives(&[PISTOL]), "Pistol", false, true);
        assert_eq!(
            (o.mark, o.text.as_str()),
            (Mark::Working, "Pistol: giving...")
        );
        // The refill waits for the weapon: sent with the give, it would fill
        // the one in the hands before.
        assert!(matches!(
            g.sent[..],
            [Cmd::GiveWeapon { hash32: PISTOL, .. }]
        ));
        // Pressed again while it is under way: not given twice.
        let again = a.give_weapons(&mut g, &gives(&[PISTOL]), "Pistol", false, true);
        assert_eq!(
            (again.mark, again.text.as_str()),
            (Mark::Working, "Pistol: still being given.")
        );
        assert_eq!(g.sent.len(), 1);
        let done = settle(&mut a, &mut g);
        assert_eq!(
            done,
            [outcome(
                Mark::Confirmed,
                "Pistol: given (the game reads it in your inventory); a refill of the weapon in your hands was sent."
            )]
        );
        let at_give = g
            .sent
            .iter()
            .position(|c| matches!(c, Cmd::GiveWeapon { .. }))
            .unwrap();
        let at_check = g
            .sent
            .iter()
            .position(|c| {
                matches!(
                    c,
                    Cmd::ProbeRefreshDiag {
                        check_weapon_hash: PISTOL
                    }
                )
            })
            .unwrap();
        let at_refill = g
            .sent
            .iter()
            .position(|c| matches!(c, Cmd::InstantRefillWeaponAmmo))
            .unwrap();
        assert!(at_give < at_check && at_check < at_refill);
    }

    #[test]
    fn a_weapon_the_game_does_not_give_fails_and_an_unchecked_one_is_said_as_sent() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.refuses_weapon = Some(CARBINE);
        a.give_weapons(
            &mut g,
            &gives(&[PISTOL, CARBINE]),
            "Loadout of 2",
            true,
            true,
        );
        let done = settle(&mut a, &mut g);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].mark, Mark::Failed);
        assert_eq!(
            done[0].text,
            "Loadout of 2: the game reads 1 of the 2 weapons in your inventory."
        );
        assert!(
            !g.sent.iter().any(|c| matches!(c, Cmd::RefillAllAmmo)),
            "no refill for a give not confirmed"
        );
        // No check of a weapon in the address table: sent, and said so.
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        let o = a.give_weapons(&mut g, &gives(&[PISTOL]), "Pistol", false, false);
        assert_eq!(o.mark, Mark::Sent);
        assert!(matches!(
            g.sent[..],
            [Cmd::GiveWeapon { .. }, Cmd::InstantRefillWeaponAmmo]
        ));
        assert!(!a.working());
    }

    #[test]
    fn a_refused_weapon_frees_the_guard_soon_and_is_asked_after_in_spaced_rounds() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.refuses_weapon = Some(CARBINE);
        a.give_weapons(&mut g, &gives(&[CARBINE]), "Carbine", false, true);
        let checks = |g: &Fake| {
            g.sent
                .iter()
                .filter(|c| {
                    matches!(
                        c,
                        Cmd::ProbeRefreshDiag {
                            check_weapon_hash: CARBINE
                        }
                    )
                })
                .count() as u64
        };
        let start = g.facts.ticks;
        let done = settle(&mut a, &mut g);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].mark, Mark::Failed);
        // Given up on within 120 ticks (about 2 s), not GIVE_UP's 900.
        assert!(
            g.facts.ticks - start <= 121,
            "{} ticks",
            g.facts.ticks - start
        );
        // One round as it settles, then one every 30 ticks.
        assert!(checks(&g) <= 5, "{} checks", checks(&g));
        // Another weapon can be given at once after.
        let o = a.give_weapons(&mut g, &gives(&[PISTOL]), "Pistol", false, true);
        assert_eq!(o.mark, Mark::Working);
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Confirmed);
    }

    #[test]
    fn a_pending_action_asks_the_game_anew_only_as_its_ticks_move() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        g.refuses_outfit = Some(33);
        a.outfit(&mut g, 33, "Uniform");
        let probes = |g: &Fake| {
            g.sent
                .iter()
                .filter(|c| matches!(c, Cmd::ProbeRefreshDiag { .. }))
                .count()
        };
        assert_eq!(probes(&g), 1, "one read with the change");
        for _ in 0..3 {
            g.tick();
        }
        a.poll(&mut g, at());
        assert_eq!(probes(&g), 2, "settled and not read back: asked again");
        // The game's tick stands still (paused): nothing more is asked.
        for _ in 0..5 {
            a.poll(&mut g, at());
        }
        assert_eq!(probes(&g), 2);
        // The ticks move: no sooner than 30 ticks after the last asking.
        for _ in 0..29 {
            g.tick();
            a.poll(&mut g, at());
        }
        assert_eq!(probes(&g), 2, "not once a tick");
        g.tick();
        a.poll(&mut g, at());
        assert_eq!(probes(&g), 3);
        // Refused to the end: a few askings in all, not one a tick.
        assert_eq!(settle(&mut a, &mut g).len(), 1);
        assert!(!a.working());
        assert!(probes(&g) <= 2 + 900 / 30, "{} askings", probes(&g));
        // Nothing pending, nothing watched: no poll reads or asks.
        let (mut idle, mut quiet) = (Actions::default(), Fake::ready());
        assert!(idle.poll(&mut quiet, at()).is_empty());
        assert!(quiet.sent.is_empty());
    }

    #[test]
    fn the_same_outfit_pressed_twice_is_sent_once() {
        let (mut a, mut g) = (Actions::default(), Fake::ready());
        a.outfit(&mut g, 21, "Beach");
        let o = a.outfit(&mut g, 21, "Beach");
        assert_eq!(
            (o.mark, o.text.as_str()),
            (Mark::Working, "Beach: still putting it on...")
        );
        assert_eq!(
            g.sent
                .iter()
                .filter(|c| matches!(c, Cmd::ApplyPedOutfitHandle(21)))
                .count(),
            1
        );
        assert_eq!(settle(&mut a, &mut g)[0].mark, Mark::Confirmed);
    }

    #[test]
    fn a_part_being_fitted_is_not_sent_again_and_taking_off_removes_it() {
        let (mut a, mut g) = (Actions::default(), in_a_car());
        a.part(&mut g, HOOD, 0xA2, "Carbon Hood");
        assert_eq!(a.fitting(HOOD, CAR), Some(0xA2));
        let o = a.part(&mut g, HOOD, 0xA2, "Carbon Hood");
        assert_eq!(o.mark, Mark::Working);
        assert_eq!(
            g.sent
                .iter()
                .filter(|c| matches!(c, Cmd::ApplyVehicleLscItem { .. }))
                .count(),
            1
        );
        // Taken off before the read: the part asked for is the one removed.
        a.part(&mut g, HOOD, 0, "None");
        assert!(g.sent.iter().any(|c| matches!(
            c,
            Cmd::RemoveVehicleLscItem {
                cat_hash: HOOD,
                item_hash: 0xA2
            }
        )));
    }
}
