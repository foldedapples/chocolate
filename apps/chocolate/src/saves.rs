//! Game saves the player brings in and keeps: an `import-save` folder in
//! the game's profile folder (`<data>\<title id>\`), where a save is put
//! while the game is closed and taken in at the next start, and
//! `save-backups`, where the saves it replaced are kept.
//!
//! A save is the profile's `saves` folder and its `storage` folder
//! together, as Chocolate, LarpCity, Darner and VIctory keep them. The
//! import takes the first folder in `import-save` (or up to two folders
//! down: a `data\7952987A\` copied whole) that holds a `saves` folder.
//! Before anything moves, the profile's own `saves` and `storage` are moved
//! to `save-backups\<date and time>\`; the import's folders are then moved
//! in whole, never merged, so no two versions of a save slot meet. A
//! failed move puts the backup back. Moves within one folder tree are
//! renames: nothing is copied, nothing is lost halfway.
//!
//! `chocolate.exe saves` shows the folders, and `--backup` copies the
//! current save into `save-backups` without changing it.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

pub const IMPORT: &str = "import-save";
pub const BACKUPS: &str = "save-backups";
/// What a save is: these two folders of the profile.
const PARTS: [&str; 2] = ["saves", "storage"];

const README: &str = "Put a game save here while the game is closed, and Chocolate takes it in at the next start.

A save is two folders, `saves` and `storage`, as Chocolate, LarpCity, Darner and VIctory keep them
(in their data\\7952987A\\ folder). Copy both here, or the folder that holds them. Saves from an
Xbox console or other PC ports are not in this form and cannot be used.

Before taking it in, Chocolate moves your current save to save-backups\\<date and time>\\.
To go back to one of those, copy its saves and storage folders here again.
";

/// The folder in `import` that holds a save: `import` itself, or a folder
/// up to two levels down, the first in name order. `None` if there is none.
pub fn find_save(import: &Path) -> Option<PathBuf> {
    fn holds_save(dir: &Path) -> bool {
        dir.join("saves").is_dir()
    }
    fn subdirs(dir: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        out.sort();
        out
    }
    if holds_save(import) {
        return Some(import.to_owned());
    }
    for one in subdirs(import) {
        if holds_save(&one) {
            return Some(one);
        }
        if let Some(two) = subdirs(&one).into_iter().find(|d| holds_save(d)) {
            return Some(two);
        }
    }
    None
}

/// Now as `2026-12-11_14-05-09` (UTC).
pub fn stamp(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}_{:02}-{:02}-{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// A new folder in `backups` named by `stamp` (`-2`, `-3`... if taken).
fn new_backup(backups: &Path, stamp: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(backups).with_context(|| format!("creating {}", backups.display()))?;
    for n in 1.. {
        let dir = if n == 1 { backups.join(stamp) } else { backups.join(format!("{stamp}-{n}")) };
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("creating {}", dir.display())),
        }
    }
    unreachable!()
}

/// What the import did.
#[derive(Debug, PartialEq, Eq)]
pub enum Imported {
    /// Nothing to take in.
    Nothing,
    /// Taken in from this folder; the old save is in the backup (if there
    /// was one); whether the import had a `storage` folder.
    Done { from: PathBuf, backup: PathBuf, with_storage: bool },
}

