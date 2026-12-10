//! Everything specific to the title: its container formats, build
//! identities, and the hooks we place in its code (located by per-build
//! offsets or byte-pattern signatures).

pub mod hooks;
pub mod mips;
pub mod settings;
pub mod sgd5;
pub mod subrender;

/// A specific build of the title executable we know how to run.
#[derive(Debug, Clone, Copy)]
pub struct KnownBuild {
    /// Our own label, e.g. "1.0.0 retail".
    pub label: &'static str,
    /// BLAKE3 of the original executable, hex.
    pub blake3: &'static str,
}

/// Builds we support: the one the hook tables (`hooks`, `mips`) are for.
/// Its label is LarpCity's (larpcity/larp `crates/larp-game/src/lib.rs`).
pub const KNOWN_BUILDS: &[KnownBuild] = &[KnownBuild {
    label: "Xbox Series master",
    blake3: "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
}];

/// Looks up a build by the BLAKE3 hash of its executable.
pub fn identify(blake3_hex: &str) -> Option<&'static KnownBuild> {
    KNOWN_BUILDS
        .iter()
        .find(|b| b.blake3.eq_ignore_ascii_case(blake3_hex))
}

#[cfg(test)]
mod tests {
    /// Every known build has the hook table the layer's fixes need, so
    /// "known" means the fixes are placed.
    #[test]
    fn every_known_build_has_hooks() {
        assert!(!super::KNOWN_BUILDS.is_empty());
        for build in super::KNOWN_BUILDS {
            assert!(super::hooks::hooks(build.blake3).is_some(), "{}", build.label);
            assert_eq!(super::identify(&build.blake3.to_uppercase()).map(|b| b.label), Some(build.label));
        }
        assert!(super::identify("00").is_none());
    }
}
