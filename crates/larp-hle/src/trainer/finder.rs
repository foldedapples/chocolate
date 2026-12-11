//! The Money and Time pages' finders: the story character's cash and the
//! in-game hour, found in the title's memory by the player, without any
//! address known in advance.
//!
//! The player types the number the game shows (cash, or the hour of the
//! clock) and searches; once the number changes in the game (money spent
//! or earned, an hour gone by), they type the new one and narrow. When at
//! most [`MOST_KEPT`] places are left, those are the number: the menu
//! writes all of them (set, add, lock). Found again each run: the game
//! keeps these numbers in memory it allocates, at a new place each start.

use super::cheats::{Num, Type};
use super::memory::{self, Compare, Found, Search};

/// The most places a finder writes: more means the search is not narrow
/// enough to know which is the number.
pub const MOST_KEPT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Cash,
    Hour,
}

impl What {
    pub fn ty(self) -> Type {
        Type::I32
    }

    /// The range written.
    pub fn bounds(self) -> (i64, i64) {
        match self {
            What::Cash => (0, i64::from(i32::MAX)),
            What::Hour => (0, 23),
        }
    }

    /// The owner of the `n`th place's freeze ([`memory::freeze`]), as the
    /// Frozen page lists it.
    pub fn owner(self, n: usize) -> String {
        match self {
            What::Cash => format!("Cash lock {}", n + 1),
            What::Hour => format!("Clock lock {}", n + 1),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            What::Cash => "cash",
            What::Hour => "hour",
        }
    }
}

pub struct Finder {
    pub what: What,
    /// The number typed: what the game shows now.
    pub text: String,
    pub found: Option<Found>,
    pub search: Option<Search>,
}

impl Finder {
    pub fn new(what: What) -> Finder {
        let text = match what {
            What::Cash => "0",
            What::Hour => "12",
        };
        Finder { what, text: text.into(), found: None, search: None }
    }

    pub fn running(&self) -> bool {
        self.search.as_ref().is_some_and(|x| x.progress.running.load(std::sync::atomic::Ordering::Acquire))
    }

    /// The search's percent done, while it runs.
    pub fn percent(&self) -> u64 {
        let Some(x) = &self.search else { return 0 };
        let done = x.progress.done.load(std::sync::atomic::Ordering::Relaxed);
        let total = x.progress.total.load(std::sync::atomic::Ordering::Relaxed);
        (done * 100).checked_div(total).unwrap_or(0)
    }

    /// The places found, once few enough to be the number.
    pub fn places(&self) -> Option<Vec<u64>> {
        let f = self.found.as_ref()?;
        (!f.hits.is_empty() && f.hits.len() <= MOST_KEPT).then(|| f.hits.iter().map(|h| h.0).collect())
    }

    pub fn hits(&self) -> Option<usize> {
        self.found.as_ref().map(|f| f.hits.len())
    }

    /// The typed number, if it is one in range.
    pub fn typed(&self) -> Option<i64> {
        let n = self.text.trim().replace([',', '$', '_'], "").parse::<i64>().ok()?;
        let (lo, hi) = self.what.bounds();
        (lo..=hi).contains(&n).then_some(n)
    }

    /// A new search for the typed number, or a narrowing of the last one to
    /// the places holding it now. What the menu says.
    pub fn search(&mut self) -> String {
        if self.running() {
            return "A search is running.".into();
        }
        let Some(n) = self.typed() else {
            let (lo, hi) = self.what.bounds();
            return format!("Type the {} the game shows ({lo} to {hi}).", self.what.name());
        };
        let narrowing = self.found.as_ref().is_some_and(|f| !f.hits.is_empty());
        let (found, compare) = if narrowing { (self.found.take(), Some(Compare::Exact)) } else { (None, None) };
        self.found = None;
        self.search = Some(Search::start(found, self.what.ty(), compare, Num::Int(n)));
        if narrowing { "Narrowing...".into() } else { "Searching... (a few seconds)".into() }
    }

    /// A finished search's result, taken; what the menu says of it.
    pub fn collect(&mut self) -> Option<String> {
        if self.search.is_none() || self.running() {
            return None;
        }
        let search = self.search.take()?;
        let f = search.result.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        let n = f.hits.len();
        self.found = Some(f);
        Some(advice(self.what, n))
    }

    pub fn clear(&mut self) {
        self.unlock();
        self.found = None;
    }

