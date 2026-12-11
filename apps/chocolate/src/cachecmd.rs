//! `chocolate cache`: what the cache folder holds, whether its entries are
//! whole, and clearing parts of it (`larp_pipeline::maintain`). Clearing
//! moves a part aside; only `purge` (or `clear --delete`) deletes, and only
//! folders a clear moved aside.

use std::path::{Path, PathBuf};

use anyhow::Result;
use larp_pipeline::maintain::{self, PARTS};

/// What `chocolate cache` was asked to do.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum Action {
    /// Show each part of the cache and its size (the default).
    Info,
    /// Read every translated shader and pipeline blob and say which are
    /// damaged (the next start makes those again). Changes nothing.
    Validate,
    /// Move parts of the cache aside (`<part>.cleared-<time>`), so the next
    /// start rebuilds them: shaders, pipelines, images, dstorage or all.
    /// Close the game first.
    Clear {
        /// The parts to clear.
        #[arg(value_name = "PART", required = true)]
        parts: Vec<String>,
        /// Then delete what this and earlier clears moved aside.
        #[arg(long)]
        delete: bool,
    },
    /// Delete the folders earlier clears moved aside, and nothing else.
    Purge,
}

/// The cache folder (`LARP_CACHE_DIR` or the default), and
/// `LARP_PIPELINE_CACHE_DIR` when it names another pipelines folder.
fn roots() -> Result<Vec<(String, PathBuf)>> {
    let cfg = larp_core::Config::load()?;
    let mut roots = vec![("cache".to_owned(), cfg.cache_dir)];
    if let Some(dir) = larp_core::config::env_path("LARP_PIPELINE_CACHE_DIR") {
        roots.push(("LARP_PIPELINE_CACHE_DIR".to_owned(), dir));
    }
    Ok(roots)
}

pub fn command(action: Option<Action>) -> Result<()> {
    let roots = roots()?;
    match action.unwrap_or(Action::Info) {
        Action::Info => {
            for (what, root) in &roots {
                info(what, root);
            }
            println!(
                "A title's settings.ini may keep pipelines elsewhere (pipeline_cache_dir); this reads the default folder and LARP_PIPELINE_CACHE_DIR."
            );
            Ok(())
        }
        Action::Validate => {
            let mut damaged = 0;
            for (_, root) in &roots {
                damaged += validate(root);
            }
            if damaged > 0 {
                println!(
                    "{damaged} damaged entries: the game makes them again when it needs them. `chocolate cache clear shaders pipelines` starts both afresh."
                );
            }
            Ok(())
        }
        Action::Clear { parts, delete } => {
            let wanted = parts_named(&parts)?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let root = &roots[0].1;
            for part in wanted {
                match maintain::set_aside(root, part, now)? {
                    Some(to) => println!("{part}: moved aside to {}", to.display()),
                    None => println!("{part}: nothing to clear"),
                }
            }
            if delete {
                purge(root)
            } else {
                println!("Nothing was deleted. `chocolate cache purge` deletes what was moved aside.");
                Ok(())
            }
        }
        Action::Purge => purge(&roots[0].1),
    }
}

/// The parts `asked` names, case aside; `all` is every one.
fn parts_named(asked: &[String]) -> Result<Vec<&'static str>> {
    if asked.iter().any(|p| p.eq_ignore_ascii_case("all")) {
        return Ok(PARTS.to_vec());
    }
    let mut out = Vec::new();
    for p in asked {
        let Some(&known) = PARTS.iter().find(|k| k.eq_ignore_ascii_case(p)) else {
            anyhow::bail!("{p} is not a part of the cache: {} or all", PARTS.join(", "));
        };
        if !out.contains(&known) {
            out.push(known);
        }
    }
    Ok(out)
}

fn info(what: &str, root: &Path) {
    println!("{what}: {}", root.display());
    let parts = maintain::survey(root);
    if parts.is_empty() {
        println!("  (empty)");
    }
    let mut total = 0;
    for part in &parts {
        total += part.size.bytes;
        println!("  {:<72} {:>8} files {:>10}", part.name, part.size.files, maintain::human(part.size.bytes));
    }
    if !parts.is_empty() {
        println!("  {:<72} {:>8}       {:>10}", "total", "", maintain::human(total));
    }
    let aside = maintain::set_aside_folders(root);
    if !aside.is_empty() {
        println!("  {} folders moved aside by earlier clears (`chocolate cache purge` deletes them)", aside.len());
    }
}

fn validate(root: &Path) -> usize {
    let mut damaged = 0;
    for part in maintain::survey(root) {
        let Some(kind) = maintain::kind_of(&part.name) else { continue };
        let checked = maintain::validate(&part.path, kind);
        println!(
            "{}: {} whole, {} damaged, {} left over from an interrupted write",
            part.name,
            checked.whole,
            checked.damaged.len(),
            checked.leftovers.len()
        );
        for path in checked.damaged.iter().take(20) {
            println!("  damaged: {}", path.display());
        }
        if checked.damaged.len() > 20 {
            println!("  ... and {} more", checked.damaged.len() - 20);
        }
        damaged += checked.damaged.len();
    }
    damaged
}

fn purge(root: &Path) -> Result<()> {
    let gone = maintain::delete_set_aside(root)?;
    for path in &gone {
        println!("deleted {}", path.display());
    }
    if gone.is_empty() {
        println!("Nothing moved aside to delete.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_named_case_aside_and_all_is_every_one() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        assert_eq!(parts_named(&s(&["Shaders", "pipelines", "shaders"])).unwrap(), ["shaders", "pipelines"]);
        assert_eq!(parts_named(&s(&["ALL"])).unwrap(), PARTS);
        assert!(parts_named(&s(&["saves"])).is_err(), "only cache parts, never the user's saves");
    }
}
