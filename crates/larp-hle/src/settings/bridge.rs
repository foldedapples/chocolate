//! The layer's options for another menu (Chocolate Menu,
//! `crate::trainer`): read one by its key in the settings file, and step
//! it through its values as the F10 menu sets them (saved to the file, and
//! given to the title or the layer at once or at the next start).

use larp_game::settings::When;

use super::{Pick, state};

/// An option as another menu shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerOption {
    pub label: String,
    /// The file's value, or the environment's.
    pub value: String,
    /// A variable of the environment fixes it: not changed from a menu.
    pub fixed: bool,
    /// When a change takes effect, in a few words.
    pub when: String,
}

/// The option `key` of the settings file; `None` before the file is read
/// or for a key it does not have.
pub fn option(key: &str) -> Option<LayerOption> {
    let guard = state();
    let s = guard.as_ref()?;
    let o = s.opts.iter().find(|o| o.def.key == key)?;
    let when = match o.when(s.live) {
        When::Now => "Takes effect at once.".to_owned(),
        When::Reset => "Takes effect at once (the game resets its frame).".to_owned(),
        When::Start(_) => "Takes effect at the next start.".to_owned(),
    };
    Some(match &o.env {
        Some((text, _)) => LayerOption {
            label: o.def.label.to_owned(),
            value: text.clone(),
            fixed: true,
            when: format!("Fixed by {} in the environment.", o.def.env.unwrap_or_default()),
        },
        None => LayerOption { label: o.def.label.to_owned(), value: o.text(o.wanted), fixed: false, when },
    })
}

/// Steps option `key` by `by` through its values (the default first) and
/// sets it; what was done, for the menu's note line. `Err` says why
/// nothing was changed: no such option in this run, or one a variable of
/// the environment fixes.
pub fn step_option(key: &str, by: i32) -> Result<String, String> {
    let mut guard = state();
    let not_there = || "Not there in this run.".to_owned();
    let s = guard.as_mut().ok_or_else(not_there)?;
    let o = s
        .opts
        .iter()
        .position(|o| o.def.key == key)
        .ok_or_else(not_there)?;
    if let Some(var) = s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
        return Err(format!(
            "Fixed by {var} in the environment: not changed here."
        ));
    }
    let n = s.opts[o].def.choices.len() as i64 + 1;
    let index = s.opts[o].wanted.map_or(0, |i| i as i64 + 1);
    let to = (index + i64::from(by)).rem_euclid(n);
    let pick: Pick = (to as usize).checked_sub(1);
    super::menu::change(s, o, pick);
    let opt = &s.opts[o];
    Ok(format!(
        "{}: {}, saved to the settings file.",
        opt.def.label,
        opt.text(opt.wanted)
    ))
}
