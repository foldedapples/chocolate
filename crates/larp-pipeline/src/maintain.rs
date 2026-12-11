//! Looking after the cache folder from outside a run (`chocolate cache`):
//! what is in it, whether its entries are whole, and putting parts of it
//! aside so the next start rebuilds them.
//!
//! Nothing here deletes an entry the user did not ask to have deleted:
//! [`set_aside`] renames a part to `<part>.cleared-<seconds>` beside it, and
//! only [`delete_set_aside`] removes folders, and only folders so named.
//! The game must not be running: a running layer holds files open and
//! writes new entries.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// The parts of the cache folder a user may clear, by name: translated
/// shaders, pipeline blobs (and their manifest), converted images, and
/// DirectStorage's converted data.
pub const PARTS: &[&str] = &["shaders", "pipelines", "images", "dstorage"];

/// What a folder holds: files, bytes, and the newest change, as seconds
/// since 1970 (0 when unknown).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Size {
    pub files: u64,
    pub bytes: u64,
    pub newest: u64,
}

/// A folder of the cache and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub path: PathBuf,
    pub size: Size,
}

/// Every file under `dir`, recursively; links are not followed.
pub fn size_of(dir: &Path) -> Size {
    let mut size = Size::default();
    walk(dir, &mut |_, meta| {
        size.files += 1;
        size.bytes += meta.len();
        let changed = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        size.newest = size.newest.max(changed);
    });
    size
}

fn walk(dir: &Path, each: &mut dyn FnMut(&Path, &std::fs::Metadata)) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk(&path, each);
        } else if meta.is_file() {
            each(&path, &meta);
        }
    }
}

/// The folders directly in `root`, each with its size, by name: the cache's
/// parts, and inside `pipelines` each scope folder (one per adapter, driver
/// and capture mode) as `pipelines/<name>`, and its loose files (the
/// manifest) as `pipelines (files)`.
pub fn survey(root: &Path) -> Vec<Part> {
    let mut parts = Vec::new();
    for (name, path) in folders(root) {
        if name == "pipelines" {
            for (scope, scope_path) in folders(&path) {
                parts.push(Part { name: format!("pipelines/{scope}"), size: size_of(&scope_path), path: scope_path });
            }
            let mut top = Size::default();
            if let Ok(entries) = std::fs::read_dir(&path) {
                for meta in entries.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()) {
                    top.files += 1;
                    top.bytes += meta.len();
                }
            }
            if top.files > 0 {
                parts.push(Part { name: "pipelines (files)".to_owned(), path, size: top });
            }
        } else {
            parts.push(Part { name, size: size_of(&path), path });
        }
    }
    parts
}

fn folders(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .collect();
    out.sort();
    out
}

/// What [`validate`] found.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Checked {
    /// Entries whose format checks out.
    pub whole: u64,
    /// Entries that do not: the next start makes them again.
    pub damaged: Vec<PathBuf>,
    /// Half-written temporary files a run that ended early left behind.
    pub leftovers: Vec<PathBuf>,
}

/// The kinds of entry [`validate`] knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A translated shader: a non-empty file starting `VSH1`.
    Shader,
    /// A pipeline blob: [`crate::blob::whole`].
    PipelineBlob,
}

/// Reads every entry under `dir` and checks it as `kind`. Read only.
pub fn validate(dir: &Path, kind: Kind) -> Checked {
    let mut checked = Checked::default();
    walk(dir, &mut |path, _| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with(".tmp-") {
            checked.leftovers.push(path.to_owned());
            return;
        }
        // Entries are named by hex: two digits of folder, the rest of file.
        if name.len() < 16 || !name.bytes().all(|b| b.is_ascii_hexdigit()) {
            return;
        }
        let whole = std::fs::read(path).is_ok_and(|bytes| match kind {
            Kind::Shader => bytes.starts_with(b"VSH1"),
            Kind::PipelineBlob => crate::blob::whole(&bytes).is_some(),
        });
        if whole {
            checked.whole += 1;
        } else {
            checked.damaged.push(path.to_owned());
        }
    });
    checked.damaged.sort();
    checked.leftovers.sort();
    checked
}

/// The kind of the entries in the part `name` of the cache ([`survey`]), if
/// [`validate`] knows it.
pub fn kind_of(name: &str) -> Option<Kind> {
    if name == "shaders" {
        Some(Kind::Shader)
    } else if name.starts_with("pipelines/blobs") {
        Some(Kind::PipelineBlob)
    } else {
        None
    }
}

const ASIDE: &str = ".cleared-";

/// Renames the part `name` of `root` ([`PARTS`]) to
/// `<name>.cleared-<seconds>` beside it, so the next start rebuilds it:
/// where it went, or `None` when there was no such folder. Deletes nothing.
pub fn set_aside(root: &Path, name: &str, now_secs: u64) -> Result<Option<PathBuf>> {
    if !PARTS.contains(&name) {
        bail!("{name} is not a part of the cache ({})", PARTS.join(", "));
    }
    let from = root.join(name);
    if !from.is_dir() {
        return Ok(None);
    }
    let mut to = root.join(format!("{name}{ASIDE}{now_secs}"));
    let mut n = 1;
    while to.exists() {
        to = root.join(format!("{name}{ASIDE}{now_secs}-{n}"));
        n += 1;
    }
    std::fs::rename(&from, &to)
        .with_context(|| format!("moving {} to {} (is the game still running?)", from.display(), to.display()))?;
    Ok(Some(to))
}

