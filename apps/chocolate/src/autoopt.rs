//! Chocolate's auto-optimize: on a game's first start on this PC, the
//! settings the players' reports say work best for it
//! (`larp_hle::settings::recommend`, `docs/recommended-settings.md`) are
//! written to the title's settings files before they are read, instead of
//! being offered in a prompt that a launcher-started run may never show.
//!
//! It runs once per graphics card: a file beside `settings.ini`
//! ([`MARKER`]) keeps the card it ran for. Later starts on the same card
//! change nothing, so what the player sets afterwards (F10) stays. A
//! different card runs it again. `CHOCOLATE_AUTO_OPTIMIZE=0` (or `off`)
//! turns it off; so does `off` as the marker file's first line. A card done
//! by an older version gets the settings added since, once ([`ADDED`]).
//!
//! A variable or command-line option that sets the same thing (for example
//! AmericasLauncher's `--console`) still wins over what is written here.

use std::path::Path;

use larp_hle::settings::recommend;

/// Beside `settings.ini`: the card auto-optimize last ran for.
const MARKER: &str = "chocolate-auto-optimize.txt";

/// The auto-optimize's version, written in the marker. A card done by an
/// older one gets only what was added since ([`ADDED`]), once.
const VERSION: u32 = 2;

/// The keys each version added (index 0: version 2's).
const ADDED: [&[&str]; 1] = [&["frame_rate"]];

/// What the marker keeps of a card: its name and memory.
fn card_key(gpu: &str, vram_mb: u64) -> String {
    format!("{} {vram_mb} MB", gpu.trim())
}

/// `CHOCOLATE_AUTO_OPTIMIZE`: `0`, `off`, `false` or `no` turn it off.
fn switched_off(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|v| ["0", "off", "false", "no"].iter().any(|o| v.eq_ignore_ascii_case(o)))
}

/// What to do, from the marker's text (if the file is there) and this card.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Run,
    /// Ran for this card, by an older version: only the keys added since.
    Upgrade(Vec<&'static str>),
    /// Already ran for this card.
    Done,
    /// The marker says off.
    Off,
}

/// The version a marker names (`version <n>`); 1 where it names none.
fn marker_version(text: &str) -> u32 {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("version ").and_then(|v| v.trim().parse().ok()))
        .unwrap_or(1)
}

/// The keys added after version `from`.
fn added_since(from: u32) -> Vec<&'static str> {
    ADDED.iter().enumerate().filter(|(i, _)| *i as u32 + 2 > from).flat_map(|(_, keys)| keys.iter().copied()).collect()
}

fn plan(marker: Option<&str>, card: &str) -> Plan {
    let Some(text) = marker else { return Plan::Run };
    let first = text.lines().next().unwrap_or("").trim();
    if first.eq_ignore_ascii_case("off") {
        Plan::Off
    } else if first == card {
        let keys = added_since(marker_version(text));
        if keys.is_empty() { Plan::Done } else { Plan::Upgrade(keys) }
    } else {
        Plan::Run
    }
}

/// Runs auto-optimize for the title's settings file `settings`, before the
/// layer reads it. Says what it did on the console; never stops the run.
pub fn run(settings: &Path) {
    if switched_off(std::env::var("CHOCOLATE_AUTO_OPTIMIZE").ok().as_deref()) {
        println!("auto-optimize  off (CHOCOLATE_AUTO_OPTIMIZE)");
        return;
    }
    let hw = recommend::hardware();
    if hw.gpu.trim().is_empty() {
        println!("auto-optimize  skipped: the graphics card could not be read");
        return;
    }
    let card = card_key(&hw.gpu, hw.vram_mb);
    let Some(dir) = settings.parent() else { return };
    let marker = dir.join(MARKER);
    let only = match plan(std::fs::read_to_string(&marker).ok().as_deref(), &card) {
        Plan::Off => {
            println!("auto-optimize  off ({})", marker.display());
            return;
        }
        Plan::Done => {
            println!("auto-optimize  already done for {card}; F10 keeps your own changes");
            return;
        }
        Plan::Upgrade(keys) => Some(keys),
        Plan::Run => None,
    };
    let proposal = recommend::propose(hw, None);
    let mut changes = recommend::changes(&proposal, &recommend::current_in_files(settings));
    if let Some(keys) = &only {
        // Done before: only the new settings, each only where it is still
        // at its default (the recommendation's own guard).
        changes.retain(|c| keys.contains(&c.line.key));
        println!("auto-optimize  updating for {card}: {}", keys.join(", "));
    }
    println!("auto-optimize  {} ({:?}, {:?})", recommend::hardware_line(hw), proposal.family, proposal.tier);
    for c in &changes {
        println!("auto-optimize    {} : {} -> {}", c.line.key, c.from, c.line.value);
    }
    for a in &proposal.advice {
        println!("auto-optimize    note: {}", a.text());
    }
    let written = std::fs::create_dir_all(dir).and_then(|()| {
        if changes.is_empty() { Ok(0) } else { recommend::apply_to_files(settings, &changes) }
    });
    match written {
        Ok(n) => {
            println!("auto-optimize  {n} setting(s) set for this PC; it does not run again on this card (F10 to change them)");
            let text = format!(
                "{card}\nversion {VERSION}\n; Chocolate auto-optimize ran for the card above. Delete this file to run it again,\n\
                 ; or put `off` on the first line to never run it.\n"
            );
            if let Err(e) = std::fs::write(&marker, text) {
                println!("auto-optimize  could not write {}: {e} (it runs again next start)", marker.display());
            }
        }
        Err(e) => println!("auto-optimize  could not write {}: {e}; settings left as they were", settings.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_once_per_card_and_can_be_turned_off() {
        let card = card_key(" NVIDIA GeForce RTX 3060 ", 8192);
        assert_eq!(card, "NVIDIA GeForce RTX 3060 8192 MB");
        assert_eq!(plan(None, &card), Plan::Run);
        assert_eq!(plan(Some("NVIDIA GeForce RTX 3060 8192 MB\nversion 2\n; note\n"), &card), Plan::Done);
        assert_eq!(plan(Some("NVIDIA GeForce RTX 3060 8192 MB\r\nversion 2\r\n"), &card), Plan::Done);
        // Done by the first version: only what was added since, once.
        assert_eq!(plan(Some("NVIDIA GeForce RTX 3060 8192 MB\n; note\n"), &card), Plan::Upgrade(vec!["frame_rate"]));
        assert_eq!(plan(Some("NVIDIA GeForce RTX 3060 8192 MB\nversion 9\n"), &card), Plan::Done);
        assert_eq!(plan(Some("NVIDIA GeForce RTX 4070 12282 MB\n"), &card), Plan::Run);
        assert_eq!(plan(Some(" OFF \n"), &card), Plan::Off);
        assert_eq!(plan(Some(""), &card), Plan::Run);
    }

    #[test]
    fn the_variable_turns_it_off() {
        for off in ["0", "off", " OFF ", "false", "no"] {
            assert!(switched_off(Some(off)), "{off:?}");
        }
        for on in [None, Some("1"), Some("on"), Some("")] {
            assert!(!switched_off(on), "{on:?}");
        }
    }
}
