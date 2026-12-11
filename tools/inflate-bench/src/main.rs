//! zlib-rs (Chocolate's inflate today) vs libdeflate, whole buffers with a
//! known output size, on synthetic data shaped like streamed assets: BC1-like
//! 8-byte blocks with smooth endpoints and noisy indices, mesh-like f32
//! vertex runs, and sparse/zero-heavy buffers. No game data.

use std::time::Instant;

fn rng(seed: &mut u64) -> u64 { *seed ^= *seed << 13; *seed ^= *seed >> 7; *seed ^= *seed << 17; *seed }

fn bc_like(n: usize, seed: &mut u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(n);
    let mut c = 0x7bcfu16;
    while v.len() < n {
        c = c.wrapping_add((rng(seed) % 5) as u16);
        v.extend_from_slice(&c.to_le_bytes());
        v.extend_from_slice(&c.wrapping_add(0x0841).to_le_bytes());
        let idx = rng(seed) as u32 & if rng(seed) % 4 == 0 { 0xffff_ffff } else { 0x5555_5555 };
        v.extend_from_slice(&idx.to_le_bytes());
    }
    v.truncate(n); v
}
fn mesh_like(n: usize, seed: &mut u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(n);
    let mut p = [0f32; 3];
    while v.len() < n {
        for x in &mut p { *x += ((rng(seed) % 1000) as f32 - 500.0) * 0.001; v.extend_from_slice(&x.to_le_bytes()); }
        v.extend_from_slice(&[0, 0, 0x80, 0x3f]); // w = 1.0
    }
    v.truncate(n); v
}
fn sparse(n: usize, seed: &mut u64) -> Vec<u8> {
    (0..n).map(|_| if rng(seed) % 16 == 0 { rng(seed) as u8 } else { 0 }).collect()
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut c = libdeflater::Compressor::new(libdeflater::CompressionLvl::new(9).unwrap());
    let mut out = vec![0; c.zlib_compress_bound(data.len())];
    let n = c.zlib_compress(data, &mut out).unwrap();
    out.truncate(n); out
}

/// Chocolate's `dstorage::inflate_into` loop, as it is.
fn zlib_rs_inflate(state: &mut zlib_rs::Inflate, source: &[u8], out: &mut [u8]) -> usize {
    state.reset(true);
    let (mut in_pos, mut out_pos) = (0usize, 0usize);
    loop {
        match state.decompress(&source[in_pos..], &mut out[out_pos..], zlib_rs::InflateFlush::NoFlush) {
            Ok(zlib_rs::Status::StreamEnd) => break,
            Ok(zlib_rs::Status::Ok) => {
                let (i, o) = (state.total_in() as usize, state.total_out() as usize);
                assert!(i != in_pos || o != out_pos, "stuck");
                in_pos = i;
                out_pos = o;
            }
            other => panic!("{other:?}"),
        }
    }
    state.total_out() as usize
}

fn time(mut f: impl FnMut() -> usize, bytes: usize) -> f64 {
    let reps = (256 << 20) / bytes.max(1);
    let mut best = f64::MAX;
    for _ in 0..5 {
        let t = Instant::now();
        for _ in 0..reps { std::hint::black_box(f()); }
        best = best.min(t.elapsed().as_secs_f64());
    }
    (reps * bytes) as f64 / best / 1e9
}

fn main() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    println!("{:<8} {:>8} {:>7} {:>11} {:>12} {:>7}", "data", "size", "ratio", "zlib-rs GB/s", "libdeflate GB/s", "speedup");
    for (name, make) in [("bc", bc_like as fn(usize, &mut u64) -> Vec<u8>), ("mesh", mesh_like), ("sparse", sparse)] {
        for size in [64 << 10, 256 << 10, 1 << 20, 4 << 20] {
            let data = make(size, &mut seed);
            let packed = compress(&data);
            let mut out = vec![0u8; size];
            let mut state = zlib_rs::Inflate::new(true, 15);
            assert_eq!(zlib_rs_inflate(&mut state, &packed, &mut out), size);
            assert_eq!(out, data);
            let mut d = libdeflater::Decompressor::new();
            assert_eq!(d.zlib_decompress(&packed, &mut out).unwrap(), size);
            assert_eq!(out, data);
            let a = time(|| zlib_rs_inflate(&mut state, &packed, &mut out), size);
            let b = time(|| d.zlib_decompress(&packed, &mut out).unwrap(), size);
            println!("{:<8} {:>7}K {:>7.2} {:>11.2} {:>12.2} {:>6.2}x", name, size >> 10, size as f64 / packed.len() as f64, a, b, b / a);
        }
    }
}