/// The folders [`set_aside`] made in `root`.
pub fn set_aside_folders(root: &Path) -> Vec<PathBuf> {
    folders(root)
        .into_iter()
        .filter(|(name, _)| {
            name.split_once(ASIDE).is_some_and(|(part, stamp)| {
                PARTS.contains(&part) && !stamp.is_empty() && stamp.bytes().all(|b| b.is_ascii_digit() || b == b'-')
            })
        })
        .map(|(_, path)| path)
        .collect()
}

/// Deletes the folders [`set_aside`] made in `root`, and nothing else: what
/// was deleted.
pub fn delete_set_aside(root: &Path) -> Result<Vec<PathBuf>> {
    let mut gone = Vec::new();
    for path in set_aside_folders(root) {
        std::fs::remove_dir_all(&path).with_context(|| format!("deleting {}", path.display()))?;
        gone.push(path);
    }
    Ok(gone)
}

/// `bytes` for people: B, KB, MB or GB.
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp(tag: &str) -> Dir {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "larp-maintain-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn put(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn blob_entry(blob: &[u8]) -> Vec<u8> {
        let mut e = crate::blob::header(blob).to_vec();
        e.extend_from_slice(blob);
        e
    }

    /// Seven files: three under shaders (one whole, one torn, one leftover),
    /// two pipeline blobs (one whole, one altered), the manifest, an image.
    fn cache() -> Dir {
        let d = temp("cache");
        let r = &d.0;
        put(&r.join("shaders/ab/cdef0123456789abcdef0123"), b"VSH1 translated");
        put(&r.join("shaders/ab/0123456789abcdef01234567"), b"");
        put(&r.join("shaders/ab/.tmp-77-0"), b"half");
        let blobs = r.join("pipelines/blobs-windows-v1-aa-0000000000000001-plain");
        put(&blobs.join("12/3456789abcdef0123456789abcde"), &blob_entry(b"state"));
        let mut bad = blob_entry(b"state two");
        bad[20] ^= 1;
        put(&blobs.join("12/0000000000000000000000000000"), &bad);
        put(&r.join("pipelines/manifest.bin"), b"m");
        put(&r.join("images/x.dds"), &[0u8; 2048]);
        d
    }

    #[test]
    fn the_survey_names_each_part_and_each_pipeline_scope() {
        let d = cache();
        let parts = survey(&d.0);
        let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["images", "pipelines/blobs-windows-v1-aa-0000000000000001-plain", "pipelines (files)", "shaders"]);
        assert_eq!(parts[0].size.bytes, 2048);
        assert_eq!(parts[0].size.files, 1);
        assert_eq!(parts[3].size.files, 3);
        assert!(parts[0].size.newest > 0);
    }

    #[test]
    fn validation_finds_damaged_entries_and_leftovers() {
        let d = cache();
        let shaders = validate(&d.0.join("shaders"), Kind::Shader);
        assert_eq!(shaders.whole, 1);
        assert_eq!(shaders.damaged.len(), 1, "the empty entry is torn");
        assert_eq!(shaders.leftovers.len(), 1);
        let scope = &survey(&d.0)[1];
        assert_eq!(kind_of(&scope.name), Some(Kind::PipelineBlob));
        let blobs = validate(&scope.path, Kind::PipelineBlob);
        assert_eq!(blobs.whole, 1);
        assert_eq!(blobs.damaged.len(), 1, "the changed hash");
        assert_eq!(kind_of("images"), None);
        // Read only: every file is still there.
        assert_eq!(size_of(&d.0).files, 7);
    }

    #[test]
    fn clearing_moves_a_part_aside_and_deletes_only_what_it_moved() {
        let d = cache();
        let r = &d.0;
        put(&r.join("notes-of-mine.txt"), b"keep");
        put(&r.join("shaders.backup/keep"), b"keep");
        let moved = set_aside(r, "shaders", 1_700_000_000).unwrap().unwrap();
        assert_eq!(moved, r.join("shaders.cleared-1700000000"));
        assert!(!r.join("shaders").exists());
        assert_eq!(size_of(&moved).files, 3, "moved whole, nothing deleted");
        // A second clear in the same second does not collide.
        put(&r.join("shaders/ab/cd"), b"VSH1");
        let again = set_aside(r, "shaders", 1_700_000_000).unwrap().unwrap();
        assert_eq!(again, r.join("shaders.cleared-1700000000-1"));
        assert_eq!(set_aside(r, "shaders", 1).unwrap(), None, "nothing left to move");
        assert!(set_aside(r, "..", 1).is_err());
        assert!(set_aside(r, "shaders.backup", 1).is_err());
        assert_eq!(set_aside_folders(r).len(), 2);
        let gone = delete_set_aside(r).unwrap();
        assert_eq!(gone.len(), 2);
        assert!(r.join("notes-of-mine.txt").exists());
        assert!(r.join("shaders.backup/keep").exists());
        assert!(r.join("pipelines").exists() && r.join("images").exists());
    }

    #[test]
    fn sizes_read_for_people() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 KB");
        assert_eq!(human(3 << 30), "3.0 GB");
    }
}