/// Takes in the save put in `profile\import-save`, if there is one,
/// moving the profile's own to a new backup first. Makes the import folder
/// (with its read-me) if there is none.
pub fn import(profile: &Path, now: SystemTime) -> Result<Imported> {
    let import = profile.join(IMPORT);
    if !import.is_dir() {
        std::fs::create_dir_all(&import).with_context(|| format!("creating {}", import.display()))?;
    }
    let readme = import.join("README.txt");
    if !readme.exists() {
        let _ = std::fs::write(&readme, README.replace('\n', "\r\n"));
    }
    let Some(from) = find_save(&import) else { return Ok(Imported::Nothing) };
    let backup = new_backup(&profile.join(BACKUPS), &stamp(now))?;
    // The profile's own save to the backup.
    let mut moved_out = Vec::new();
    for part in PARTS {
        let own = profile.join(part);
        if own.exists() {
            if let Err(e) = std::fs::rename(&own, backup.join(part)) {
                put_back(profile, &backup, &moved_out);
                return Err(e).with_context(|| format!("moving {} to {}", own.display(), backup.display()));
            }
            moved_out.push(part);
        }
    }
    // The import's in.
    let mut moved_in = Vec::new();
    for part in PARTS {
        let theirs = from.join(part);
        if theirs.is_dir() {
            if let Err(e) = std::fs::rename(&theirs, profile.join(part)) {
                // Undo: theirs back where they were, ours back in place.
                for done in &moved_in {
                    let _ = std::fs::rename(profile.join(done), from.join(done));
                }
                put_back(profile, &backup, &moved_out);
                return Err(e).with_context(|| format!("moving {} into {}", theirs.display(), profile.display()));
            }
            moved_in.push(part);
        }
    }
    let _ = std::fs::write(
        backup.join("README.txt"),
        format!(
            "Your save before Chocolate took in the one from {} ({} UTC).\r\nTo use this one again, copy its saves and storage folders into {}.\r\n",
            from.display(),
            stamp(now),
            import.display()
        ),
    );
    // The import's folders, now empty, go; anything else in them stays.
    let mut dir = from.clone();
    while dir != import && std::fs::remove_dir(&dir).is_ok() {
        if !dir.pop() {
            break;
        }
    }
    Ok(Imported::Done { from, backup, with_storage: moved_in.contains(&"storage") })
}

/// The parts moved to `backup` back into `profile`.
fn put_back(profile: &Path, backup: &Path, parts: &[&str]) {
    for part in parts {
        let _ = std::fs::rename(backup.join(part), profile.join(part));
    }
}

/// [`import`] at the start of a run, saying what it did.
pub fn import_at_start(profile: &Path) {
    match import(profile, SystemTime::now()) {
        Ok(Imported::Nothing) => {}
        Ok(Imported::Done { from, backup, with_storage }) => {
            println!("save import    took in the save from {}", from.display());
            println!("save import    your previous save is in {}", backup.display());
            if !with_storage {
                println!("save import    note: it had no storage folder; the game starts that part fresh");
            }
        }
        Err(e) => println!("save import    not done, your save is unchanged: {e:#}"),
    }
}

/// Copies `from` into `to` (made), folders and files.
fn copy_dir(from: &Path, to: &Path) -> Result<u64> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let mut bytes = 0;
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            bytes += copy_dir(&src, &dst)?;
        } else {
            bytes += std::fs::copy(&src, &dst).with_context(|| format!("copying {}", src.display()))?;
        }
    }
    Ok(bytes)
}

/// Copies the profile's save into a new backup; the backup's folder.
pub fn backup(profile: &Path, now: SystemTime) -> Result<PathBuf> {
    if !PARTS.iter().any(|p| profile.join(p).is_dir()) {
        bail!("there is no save in {} yet", profile.display());
    }
    let dir = new_backup(&profile.join(BACKUPS), &stamp(now))?;
    for part in PARTS {
        let own = profile.join(part);
        if own.is_dir() {
            copy_dir(&own, &dir.join(part))?;
        }
    }
    Ok(dir)
}

