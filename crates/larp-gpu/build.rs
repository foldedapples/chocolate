//! Compiles D3D12 Memory Allocator and the layer's two C functions over it (`d3d12ma/`), for
//! `src/texheap.rs`. Only a Windows target has D3D12.
//!
//! Also hashes the sources a pipeline's host description follows from
//! ([`description_sources`]), for the warm manifest's identity
//! (`src/pipeline/manifest.rs`).

#[path = "build_support/lock.rs"]
mod lock;

fn main() {
    description_sources();
    println!("cargo:rerun-if-changed=d3d12ma");
    // The directory line covers files added or removed; these name the files
    // compiled below and the header both of them include, so an edit of one
    // reruns the build even where a directory timestamp would not.
    println!("cargo:rerun-if-changed=d3d12ma/D3D12MemAlloc.cpp");
    println!("cargo:rerun-if-changed=d3d12ma/D3D12MemAlloc.h");
    println!("cargo:rerun-if-changed=d3d12ma/shim.cpp");
    println!("cargo:rerun-if-changed=d3d12ma/test_shim.cpp");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include("d3d12ma")
        // A Visual C++ runtime older than 14.40 (VS 2022 17.10) in System32
        // crashes at the first lock of a mutex made by the newer constexpr
        // constructor (MSVCP140+0x12f70). From Darner 3ff9641 (trustno1-coder).
        .define("_DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR", None)
        .file("d3d12ma/D3D12MemAlloc.cpp")
        .file("d3d12ma/shim.cpp");
    // The tests' helpers (`test-shim`: on for this crate's tests only, see Cargo.toml).
    if std::env::var_os("CARGO_FEATURE_TEST_SHIM").is_some() {
        build.file("d3d12ma/test_shim.cpp");
    }
    build.warnings(false).compile("larp_d3d12ma");
}

/// Hashes the code a host pipeline's description, and so its blob's name,
/// follows from: this crate and every crate of the workspace it depends on,
/// found through their `Cargo.toml` files (so a crate added later is
/// covered), with `Cargo.lock`, `rust-toolchain.toml`, the compiler's
/// version, the target, the optimization level and this crate's features.
/// Each crate's files are hashed but for its `tests` and `benches` folders.
/// The application, the menu, audio, locales and docs are outside it, as is
/// the version stamp: the workspace's own packages' versions are left out of
/// `Cargo.lock` as read ([`lock::without_own_versions`]), so a release that
/// changes none of this keeps the warm manifest. Set as `CHOCOLATE_DESCRIPTION_SOURCES` (64 hex digits) and the
/// crates as `CHOCOLATE_DESCRIPTION_CRATES`.
fn description_sources() {
    use std::path::{Path, PathBuf};
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let crates_dir = here.parent().expect("crates/larp-gpu is under crates/").to_path_buf();
    let root = crates_dir.parent().expect("crates/ is under the workspace").to_path_buf();

    // The workspace crates this one depends on, transitively.
    let mut names = vec!["larp-gpu".to_owned()];
    let mut i = 0;
    while i < names.len() {
        let manifest = crates_dir.join(&names[i]).join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).unwrap_or_default();
        for dep in workspace_dependencies(&text) {
            if crates_dir.join(&dep).join("Cargo.toml").is_file() && !names.contains(&dep) {
                names.push(dep);
            }
        }
        i += 1;
    }
    names[1..].sort();

    fn files(dir: &Path, top: bool, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if top && matches!(name.to_str(), Some("tests" | "benches" | "target")) {
                    continue;
                }
                files(&path, false, out);
            } else if kind.is_file() {
                out.push(path);
            }
        }
    }

    let mut hash = blake3::Hasher::new();
    let mut part = |bytes: &[u8]| {
        hash.update(&(bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    };
    part(b"description-sources-v1");
    for name in &names {
        let dir = crates_dir.join(name);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut found = Vec::new();
        files(&dir, true, &mut found);
        // By path relative to the crate, `/`-separated, so the order and the
        // names are the same on every machine.
        let mut found: Vec<(String, PathBuf)> = found
            .into_iter()
            .filter_map(|p| Some((p.strip_prefix(&dir).ok()?.to_string_lossy().replace('\\', "/"), p)))
            .collect();
        found.sort();
        part(name.as_bytes());
        part(&(found.len() as u64).to_le_bytes());
        for (relative, path) in found {
            part(relative.as_bytes());
            // Line endings as checked out must not matter: a Windows
            // checkout with CRLF and a Linux one hash the same.
            let bytes = std::fs::read(&path).unwrap_or_default();
            let bytes: Vec<u8> = bytes.into_iter().filter(|&b| b != b'\r').collect();
            part(&bytes);
        }
    }
    for file in ["Cargo.lock", "rust-toolchain.toml"] {
        let path = root.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes: Vec<u8> = std::fs::read(&path).unwrap_or_default().into_iter().filter(|&b| b != b'\r').collect();
        part(file.as_bytes());
        if file == "Cargo.lock" {
            let lock = lock::without_own_versions(&String::from_utf8_lossy(&bytes));
            part(lock.as_bytes());
        } else {
            part(&bytes);
        }
    }
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let version = std::process::Command::new(rustc).arg("-V").output().map(|o| o.stdout).unwrap_or_default();
    part(&version);
    for var in ["TARGET", "OPT_LEVEL", "PROFILE"] {
        part(std::env::var(var).unwrap_or_default().as_bytes());
    }
    let mut features: Vec<String> = std::env::vars().map(|(k, _)| k).filter(|k| k.starts_with("CARGO_FEATURE_")).collect();
    features.sort();
    for feature in features {
        part(feature.as_bytes());
    }
    println!("cargo:rustc-env=CHOCOLATE_DESCRIPTION_SOURCES={}", hash.finalize().to_hex());
    println!("cargo:rustc-env=CHOCOLATE_DESCRIPTION_CRATES={}", names.join(","));
}

/// The `larp-*` crates a `Cargo.toml`'s `[dependencies]` and
/// `[target.*.dependencies]` sections name (not dev- or build-dependencies:
/// they do not make the description).
fn workspace_dependencies(manifest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let section = line.trim_matches(|c| c == '[' || c == ']');
            in_deps = section == "dependencies" || (section.starts_with("target.") && section.ends_with(".dependencies"));
            continue;
        }
        if !in_deps {
            continue;
        }
        let name: String = line.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        if name.starts_with("larp-") {
            out.push(name);
        }
    }
    out
}
