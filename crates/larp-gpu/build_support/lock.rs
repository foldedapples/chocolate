//! `Cargo.lock` as the warm manifest's identity reads it (`build.rs`,
//! `description_sources`): every line but the `version` of the path
//! packages, those without a `source` (the workspace's crates and vendored
//! ones such as `third_party/m0-trainer-engine`). The application's version
//! changes at every release, which would otherwise make every release drop
//! the manifest. Only the workspace crates larp-gpu depends on are hashed
//! file by file: a vendored path crate added to that closure would need its
//! files hashed too.

/// `lock` without the `version = ...` line of each `[[package]]` that has no
/// `source = ...` line (a package of this workspace). Every other line,
/// dependencies' versions and checksums included, is kept as it is.
pub(crate) fn without_own_versions(lock: &str) -> String {
    let mut out = String::with_capacity(lock.len());
    let mut block: Vec<&str> = Vec::new();
    let flush = |block: &mut Vec<&str>, out: &mut String| {
        let own = block.first().is_some_and(|l| l.trim() == "[[package]]")
            && !block.iter().any(|l| l.starts_with("source = "));
        for line in block.drain(..) {
            if own && line.starts_with("version = ") {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
    };
    for line in lock.lines() {
        if line.trim() == "[[package]]" {
            flush(&mut block, &mut out);
        }
        block.push(line);
    }
    flush(&mut block, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::without_own_versions;

    const LOCK: &str = "\
version = 4

[[package]]
name = \"anyhow\"
version = \"1.0.98\"
source = \"registry+https://github.com/rust-lang/crates.io-index\"
checksum = \"e16d\"

[[package]]
name = \"chocolate\"
version = \"0.1.0-alpha.12\"
dependencies = [
 \"anyhow\",
 \"larp-gpu\",
]

[[package]]
name = \"larp-gpu\"
version = \"0.1.0\"
";

    #[test]
    fn a_release_bump_leaves_the_lock_as_read_unchanged() {
        let bumped = LOCK.replace("0.1.0-alpha.12", "0.1.0-alpha.13");
        assert_ne!(bumped, LOCK);
        assert_eq!(without_own_versions(&bumped), without_own_versions(LOCK));
    }

    #[test]
    fn a_dependency_change_still_changes_it() {
        for changed in [
            LOCK.replace("1.0.98", "1.0.99"),
            LOCK.replace("e16d", "f00d"),
            LOCK.replace(" \"larp-gpu\",\n", ""),
        ] {
            assert_ne!(
                without_own_versions(&changed),
                without_own_versions(LOCK),
                "{changed}"
            );
        }
    }

    #[test]
    fn only_the_own_packages_version_lines_go() {
        let read = without_own_versions(LOCK);
        assert!(read.contains("version = \"1.0.98\""));
        assert!(
            read.starts_with("version = 4\n"),
            "the file's own format version stays"
        );
        assert!(!read.contains("0.1.0-alpha.12"));
        assert!(!read.contains("version = \"0.1.0\""));
        assert!(read.contains("name = \"chocolate\""));
    }
}