/// The game profiles under the data folder: folders named by a title id
/// (eight hex digits).
fn profiles(data: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(data)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.len() == 8 && name.bytes().all(|b| b.is_ascii_hexdigit()) && e.path().is_dir()
        })
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// `chocolate.exe saves [--backup]`.
pub fn command(backup_now: bool) -> Result<()> {
    let cfg = larp_core::config::Config::load()?;
    let found = profiles(&cfg.data_dir);
    if found.is_empty() {
        println!("No game profile in {} yet: start the game once.", cfg.data_dir.display());
        return Ok(());
    }
    for profile in found {
        println!("profile   {}", profile.display());
        println!("  save      {}", profile.join("saves").display());
        println!("  import    {}  (put a save here while the game is closed)", profile.join(IMPORT).display());
        let backups = profile.join(BACKUPS);
        let mut list: Vec<String> = std::fs::read_dir(&backups)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        list.sort();
        println!("  backups   {} ({})", backups.display(), list.len());
        for name in list.iter().rev().take(5) {
            println!("              {name}");
        }
        if backup_now {
            match backup(&profile, SystemTime::now()) {
                Ok(dir) => println!("  backed up to {}", dir.display()),
                Err(e) => println!("  no backup: {e:#}"),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chocolate-saves-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn stamps_are_dates() {
        assert_eq!(stamp(UNIX_EPOCH), "1970-01-01_00-00-00");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_secs(1_781_179_509)), "2026-06-11_12-05-09");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29_00-00-00");
    }

    #[test]
    fn a_save_is_found_up_to_two_folders_down() {
        let d = folder("find");
        assert_eq!(find_save(&d), None);
        std::fs::create_dir_all(d.join("data/7952987A/saves")).unwrap();
        assert_eq!(find_save(&d), Some(d.join("data/7952987A")));
        std::fs::create_dir_all(d.join("a-save/saves")).unwrap();
        assert_eq!(find_save(&d), Some(d.join("a-save")), "the first in name order");
        std::fs::create_dir_all(d.join("saves")).unwrap();
        assert_eq!(find_save(&d), Some(d.clone()));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn import_swaps_whole_folders_and_keeps_the_old_save() {
        let p = folder("import");
        write(&p.join("saves/slot/v1/0"), "mine");
        write(&p.join("storage/profile"), "my settings");
        write(&p.join("settings.ini"), "kept");
        // Nothing to import: the folder and its read-me are made.
        assert_eq!(import(&p, UNIX_EPOCH).unwrap(), Imported::Nothing);
        assert!(p.join(IMPORT).join("README.txt").is_file());
        // A copied data\7952987A\ folder.
        write(&p.join(IMPORT).join("7952987A/saves/slot/v3/0"), "theirs");
        write(&p.join(IMPORT).join("7952987A/storage/profile"), "their settings");
        let done = import(&p, UNIX_EPOCH).unwrap();
        let backup = p.join(BACKUPS).join("1970-01-01_00-00-00");
        assert_eq!(done, Imported::Done { from: p.join(IMPORT).join("7952987A"), backup: backup.clone(), with_storage: true });
        assert_eq!(read(&p.join("saves/slot/v3/0")), "theirs");
        assert!(!p.join("saves/slot/v1").exists(), "never merged");
        assert_eq!(read(&p.join("storage/profile")), "their settings");
        assert_eq!(read(&backup.join("saves/slot/v1/0")), "mine");
        assert_eq!(read(&backup.join("storage/profile")), "my settings");
        assert_eq!(read(&p.join("settings.ini")), "kept");
        assert!(!p.join(IMPORT).join("7952987A").exists(), "its empty folders go");
        assert!(p.join(IMPORT).join("README.txt").is_file());
        // Taken in once: the next start finds nothing.
        assert_eq!(import(&p, UNIX_EPOCH).unwrap(), Imported::Nothing);
        // A second import in the same second gets its own backup.
        write(&p.join(IMPORT).join("saves/slot/v1/0"), "again");
        let Imported::Done { backup: second, with_storage, .. } = import(&p, UNIX_EPOCH).unwrap() else { panic!() };
        assert_eq!(second, p.join(BACKUPS).join("1970-01-01_00-00-00-2"));
        assert!(!with_storage);
        assert_eq!(read(&second.join("saves/slot/v3/0")), "theirs");
        assert!(!p.join("storage").exists(), "the import had none");
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn backup_copies_and_changes_nothing() {
        let p = folder("backup");
        assert!(backup(&p, UNIX_EPOCH).is_err(), "no save yet");
        write(&p.join("saves/slot/v1/0"), "mine");
        let dir = backup(&p, UNIX_EPOCH).unwrap();
        assert_eq!(read(&dir.join("saves/slot/v1/0")), "mine");
        assert_eq!(read(&p.join("saves/slot/v1/0")), "mine");
        assert_eq!(profiles(p.parent().unwrap()).iter().filter(|x| **x == p).count(), 0, "not a title id");
        std::fs::remove_dir_all(p).unwrap();
    }
}
