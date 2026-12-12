//! Background loads that run beside the limiter thread.

use std::hint::black_box;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use crate::win::{self, Priority};

/// `crates/larp-gpu/src/pipeline/make.rs` `memory_cap` (the same tiers as
/// `crates/larp-hle/src/modules/dstorage.rs` `memory_cap`).
pub fn memory_cap(ram_gib: Option<u64>) -> usize {
    match ram_gib {
        Some(gb) if gb <= 16 => 4,
        Some(gb) if gb <= 24 => 6,
        Some(gb) if gb <= 32 => 12,
        Some(gb) if gb <= 64 => 16,
        Some(_) => 24,
        None => 8,
    }
}

/// `crates/larp-gpu/src/pipeline/make.rs` `default_workers_for`: the
/// pipeline workers outside the menu hold.
pub fn pipeline_workers_for(logical: usize, ram_gib: Option<u64>) -> usize {
    let cpu_target = (logical * 3 / 4).clamp(2, 24);
    cpu_target.min(memory_cap(ram_gib)).max(2)
}

/// `crates/larp-hle/src/modules/dstorage.rs` `dstorage_workers_for`.
pub fn dstorage_workers_for(ram_gib: Option<u64>, parallelism: usize) -> usize {
    parallelism.max(1).min(memory_cap(ram_gib))
}

#[derive(Debug, Clone, Default)]
pub struct Loads {
    /// Busy threads, and the priority they run at.
    pub cpu: usize,
    pub cpu_priority: Option<Priority>,
    /// Pipeline-compile stand-ins (below normal, as larp's workers run
    /// outside a raise).
    pub shader: usize,
    /// One thread decoding Opus flat out.
    pub audio: bool,
    /// Inflate threads (below normal, as larp's dstorage workers), plus one
    /// thread reading a temp file.
    pub stream: usize,
    /// Bytes to hold and keep touching.
    pub mem_bytes: u64,
}

/// A load thread's body: told to stop by the flag, reports ready once.
type Job = Box<dyn FnOnce(&AtomicBool, mpsc::Sender<()>) + Send>;

pub struct Running {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    temp: Option<PathBuf>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        if let Some(p) = self.temp.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn xorshift(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

/// Starts the loads; returns once each is running (memory touched once).
pub fn start(l: &Loads) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let mut threads = Vec::new();
    let (ready_tx, ready_rx) = mpsc::channel::<()>();
    let mut waits = 0;
    let mut spawn = |name: String, prio: Priority, f: Job| {
        let stop = stop.clone();
        let tx = ready_tx.clone();
        threads.push(
            std::thread::Builder::new()
                .name(name)
                .spawn(move || {
                    win::set_own_priority(prio);
                    f(&stop, tx);
                })
                .expect("spawn load thread"),
        );
        waits += 1;
    };

    for i in 0..l.cpu {
        spawn(format!("cpu {i}"), l.cpu_priority.unwrap_or(Priority::Normal), Box::new(|stop, tx| {
            let _ = tx.send(());
            let mut s = 0x9E37_79B9_7F4A_7C15u64;
            while !stop.load(Ordering::Relaxed) {
                for _ in 0..10_000 {
                    black_box(xorshift(&mut s));
                }
            }
        }));
    }

    for i in 0..l.shader {
        spawn(format!("shader {i}"), Priority::BelowNormal, Box::new(move |stop, tx| {
            let _ = tx.send(());
            let mut s = 0x1234_5678_9ABC_DEF1u64 ^ (i as u64) << 32;
            while !stop.load(Ordering::Relaxed) {
                // A "compile": a few buffers of 256 KiB - 8 MiB, filled,
                // sorted in part and hashed, then dropped.
                let mut acc = 0u64;
                for _ in 0..4 {
                    let words = (32 * 1024 + (xorshift(&mut s) % (1024 * 1024))) as usize;
                    let mut v: Vec<u64> = (0..words).map(|_| xorshift(&mut s)).collect();
                    let n = v.len().min(64 * 1024);
                    v[..n].sort_unstable();
                    acc = v.iter().fold(acc, |a, &x| a.rotate_left(5) ^ x.wrapping_mul(0x100_0000_01B3));
                }
                black_box(acc);
            }
        }));
    }

    if l.audio {
        spawn("audio opus".into(), Priority::Normal, Box::new(|stop, tx| {
            use opus_pure::{Application, OpusDecoder, OpusEncoder};
            // 20 ms stereo packets of a two-tone chord at 48 kHz.
            let mut enc = OpusEncoder::new(48_000, 2, Application::Audio).expect("opus encoder");
            let mut packets = Vec::new();
            for p in 0..50 {
                let pcm: Vec<f32> = (0..960 * 2)
                    .map(|i| {
                        let t = (p * 960 + i / 2) as f32 / 48_000.0;
                        ((t * 440.0 * std::f32::consts::TAU).sin() + (t * 659.0 * std::f32::consts::TAU).sin()) * 0.3
                    })
                    .collect();
                let mut out = vec![0u8; 4000];
                let n = enc.encode(&pcm, 960, &mut out).expect("opus encode");
                out.truncate(n);
                packets.push(out);
            }
            let mut dec = OpusDecoder::new(48_000, 2).expect("opus decoder");
            let mut pcm = vec![0f32; 960 * 2];
            let _ = tx.send(());
            'outer: loop {
                for p in &packets {
                    if stop.load(Ordering::Relaxed) {
                        break 'outer;
                    }
                    black_box(dec.decode(p, 960, &mut pcm).ok());
                }
            }
        }));
    }

