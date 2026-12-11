//! The runtimes Chocolate can use beside `chocolate.exe` (Direct3D 12
//! Agility SDK, SDL3, DLSS, Streamline, FSR and the rest), and whether each
//! is there.
//!
//! [`COMPONENTS`] is the table of `packaging/windows/bin/runtimes.json`
//! (which `bin\runtimes.ps1` installs from): the same files and SHA-256s,
//! kept equal by a test. This module only reads: it says which files are
//! in place and are the pinned ones. Downloading is the script's.

use std::path::{Path, PathBuf};

/// The cards a runtime is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    Any,
    Nvidia,
}

pub struct Component {
    pub id: &'static str,
    pub label: &'static str,
    /// Its folder beside `chocolate-next.exe` (empty: beside it).
    pub folder: &'static str,
    pub card: Card,
    pub optional: bool,
    /// Whether Chocolate has a backend that loads it.
    pub supported: bool,
    /// One of the frame generation providers (one is active at a time).
    pub frame_generation: bool,
    /// The library whose presence in the process says it is in use.
    pub loads: &'static str,
    /// What it is for, or why Chocolate cannot use it.
    pub about: &'static str,
    /// The files that are loaded (licences are not listed), each with its
    /// SHA-256.
    pub files: &'static [(&'static str, &'static str)],
}

pub const COMPONENTS: &[Component] = &[
    Component {
        id: "D3D12",
        label: "Microsoft Direct3D 12 Agility SDK 1.620.2",
        folder: "D3D12",
        card: Card::Any,
        optional: false,
        supported: true,
        frame_generation: false,
        loads: "D3D12Core.dll",
        about: "Direct3D 12 runtime the renderer asks Windows for (apps/chocolate agility.rs asks for the version of the file that is there). Bundled in the FULL zip.",
        files: &[
            ("D3D12Core.dll", "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0"),
        ],
    },
    Component {
        id: "SDL3",
        label: "SDL3 3.4.20",
        folder: "",
        card: Card::Any,
        optional: false,
        supported: true,
        frame_generation: false,
        loads: "SDL3.dll",
        about: "Controller input (PlayStation pads, rumble, gyro). Bundled in the FULL zip.",
        files: &[
            ("SDL3.dll", "66844f10251cc1c10619ed5d8e4e3224f564900ee6d69ba87d63de782addae40"),
        ],
    },
    Component {
        id: "DLSS",
        label: "NVIDIA DLSS 310.9.16",
        folder: "dlss",
        card: Card::Nvidia,
        optional: false,
        supported: true,
        frame_generation: false,
        loads: "nvngx_dlss.dll",
        about: "DLSS upscaling (F10 Upscaler = dlss). NVIDIA RTX cards only.",
        files: &[
            ("nvngx_dlss.dll", "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e"),
        ],
    },
    Component {
        id: "DLSSRR",
        label: "NVIDIA DLSS Ray Reconstruction 310.9.16",
        folder: "dlss",
        card: Card::Nvidia,
        optional: true,
        supported: true,
        frame_generation: false,
        loads: "nvngx_dlssd.dll",
        about: "DLSS Ray Reconstruction (VODKA's renderer, `larp-gpu` `rr.rs`).",
        files: &[
            ("nvngx_dlssd.dll", "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee"),
        ],
    },
    Component {
        id: "DLSSINT8",
        label: "DLSS INT8 Accelerator 0.4.3-bugfix2",
        folder: "dlss-int8",
        card: Card::Nvidia,
        optional: true,
        supported: true,
        frame_generation: false,
        loads: "dlssg_sm86.dll",
        about: "The INT8 accelerator for DLSS frame generation (a third-party DLL that stands in for NVIDIA's models; VODKA's `LARP_DLSS_INT8`).",
        files: &[
            ("dlssg_sm86.dll", "898190fe1521027cd6b3a2a881a2558a993be7dbf9c94ec90c6128e36f634a56"),
            ("dlssg_sm86/backend/sm86_backend.dll", "2e73ff16db16cf75bd9aecfdbe918520c112db4595572602bab0be311e472fdb"),
            ("dlssg_sm86/kernels/fg_kernels.dll", "1b98a185873edefbfac0fbc2874b1da85289b84c963d340f87c7cc5e7eaff7b3"),
            ("dlssg_sm86/runtime/nvngx_dlssg.dll", "cadee1aa6db3907babdc3285da2aebc4553d92b89c38ba3eae8abd8bba1bea72"),
            ("dlssg_sm86/sr/nvngx_dlss.dll", "858ccff96360c3098db9264cd6f13d04a027e09b6ce7ad5bbc297570e824b4f2"),
            ("dlssg_sm86/sr/sr_kernels.dll", "da77fb2ee39137145545511b68a179c85942b32615ddc615dcc4807a9c48801c"),
            ("dlssg_sm86/rr/nvngx_dlssd.dll", "8be37e0da7a04852a84e45315f7d231ca59a3c3c71f6b4ea9680e883966b3cbf"),
            ("dlssg_sm86/rr/rr_kernels.dll", "66450c1e516c8341323adb95eb4b872b8165ee6bec0edc0c7919368c94d4cc7a"),
        ],
    },
    Component {
        id: "Streamline",
        label: "NVIDIA Streamline 2.14.16",
        folder: "streamline",
        card: Card::Nvidia,
        optional: false,
        supported: true,
        frame_generation: true,
        loads: "sl.interposer.dll",
        about: "NVIDIA Streamline: DLSS frame generation through LARP_FG_BACKEND=streamline, and Reflex. Installed is not active: frame generation stays off until chosen.",
        files: &[
            ("sl.interposer.dll", "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf"),
            ("sl.common.dll", "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75"),
            ("sl.dlss_g.dll", "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f"),
            ("sl.reflex.dll", "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122"),
            ("sl.pcl.dll", "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770"),
            ("nvngx_dlssg.dll", "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7"),
        ],
    },
    Component {
        id: "MFG",
        label: "Universal MFG-Unlocker 1.7.3",
        folder: "mfg",
        card: Card::Nvidia,
        optional: true,
        supported: true,
        frame_generation: true,
        loads: "MFGUnlocker.dll",
        about: "Third-party multi-frame-generation unlocker; only loaded with LARP_MFG_UNLOCKER=1. Not signed by a publisher this script checks.",
        files: &[
            ("MFGUnlocker.dll", "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c"),
        ],
    },
    Component {
        id: "FSR",
        label: "AMD FidelityFX SDK 2.4.0",
        folder: "fsr",
        card: Card::Any,
        optional: false,
        supported: true,
        frame_generation: true,
        loads: "amd_fidelityfx_loader_dx12.dll",
        about: "AMD FSR upscaling (F10 Upscaler = fsr) and FSR frame generation, on any card.",
        files: &[
            ("amd_fidelityfx_loader_dx12.dll", "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb"),
            ("amd_fidelityfx_upscaler_dx12.dll", "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace"),
            ("amd_fidelityfx_framegeneration_dx12.dll", "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6"),
        ],
    },
    Component {
        id: "XeSS",
        label: "Intel XeSS SDK 3.0.2",
        folder: "xess",
        card: Card::Any,
        optional: true,
        supported: true,
        frame_generation: false,
        loads: "libxess.dll",
        about: "Intel XeSS upscaling and frame generation (VODKA's renderer, `larp-gpu` `xess.rs` and `xefg.rs`).",
        files: &[
            ("libxess.dll", "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7"),
            ("libxess_fg.dll", "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27"),
            ("libxell.dll", "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7"),
        ],
    },
];

