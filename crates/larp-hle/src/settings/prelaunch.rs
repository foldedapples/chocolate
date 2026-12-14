//! What the window before the game (`chocolate.exe run`, the `prelaunch`
//! module of `apps/chocolate`) shows and changes: options of the title's
//! settings file that the start reads, and start options of the menu's own
//! file beside it (the console, Chocolate Menu, the window itself). Read
//! and written by this module's parsers and writers, as the F10 menu and
//! `chocolate.exe recommend --apply` write them: the settings file's other
//! lines and comments kept, each file written to a new file and put in
//! place of the old one, and a value checked against the option's own
//! before it is taken. Only what was changed is written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use larp_game::settings::{SETTINGS, Setting};

use super::{Pick, Session, file};

/// The options of the settings file the window offers, in its order.
pub const OPTIONS: &[&str] = &[
    "frame_rate",
    "upscaler",
    "upscaler_mode",
    "frame_generation",
];

/// The menu's file: the console for the next start (`series-x`,
/// `series-s`; not kept, chosen by the card), as F10 keeps it.
pub const CONSOLE: &str = "console";
/// The menu's file: whether the window shows before the game (`1`, `0`;
/// not kept, on).
pub const PRELAUNCH: &str = "prelaunch";
/// Whether the window shows before the game where `prelaunch` is not kept:
/// on, but off under Wine/Proton, where it was never run and a pad is often
/// the only input (a Steam Deck in Game Mode); `prelaunch = 1` or
/// `--prelaunch` shows it there.
pub fn shown_by_default() -> bool {
    !larp_gpu::hwinfo::on_wine()
}

/// The menu's file keys the window offers (with `crate::trainer::SETTING`).
const MENU_KEYS: [&str; 3] = [CONSOLE, crate::trainer::SETTING, PRELAUNCH];

/// The values a key of the menu's file takes here.
fn menu_values_of(key: &str) -> Option<&'static [&'static str]> {
    match key {
        CONSOLE => Some(&["series-x", "series-s"]),
        k if k == crate::trainer::SETTING || k == PRELAUNCH => Some(&["1", "0"]),
        _ => None,
    }
}

/// The option of the settings file with this key, if the window offers it.
pub fn setting(key: &str) -> Option<&'static Setting> {
    OPTIONS
        .contains(&key)
        .then(|| SETTINGS.iter().find(|s| s.key == key))
        .flatten()
}

/// An option's values as the file writes them, `default` first: the
/// window's index of a value is its place here.
pub fn values(key: &str) -> Vec<&'static str> {
    let mut out = vec!["default"];
    if let Some(s) = setting(key) {
        out.extend(s.choices.iter().map(|c| c.text));
    }
    out
}

/// The window's choices, as read from the files and as changed since.
#[derive(Debug, Clone)]
pub struct Choices {
    settings: PathBuf,
    picks: BTreeMap<&'static str, Pick>,
    saved_picks: BTreeMap<&'static str, Pick>,
    /// A value the settings file has for an option that is none of the
    /// option's: kept in the file unless the option is changed here.
    unread: BTreeMap<&'static str, String>,
    /// The variable that fixes an option, and its value.
    fixed: BTreeMap<&'static str, (&'static str, String)>,
    menu: BTreeMap<&'static str, Option<String>>,
    saved_menu: BTreeMap<&'static str, Option<String>>,
    /// Why the settings file is not read (it is there, and could not be).
    unreadable: Option<String>,
    /// Why the menu's file is not read (it is there, and could not be).
    menu_unreadable: Option<String>,
}

impl Choices {
    /// The choices in the settings file at `settings` and the menu's file
    /// beside it.
    pub fn read(settings: &Path) -> Choices {
        Choices::read_from(settings, super::env)
    }