    let mut temp = None;
    if l.stream > 0 {
        // 8 MiB of compressible data (repeating records with noise), deflated once.
        let mut s = 42u64;
        let raw: Vec<u8> = (0..8 << 20)
            .map(|i| if i % 64 < 48 { (i / 64 % 251) as u8 } else { xorshift(&mut s) as u8 })
            .collect();
        let mut packed = vec![0u8; zlib_rs::compress_bound(raw.len())];
        let (c, rc) = zlib_rs::compress_slice(&mut packed, &raw, zlib_rs::DeflateConfig::default());
        assert_eq!(rc, zlib_rs::ReturnCode::Ok, "deflate");
        let packed: Arc<Vec<u8>> = Arc::new(c.to_vec());
        let raw_len = raw.len();
        for i in 0..l.stream {
            let packed = packed.clone();
            spawn(format!("inflate {i}"), Priority::BelowNormal, Box::new(move |stop, tx| {
                let mut out = vec![0u8; raw_len];
                let _ = tx.send(());
                while !stop.load(Ordering::Relaxed) {
                    let (d, rc) = zlib_rs::decompress_slice(&mut out, &packed, zlib_rs::InflateConfig::default());
                    assert_eq!(rc, zlib_rs::ReturnCode::Ok, "inflate");
                    black_box(d.len());
                }
            }));
        }
        // A 256 MiB file in the temp dir, read in 1 MiB chunks over and over.
        let path = std::env::temp_dir().join(format!("pace-bench-{}.bin", std::process::id()));
        {
            let mut f = std::fs::File::create(&path).expect("temp file");
            let mut chunk = vec![0u8; 1 << 20];
            for _ in 0..256 {
                for b in chunk.iter_mut() {
                    *b = xorshift(&mut s) as u8;
                }
                f.write_all(&chunk).expect("temp write");
            }
        }
        let p = path.clone();
        spawn("file reader".into(), Priority::BelowNormal, Box::new(move |stop, tx| {
            let mut chunk = vec![0u8; 1 << 20];
            let _ = tx.send(());
            while !stop.load(Ordering::Relaxed) {
                let Ok(mut f) = std::fs::File::open(&p) else { return };
                while !stop.load(Ordering::Relaxed) {
                    match f.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => black_box(chunk[..n].iter().fold(0u8, |a, &b| a ^ b)),
                    };
                }
            }
        }));
        temp = Some(path);
    }

    if l.mem_bytes > 0 {
        let bytes = l.mem_bytes as usize;
        spawn("memory".into(), Priority::Normal, Box::new(move |stop, tx| {
            let mut v = vec![0u8; bytes];
            // Touch every page once, then report ready, then keep touching.
            for i in (0..v.len()).step_by(4096) {
                v[i] = 1;
            }
            let _ = tx.send(());
            let mut round = 0u8;
            while !stop.load(Ordering::Relaxed) {
                round = round.wrapping_add(1);
                for i in (0..v.len()).step_by(4096) {
                    v[i] = round;
                    if i % (256 << 20) == 0 && stop.load(Ordering::Relaxed) {
                        break;
                    }
                }
            }
            black_box(&v);
        }));
    }

    drop(ready_tx);
    for _ in 0..waits {
        let _ = ready_rx.recv();
    }
    Running { stop, threads, temp }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_counts_follow_larps_formulas() {
        // This PC: 12 threads, 32 GiB reported as 31.
        assert_eq!(pipeline_workers_for(12, Some(31)), 9);
        assert_eq!(dstorage_workers_for(Some(31), 12), 12);
        // 4 cores / 8 threads, 16 GiB.
        assert_eq!(pipeline_workers_for(8, Some(15)), 4);
        assert_eq!(dstorage_workers_for(Some(15), 8), 4);
        // 4 threads.
        assert_eq!(pipeline_workers_for(4, Some(31)), 3);
        assert_eq!(pipeline_workers_for(2, None), 2);
        assert_eq!(pipeline_workers_for(64, Some(128)), 24);
    }
}