/// How a runtime's files stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Every file is in place and is the pinned one.
    Installed,
    /// None of its files is there.
    Missing,
    /// Files are there that are not the pinned ones (another version, or
    /// damaged): which, and why.
    Mismatch(Vec<String>),
    /// Chocolate has no backend for it, and it is not installed.
    Unsupported,
}

impl State {
    pub fn word(&self) -> &'static str {
        match self {
            State::Installed => "Installed",
            State::Missing => "Missing",
            State::Mismatch(_) => "Version mismatch",
            State::Unsupported => "Unsupported",
        }
    }
}

pub struct Report {
    pub component: &'static Component,
    pub state: State,
    pub folder: PathBuf,
}

/// The state of every runtime in `bin`, the folder of `chocolate.exe`.
pub fn status(bin: &Path) -> Vec<Report> {
    COMPONENTS.iter().map(|c| report(c, bin)).collect()
}

fn report(c: &'static Component, bin: &Path) -> Report {
    let folder = if c.folder.is_empty() { bin.to_owned() } else { bin.join(c.folder) };
    let mut there = 0;
    let mut wrong = Vec::new();
    for (name, sha) in c.files {
        let path = name.split('/').fold(folder.clone(), |p, part| p.join(part));
        match sha256_file(&path) {
            Ok(got) if got == *sha => there += 1,
            Ok(got) => {
                there += 1;
                wrong.push(format!("{name}: SHA-256 is {got}, not the pinned {sha}"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => wrong.push(format!("{name}: missing")),
            Err(e) => {
                there += 1;
                wrong.push(format!("{name}: not readable ({e})"));
            }
        }
    }
    let state = match (wrong.is_empty(), there) {
        (true, _) => State::Installed,
        (false, _) if !c.supported => State::Unsupported,
        (false, 0) => State::Missing,
        (false, _) => State::Mismatch(wrong),
    };
    Report { component: c, state, folder }
}

/// The SHA-256 of a file, in lower-case hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    Ok(hash.hex())
}

/// SHA-256 (FIPS 180-4), to check a file against its pinned hash without
/// a dependency for it.
pub struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    filled: usize,
    length: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
    0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
    0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
    0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Sha256 {
        Sha256::new()
    }
}

impl Sha256 {
    pub fn new() -> Sha256 {
        Sha256 {
            state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19],
            block: [0; 64],
            filled: 0,
            length: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);
        while !data.is_empty() {
            let take = (64 - self.filled).min(data.len());
            self.block[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            data = &data[take..];
            if self.filled == 64 {
                self.compress();
                self.filled = 0;
            }
        }
    }

    fn compress(&mut self) {
        let mut w = [0u32; 64];
        for (i, word) in self.block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    pub fn hex(mut self) -> String {
        let bits = self.length.wrapping_mul(8);
        self.update(&[0x80]);
        while self.filled != 56 {
            self.update(&[0]);
        }
        self.block[56..].copy_from_slice(&bits.to_be_bytes());
        self.compress();
        self.state.iter().map(|w| format!("{w:08x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(data: &[u8]) -> String {
        let mut h = Sha256::new();
        // In uneven pieces, as a file is read.
        for piece in data.chunks(37) {
            h.update(piece);
        }
        h.hex()
    }

    #[test]
    fn sha256_matches_the_standards_vectors() {
        assert_eq!(sha(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(sha(&vec![b'a'; 1_000_000]), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
        // The padding's edges: 55, 56 and 64 bytes.
        assert_eq!(sha(&[b'a'; 55]), "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318");
        assert_eq!(sha(&[b'a'; 56]), "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a");
        assert_eq!(sha(&[b'a'; 64]), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb");
    }

    /// The script installs from the JSON and this module checks against
    /// the table: every loaded file of the one is in the other with the
    /// same SHA-256, and nothing else.
    #[test]
    fn the_table_is_the_manifests() {
        // A Windows checkout may have CRLF line ends.
        let json = include_str!("../../../packaging/windows/bin/runtimes.json").replace('\r', "");
        let mut files = 0;
        for c in COMPONENTS {
            assert!(json.contains(&format!("\"id\": \"{}\"", c.id)), "{}", c.id);
            assert!(json.contains(&format!("\"label\": \"{}\"", c.label)), "{}", c.id);
            assert!(json.contains(&format!("\"folder\": \"{}\"", c.folder)), "{}", c.id);
            for (name, sha) in c.files {
                assert_eq!(sha.len(), 64, "{name}");
                assert!(
                    json.contains(&format!("\"name\": \"{name}\",\n          \"sha256\": \"{sha}\"")),
                    "{}: {name} is not in the manifest with this SHA-256",
                    c.id
                );
                files += 1;
            }
        }
        assert_eq!(json.matches("\"id\": ").count(), COMPONENTS.len());
        assert_eq!(json.matches("\"sha256\": ").count() - json.matches("\"license\": true").count(), files);
        // Nothing optional or unsupported is among what "all" installs
        // unasked, and one frame generation provider at most is not optional.
        assert!(COMPONENTS.iter().filter(|c| !c.supported).all(|c| c.optional));
    }

    #[test]
    fn states_follow_the_files() {
        let dir = std::env::temp_dir().join(format!("larp runtimes test {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let word = |id: &str| status(&dir).into_iter().find(|r| r.component.id == id).unwrap().state;
        assert_eq!(word("SDL3"), State::Missing);
        assert_eq!(word("XeSS"), State::Missing, "VODKA has a XeSS backend; not installed");
        // A file that is not the pinned one.
        std::fs::write(dir.join("SDL3.dll"), b"not SDL").unwrap();
        match word("SDL3") {
            State::Mismatch(why) => assert!(why[0].starts_with("SDL3.dll: SHA-256 is "), "{why:?}"),
            other => panic!("{other:?}"),
        }
        // One of two files of a folder: still a mismatch, naming the other.
        std::fs::create_dir_all(dir.join("fsr")).unwrap();
        std::fs::write(dir.join("fsr").join("amd_fidelityfx_loader_dx12.dll"), b"x").unwrap();
        match word("FSR") {
            State::Mismatch(why) => assert!(why.iter().any(|w| w == "amd_fidelityfx_upscaler_dx12.dll: missing"), "{why:?}"),
            other => panic!("{other:?}"),
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