    /// As [`Choices::read`], the variables that fix options read by `env`
    /// (a test gives its own, so as not to read the process's).
    pub fn read_from(settings: &Path, env: impl Fn(&Setting) -> Option<(String, f64)>) -> Choices {
        let (text, unreadable) = match super::read_text(settings) {
            Ok(text) => (text, None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), None),
            Err(e) => (String::new(), Some(e.to_string())),
        };
        let parsed = file::File::parse(&text);
        let mut picks = BTreeMap::new();
        let mut unread = BTreeMap::new();
        let mut fixed = BTreeMap::new();
        for key in OPTIONS {
            let Some(def) = setting(key) else { continue };
            picks.insert(def.key, None);
            if let (Some(var), Some((text, _))) = (def.env, env(def)) {
                fixed.insert(def.key, (var, text));
            }
        }
        // The last line of a key counts, as the start reads it.
        for e in parsed.entries() {
            let Some(def) = setting(e.key) else { continue };
            match super::parse(def, e.value) {
                Some(pick) => {
                    picks.insert(def.key, pick);
                    unread.remove(def.key);
                }
                None => {
                    picks.insert(def.key, None);
                    unread.insert(def.key, e.value.to_owned());
                }
            }
        }
        let (kept, menu_unreadable) = match super::menu_values_for_writing(settings) {
            Ok(kept) => (kept, None),
            Err(e) => (BTreeMap::new(), Some(e.to_string())),
        };
        let menu: BTreeMap<&'static str, Option<String>> = MENU_KEYS
            .iter()
            .map(|&k| (k, kept.get(k).cloned()))
            .collect();
        Choices {
            settings: settings.to_owned(),
            saved_picks: picks.clone(),
            picks,
            unread,
            fixed,
            saved_menu: menu.clone(),
            menu,
            unreadable,
            menu_unreadable,
        }
    }

    /// The settings file these are read from and written to.
    pub fn settings_file(&self) -> &Path {
        &self.settings
    }

    /// Why the settings file cannot be read (and so is not written).
    pub fn unreadable(&self) -> Option<&str> {
        self.unreadable.as_deref()
    }

    /// Why the menu's file cannot be read (and so is not written).
    pub fn menu_unreadable(&self) -> Option<&str> {
        self.menu_unreadable.as_deref()
    }

    /// Where the option `key` stands in [`values`]: 0 for `default`.
    pub fn index(&self, key: &str) -> usize {
        super::menu::index(self.picks.get(key).copied().flatten())
    }

    /// The option's value as the file writes it.
    pub fn text(&self, key: &str) -> &'static str {
        values(key)
            .get(self.index(key))
            .copied()
            .unwrap_or("default")
    }

    /// What the settings file has for the option that is none of its values.
    pub fn unread(&self, key: &str) -> Option<&str> {
        self.unread.get(key).map(String::as_str)
    }

    /// The variable that fixes the option for this start, and its value.
    pub fn fixed(&self, key: &str) -> Option<(&'static str, &str)> {
        self.fixed.get(key).map(|(var, text)| (*var, text.as_str()))
    }

    /// The option set to its value at `index` of [`values`].
    pub fn set_index(&mut self, key: &str, index: usize) -> Result<(), String> {
        let Some(def) = setting(key) else {
            return Err(format!("{key} is not offered here"));
        };
        if index > def.choices.len() {
            return Err(format!("{key} has no value {index}"));
        }
        if let Some((var, _)) = self.fixed(key) {
            return Err(format!("{key} is fixed by {var}"));
        }
        self.picks.insert(def.key, super::menu::pick(index));
        Ok(())
    }

    /// The option set to `value`, one of its values (any case) or
    /// `default`: what the settings file takes, and nothing else.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let Some(def) = setting(key) else {
            return Err(format!("{key} is not offered here"));
        };
        let pick = super::parse(def, value.trim())
            .ok_or_else(|| format!("`{value}` is not a value of {key} ({})", file::values(def)))?;
        self.set_index(key, super::menu::index(pick))
    }

    /// A value of the menu's file: `None` when not kept.
    pub fn menu(&self, key: &str) -> Option<&str> {
        self.menu.get(key).and_then(|v| v.as_deref())
    }

    /// A value of the menu's file set (`None`: not kept, its default), if
    /// it is one the key takes.
    pub fn set_menu(&mut self, key: &str, value: Option<&str>) -> Result<(), String> {
        let Some(allowed) = menu_values_of(key) else {
            return Err(format!("{key} is not offered here"));
        };
        let Some(&key) = MENU_KEYS.iter().find(|k| **k == key) else {
            return Err(format!("{key} is not offered here"));
        };
        if let Some(v) = value
            && !allowed.contains(&v)
        {
            return Err(format!(
                "`{v}` is not a value of {key} ({})",
                allowed.join(", ")
            ));
        }
        self.menu.insert(key, value.map(str::to_owned));
        Ok(())
    }

    /// Every choice back at its default: the options at `default`, the
    /// console chosen by the card, Chocolate Menu and the window on.
    /// Options a variable fixes stay as they are.
    pub fn restore_defaults(&mut self) {
        let free: Vec<&'static str> = self
            .picks
            .keys()
            .copied()
            .filter(|k| !self.fixed.contains_key(k))
            .collect();
        for key in free {
            self.picks.insert(key, None);
        }
        for v in self.menu.values_mut() {
            *v = None;
        }
    }

    /// Whether anything differs from the files.
    pub fn changed(&self) -> bool {
        self.picks != self.saved_picks || self.menu != self.saved_menu
    }

    /// Writes what changed: the settings file's lines of the changed
    /// options (its other lines kept; the defaults' text when there is no
    /// file yet), and the menu's file with its other keys kept. Each is
    /// written to a new file put in place of the old one.
    pub fn save(&mut self) -> Result<(), String> {
        let picks: Vec<(&'static str, Pick)> = self
            .picks
            .iter()
            .filter(|(k, p)| self.saved_picks.get(*k) != Some(*p))
            .map(|(k, p)| (*k, *p))
            .collect();
        if !picks.is_empty() {
            if let Some(why) = &self.unreadable {
                return Err(format!(
                    "{} could not be read ({why}), so it is not written",
                    self.settings.display()
                ));
            }
            if let Some(dir) = self.settings.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("{} not made ({e})", dir.display()))?;
            }
            let text = super::text_for_writing(&self.settings)
                .map_err(|e| format!("{} not read ({e})", self.settings.display()))?;
            let mut file = file::File::parse(&text);
            for (key, pick) in &picks {
                let def = setting(key).expect("an offered option");
                let value = pick.map_or("default", |i| def.choices[i].text);
                file.set(def.key, value, def.page);
            }
            super::save(&self.settings, &file.text())
                .map_err(|e| format!("{} not written ({e})", self.settings.display()))?;
            for (key, _) in &picks {
                self.unread.remove(key);
            }
            self.saved_picks = self.picks.clone();
        }
        if self.menu != self.saved_menu {
            if let Some(dir) = self.settings.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("{} not made ({e})", dir.display()))?;
            }
            // Its other keys are kept: a file that is there and cannot be
            // read is not written, rather than written from nothing.
            let mut kept = super::menu_values_for_writing(&self.settings).map_err(|e| {
                format!(
                    "{} could not be read ({e}), so it is not written",
                    super::menu_path(&self.settings).display()
                )
            })?;
            for (key, value) in &self.menu {
                if self.saved_menu.get(key) == Some(value) {
                    continue;
                }
                match value {
                    Some(v) => kept.insert((*key).to_owned(), v.clone()),
                    None => kept.remove(*key),
                };
            }
            super::save_menu_values(&self.settings, &kept).map_err(|e| {
                format!(
                    "{} not written ({e})",
                    super::menu_path(&self.settings).display()
                )
            })?;
            self.saved_menu = self.menu.clone();
        }
        Ok(())
    }

    /// What changed, for this start only: the files stay as they are, and
    /// the start reads these over them (`super::load`, `super::menu_value`).
    pub fn use_for_this_session(&self) {
        *super::session() = Some(self.for_this_session());
    }

    /// What [`Choices::use_for_this_session`] keeps: what changed.
    fn for_this_session(&self) -> Session {
        let picks = self
            .picks
            .iter()
            .filter(|(k, p)| self.saved_picks.get(*k) != Some(*p))
            .map(|(k, p)| (*k, *p))
            .collect();
        let menu = self
            .menu
            .iter()
            .filter(|(k, v)| self.saved_menu.get(*k) != Some(*v))
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        Session { picks, menu }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own.
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-prelaunch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const SETTINGS_TEXT: &str = "; my own notes, kept\n[picture]\n; the cap\nframe_rate = 60 ; mine\nupscaler = default\nfuture_option = 7\n\n[layer]\npipeline_cache_dir = default\n";

    #[test]
    fn changes_are_saved_and_read_back_and_the_rest_of_each_file_is_kept() {
        let d = folder("round-trip");
        let settings = d.join("settings.ini");
        std::fs::write(&settings, SETTINGS_TEXT).unwrap();
        std::fs::write(
            d.join("menu_style.ini"),
            "style = new\nconsole = series-x\n",
        )
        .unwrap();
        let mut c = Choices::read_from(&settings, |_| None);
        assert_eq!(c.text("frame_rate"), "60");
        assert_eq!(c.index("upscaler"), 0);
        assert_eq!(c.menu(CONSOLE), Some("series-x"));
        assert_eq!(c.menu(crate::trainer::SETTING), None);
        assert!(!c.changed());

        c.set("frame_rate", "120").unwrap();
        c.set("upscaler", "FSR").unwrap();
        c.set_index("frame_generation", 2).unwrap();
        c.set_menu(CONSOLE, Some("series-s")).unwrap();
        c.set_menu(crate::trainer::SETTING, Some("0")).unwrap();
        assert!(c.changed());
        c.save().unwrap();
        assert!(!c.changed());

        let again = Choices::read_from(&settings, |_| None);
        assert_eq!(
            (
                again.text("frame_rate"),
                again.text("upscaler"),
                again.text("frame_generation"),
                again.text("upscaler_mode")
            ),
            ("120", "fsr", "2x", "default")
        );
        assert_eq!(again.menu(CONSOLE), Some("series-s"));
        assert_eq!(again.menu(crate::trainer::SETTING), Some("0"));
        assert_eq!(
            super::super::start_switch(&settings, crate::trainer::SETTING),
            Some(false)
        );
        let text = std::fs::read_to_string(&settings).unwrap();
        // The comments, the unknown key and the other sections are kept;
        // a changed line keeps its own comment.
        for line in [
            "; my own notes, kept",
            "; the cap",
            "frame_rate = 120 ; mine",
            "future_option = 7",
            "[layer]",
            "pipeline_cache_dir = default",
            "upscaler = fsr",
        ] {
            assert!(text.lines().any(|l| l == line), "{line:?} in {text}");
        }
        assert!(text.contains("frame_generation = 2x"), "{text}");
        let menu = std::fs::read_to_string(d.join("menu_style.ini")).unwrap();
        assert!(menu.lines().any(|l| l == "style = new"), "{menu}");
        // Nothing left over from the writes.
        assert!(!d.join("settings.ini.new").exists() && !d.join("menu_style.ini.new").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_values_are_refused_and_a_bad_line_is_kept_unless_changed() {
        let d = folder("bad-values");
        let settings = d.join("settings.ini");
        std::fs::write(&settings, "frame_rate = 75\nupscaler = default\n").unwrap();
        let mut c = Choices::read_from(&settings, |_| None);
        assert_eq!(c.unread("frame_rate"), Some("75"));
        assert_eq!(c.index("frame_rate"), 0);
        assert!(c.set("frame_rate", "75").is_err());
        assert!(c.set("upscaler", "magic").is_err());
        assert!(c.set("resolution", "1080p").is_err(), "not offered here");
        assert!(c.set_index("upscaler", 99).is_err());
        assert!(c.set_menu(CONSOLE, Some("series-z")).is_err());
        assert!(c.set_menu(crate::trainer::SETTING, Some("maybe")).is_err());
        assert!(
            c.set_menu("style", Some("new")).is_err(),
            "not offered here"
        );
        assert!(!c.changed(), "nothing refused was taken");
        // Another option changed: the line the start ignores stays as it was.
        c.set("upscaler", "dlss").unwrap();
        c.save().unwrap();
        let text = std::fs::read_to_string(&settings).unwrap();
        assert!(text.lines().any(|l| l == "frame_rate = 75"), "{text}");
        assert!(text.lines().any(|l| l == "upscaler = dlss"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// An option a variable fixes for this start is shown as fixed, and
    /// neither a change nor Restore defaults touches it.
    #[test]
    fn an_option_a_variable_fixes_is_left_alone() {
        let d = folder("fixed");
        let settings = d.join("settings.ini");
        std::fs::write(
            &settings,
            "frame_rate = 60
upscaler = dlss
",
        )
        .unwrap();
        let mut c = Choices::read_from(&settings, |def| {
            (def.key == "frame_rate").then(|| ("120".to_owned(), 120.0))
        });
        assert_eq!(c.fixed("frame_rate"), Some(("LARP_FRAME_RATE", "120")));
        assert_eq!(c.fixed("upscaler"), None);
        assert!(c.set("frame_rate", "30").is_err());
        c.restore_defaults();
        assert_eq!(
            (c.text("frame_rate"), c.text("upscaler")),
            ("60", "default")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_install_is_written_from_the_defaults_and_defaults_are_restored() {
        let d = folder("fresh");
        let settings = d.join("profile").join("settings.ini");
        let mut c = Choices::read_from(&settings, |_| None);
        assert!(OPTIONS.iter().all(|k| c.index(k) == 0));
        c.set("upscaler_mode", "quality").unwrap();
        c.set_menu(PRELAUNCH, Some("0")).unwrap();
        c.save().unwrap();
        let text = std::fs::read_to_string(&settings).unwrap();
        assert!(text.contains("upscaler_mode = quality"));
        // The rest is the file the start would have written.
        assert!(text.contains("[layer]") && text.contains("keep_graphics_pipelines = default"));
        let mut c = Choices::read_from(&settings, |_| None);
        assert_eq!(c.menu(PRELAUNCH), Some("0"));
        c.restore_defaults();
        assert!(c.changed());
        c.save().unwrap();
        let c = Choices::read_from(&settings, |_| None);
        assert_eq!(
            (c.text("upscaler_mode"), c.menu(PRELAUNCH)),
            ("default", None)
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// For this start only: the start reads the window's choices over the
    /// files, which are not written. The session is given to the readers,
    /// not set in the process: tests that read the menu's file in parallel
    /// (`start_switch`, `menu_value`) never see it.
    #[test]
    fn choices_for_this_session_are_read_over_the_files_and_not_written() {
        let d = folder("session");
        let settings = d.join("settings.ini");
        std::fs::write(&settings, "frame_rate = 60\n").unwrap();
        std::fs::write(d.join("menu_style.ini"), "console = series-x\n").unwrap();
        let mut c = Choices::read_from(&settings, |_| None);
        c.set("frame_rate", "30").unwrap();
        c.set_menu(CONSOLE, None).unwrap();
        c.set_menu(crate::trainer::SETTING, Some("0")).unwrap();
        let session = c.for_this_session();
        let seen = (
            session.pick("frame_rate"),
            session.pick("upscaler"),
            super::super::menu_value_in(session.menu(CONSOLE), &settings, CONSOLE),
            super::super::start_switch_in(
                session.menu(crate::trainer::SETTING),
                &settings,
                crate::trainer::SETTING,
            ),
            super::super::menu_value_in(session.menu("style"), &settings, "style"),
            // Without a choice for this start, the file's value.
            super::super::menu_value_in(None, &settings, CONSOLE),
        );
        let frame_rate = setting("frame_rate")
            .unwrap()
            .choices
            .iter()
            .position(|c| c.text == "30");
        assert_eq!(
            seen,
            (
                Some(frame_rate),
                None,
                None,
                Some(false),
                None,
                Some("series-x".to_owned())
            )
        );
        assert_eq!(
            std::fs::read_to_string(&settings).unwrap(),
            "frame_rate = 60\n"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("menu_style.ini")).unwrap(),
            "console = series-x\n"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A menu file that is there but cannot be read (here a folder of that
    /// name) is not written over from nothing: its other keys would go.
    #[test]
    fn a_menu_file_that_cannot_be_read_is_not_written() {
        let d = folder("menu-unreadable");
        let settings = d.join("settings.ini");
        std::fs::write(&settings, "frame_rate = 60\n").unwrap();
        std::fs::create_dir_all(d.join("menu_style.ini").join("kept")).unwrap();
        let mut c = Choices::read_from(&settings, |_| None);
        assert!(c.menu_unreadable().is_some());
        c.set_menu(PRELAUNCH, Some("0")).unwrap();
        let saved = c.save();
        let still = d.join("menu_style.ini").join("kept").is_dir();
        // Refused before anything is written: no new file with only the
        // window's keys was made to be put in its place.
        let started = d.join("menu_style.ini.new").exists();
        let _ = std::fs::remove_dir_all(&d);
        assert!(saved.is_err(), "{saved:?}");
        assert!(still);
        assert!(!started);
    }
}