    /// The number as it is in the game now (the first place's).
    pub fn now(&self) -> Option<i64> {
        let at = *self.places()?.first()?;
        let mut b = [0u8; 4];
        memory::read(at, &mut b).then(|| i64::from(i32::from_le_bytes(b)))
    }

    pub fn locked(&self) -> bool {
        let first = self.what.owner(0);
        memory::frozen_list().iter().any(|f| f.owner == first)
    }

    /// Writes `n` (clamped to the range) at every place, kept there if
    /// locked. What the menu says.
    pub fn set(&mut self, n: i64) -> String {
        let Some(places) = self.places() else { return self.not_found() };
        let (lo, hi) = self.what.bounds();
        let n = n.clamp(lo, hi);
        let bytes = (n as i32).to_le_bytes().to_vec();
        let locked = self.locked();
        let mut ok = 0;
        for (i, at) in places.iter().enumerate() {
            let wrote = if locked { memory::freeze(&self.what.owner(i), *at, bytes.clone()) } else { memory::write(*at, &bytes) };
            ok += usize::from(wrote);
        }
        self.text = n.to_string();
        match (ok, self.what) {
            (0, _) => "The places found cannot be written: search again.".into(),
            (_, What::Cash) => format!("Cash set to ${}.", grouped(n)),
            (_, What::Hour) => format!("Clock set to {n:02}:00."),
        }
    }

    /// Adds `by` to the number as it is now.
    pub fn add(&mut self, by: i64) -> String {
        match self.now() {
            Some(now) => self.set(now.saturating_add(by)),
            None => self.not_found(),
        }
    }

    /// Locks the number at what it is now, or unlocks it.
    pub fn toggle_lock(&mut self) -> String {
        if self.locked() {
            self.unlock();
            return format!("The {} is free again.", self.what.name());
        }
        let Some(places) = self.places() else { return self.not_found() };
        let mut ok = 0;
        for (i, at) in places.iter().enumerate() {
            let mut b = vec![0u8; 4];
            if memory::read(*at, &mut b) && memory::freeze(&self.what.owner(i), *at, b) {
                ok += 1;
            }
        }
        if ok == 0 { "The places found cannot be written: search again.".into() } else { format!("The {} is locked.", self.what.name()) }
    }

    pub fn unlock(&mut self) {
        for i in 0..MOST_KEPT {
            memory::unfreeze(&self.what.owner(i));
        }
    }

    fn not_found(&self) -> String {
        format!("Find the {} first.", self.what.name())
    }
}

/// What to do after a search that left `n` places.
pub fn advice(what: What, n: usize) -> String {
    let change = match what {
        What::Cash => "spend or pick up some money",
        What::Hour => "wait for the next in-game hour",
    };
    match n {
        0 => format!("Not found. Check the number typed and start over. The game may keep its {} in a form a search cannot see.", what.name()),
        1..=MOST_KEPT => format!("Found the {}: set it below.", what.name()),
        n => format!("{} places. Now {change}, type the new number and narrow.", grouped(n as i64)),
    }
}

/// `n` with thousands separated by commas.
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_typed_as_the_game_shows_them() {
        let mut f = Finder::new(What::Cash);
        f.text = "$1,250,000".into();
        assert_eq!(f.typed(), Some(1_250_000));
        f.text = "-5".into();
        assert_eq!(f.typed(), None);
        f.text = "3000000000".into();
        assert_eq!(f.typed(), None, "past an i32");
        let mut h = Finder::new(What::Hour);
        h.text = "23".into();
        assert_eq!(h.typed(), Some(23));
        h.text = "24".into();
        assert_eq!(h.typed(), None);
    }

    #[test]
    fn grouping_and_advice() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(2_147_483_647), "2,147,483,647");
        assert!(advice(What::Cash, 0).starts_with("Not found"));
        assert!(advice(What::Cash, 3).starts_with("Found the cash"));
        assert!(advice(What::Hour, 12_000).contains("12,000 places"));
        assert!(advice(What::Hour, 12_000).contains("next in-game hour"));
    }

    #[test]
    fn nothing_is_written_before_it_is_found() {
        let mut f = Finder::new(What::Cash);
        assert_eq!(f.places(), None);
        assert_eq!(f.set(100), "Find the cash first.");
        f.found = Some(Found { ty: Some(Type::I32), hits: (0..9).map(|i| (i * 4, Num::Int(5))).collect(), capped: false, scans: 1 });
        assert_eq!(f.places(), None, "nine places: not narrow enough");
        f.found.as_mut().unwrap().hits.truncate(2);
        assert_eq!(f.places(), Some(vec![0, 4]));
    }
}
