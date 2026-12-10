//! Synthetic check for the larpcity/larp#3951 port (crates/larp-hle/src/modules/dstorage.rs).
//!
//! N worker threads issue random positioned reads (`seek_read`, as the DirectStorage workers
//! do) against one large file, either all through ONE synchronous handle (stock) or each
//! through a handle reopened with `ReOpenFile` (the port). Reports per-read latency
//! (mean, p50, p99, max) and throughput for both.
//!
//! `--uncached` opens with FILE_FLAG_NO_BUFFERING so reads hit the drive (sector-aligned
//! offsets and sizes). Without it the file is read warm from the OS cache, which still shows
//! the serialization of a synchronous file object.
//!
//! Usage: dstorage-readbench <file> [--size-mb N] [--threads N] [--reads N] [--uncached]
//! The file is created (filled with a pattern) if it does not exist or is smaller than --size-mb.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::Arc;
use std::time::Instant;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_SHARE_READ, ReOpenFile};

const GENERIC_READ: u32 = 0x8000_0000;
const ALIGN: usize = 4096;

struct Args {
    path: std::path::PathBuf,
    size_mb: u64,
    threads: usize,
    reads: usize,
    uncached: bool,
}

fn args() -> Args {
    let mut a = std::env::args().skip(1);
    let mut out = Args { path: "readbench.bin".into(), size_mb: 2048, threads: 8, reads: 2000, uncached: false };
    let mut first = true;
    while let Some(x) = a.next() {
        match x.as_str() {
            "--size-mb" => out.size_mb = a.next().and_then(|v| v.parse().ok()).expect("--size-mb N"),
            "--threads" => out.threads = a.next().and_then(|v| v.parse().ok()).expect("--threads N"),
            "--reads" => out.reads = a.next().and_then(|v| v.parse().ok()).expect("--reads N"),
            "--uncached" => out.uncached = true,
            p if first && !p.starts_with("--") => out.path = p.into(),
            other => panic!("unknown argument {other}"),
        }
        first = false;
    }
    out
}

/// A tiny xorshift so runs are repeatable without a dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// A heap buffer aligned for unbuffered I/O.
struct Aligned {
    raw: Vec<u8>,
    off: usize,
    len: usize,
}
impl Aligned {
    fn new(len: usize) -> Self {
        let raw = vec![0u8; len + ALIGN];
        let off = raw.as_ptr().align_offset(ALIGN);
        Aligned { raw, off, len }
    }
    fn get(&mut self) -> &mut [u8] {
        &mut self.raw[self.off..self.off + self.len]
    }
}

fn ensure_file(a: &Args) {
    let want = a.size_mb << 20;
    if std::fs::metadata(&a.path).map(|m| m.len() >= want).unwrap_or(false) {
        return;
    }
    eprintln!("writing {} MB test file {} ...", a.size_mb, a.path.display());
    let mut f = File::create(&a.path).expect("create test file");
    let chunk: Vec<u8> = (0..(1 << 20)).map(|i| (i * 31 % 251) as u8).collect();
    for _ in 0..a.size_mb {
        f.write_all(&chunk).unwrap();
    }
    f.sync_all().unwrap();
}

fn open(a: &Args) -> File {
    let mut o = OpenOptions::new();
    o.read(true).share_mode(FILE_SHARE_READ);
    if a.uncached {
        o.custom_flags(FILE_FLAG_NO_BUFFERING);
    }
    o.open(&a.path).expect("open test file")
}

fn reopen(base: &File, uncached: bool) -> File {
    let flags = if uncached { FILE_FLAG_NO_BUFFERING } else { 0 };
    // SAFETY: base is an open handle; the new handle is owned by the returned File.
    let h = unsafe { ReOpenFile(base.as_raw_handle(), GENERIC_READ, FILE_SHARE_READ, flags) };
    assert!(!h.is_null() && h != INVALID_HANDLE_VALUE, "ReOpenFile failed: {}", std::io::Error::last_os_error());
    unsafe { File::from_raw_handle(h) }
}

/// Runs the workload; `per_worker` picks the port's behaviour. Returns sorted latencies in µs and wall seconds.
fn run(a: &Args, per_worker: bool) -> (Vec<f64>, f64) {
    let base = Arc::new(open(a));
    let size = a.size_mb << 20;
    let start = Instant::now();
    let handles: Vec<_> = (0..a.threads)
        .map(|t| {
            let base = Arc::clone(&base);
            let own = per_worker.then(|| reopen(&base, a.uncached));
            let (reads, uncached) = (a.reads, a.uncached);
            std::thread::spawn(move || {
                let file = own.as_ref().unwrap_or(&base);
                let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (t as u64 + 1));
                // DirectStorage request sizes seen in the stock report: mostly 64 KiB - 1 MiB.
                let mut buf = Aligned::new(1 << 20);
                let mut lat = Vec::with_capacity(reads);
                for _ in 0..reads {
                    let len = (64 << 10) << (rng.next() % 5); // 64K..1M
                    let max = size - len as u64;
                    let mut off = rng.next() % max;
                    if uncached {
                        off &= !(ALIGN as u64 - 1);
                    }
                    let t0 = Instant::now();
                    let mut done = 0;
                    while done < len {
                        let n = file.seek_read(&mut buf.get()[done..len], off + done as u64).expect("read");
                        assert!(n > 0);
                        done += n;
                    }
                    lat.push(t0.elapsed().as_secs_f64() * 1e6);
                }
                lat
            })
        })
        .collect();
    let mut all: Vec<f64> = handles.into_iter().flat_map(|h| h.join().unwrap()).collect();
    let wall = start.elapsed().as_secs_f64();
    all.sort_by(|x, y| x.partial_cmp(y).unwrap());
    (all, wall)
}

fn pct(v: &[f64], p: f64) -> f64 {
    v[((p / 100.0 * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1]
}

fn main() {
    let a = args();
    ensure_file(&a);
    println!(
        "file {} ({} MB), {} threads x {} reads of 64 KiB-1 MiB, {}",
        a.path.display(),
        a.size_mb,
        a.threads,
        a.reads,
        if a.uncached { "uncached (FILE_FLAG_NO_BUFFERING)" } else { "OS-cached" }
    );
    println!("{:<34} {:>9} {:>9} {:>9} {:>10} {:>9}", "mode", "mean ms", "p50 ms", "p99 ms", "max ms", "MB/s");
    // Alternate the two modes so drift (thermal, cache) hits both.
    for round in 1..=2 {
        for per_worker in [false, true] {
            let (lat, wall) = run(&a, per_worker);
            let mean = lat.iter().sum::<f64>() / lat.len() as f64;
            // Expected bytes: mean of 64K..1M powers of two = (64+128+256+512+1024)/5 KiB.
            let mb = (a.threads * a.reads) as f64 * (1984.0 / 5.0) / 1024.0;
            println!(
                "{:<34} {:>9.3} {:>9.3} {:>9.3} {:>10.3} {:>9.0}",
                format!(
                    "round {round}: {}",
                    if per_worker { "handle per worker (port)" } else { "one shared handle (stock)" }
                ),
                mean / 1e3,
                pct(&lat, 50.0) / 1e3,
                pct(&lat, 99.0) / 1e3,
                lat[lat.len() - 1] / 1e3,
                mb / wall
            );
        }
    }
}
