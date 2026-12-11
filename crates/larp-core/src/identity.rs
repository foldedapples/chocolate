//! The build's name and version, shown in `--version`, the log and the window caption.
//!
//! chocolate-next is an experimental Chocolate build on VODKA v0.5.5's tree (`CANDIDATE.md`);
//! its version says so, so a report or a screenshot can never be taken for Chocolate or VODKA.

/// The program's name: the executable is `chocolate-next.exe`.
pub const NAME: &str = "chocolate-next";

/// The version: experimental, and the VODKA release the tree comes from.
pub const VERSION: &str = "0.1.0-experimental.1 (on VODKA v0.5.5)";

#[cfg(test)]
mod tests {
    #[test]
    fn the_version_says_experimental() {
        assert!(super::VERSION.contains("experimental"));
        assert_eq!(super::NAME, crate::config::APP_DIR_NAME);
    }
}
