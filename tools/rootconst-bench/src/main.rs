//! What does sending only the changed span of a root-constant block save on
//! the CPU? `crates/larp-gpu/src/draw.rs` `Sent::constants` keeps the words
//! a list was last given per parameter; stock larp skips an equal block and
//! sends a changed one whole, and the port of skuza-oss/vodka@9ac7af7 sends
//! words `lo..=hi` only (`changed_span`). This records both into a real
//! direct command list on the default adapter and times the calls.
//!
//! Only the CPU side is measured: the host driver's recording cost, plus our
//! compare and copy for the span. The smaller command stream may also cost
//! the GPU's front end less; that needs a game run (`docs/BENCHMARKING.md`).
//!
//! `rootconst-bench [calls-per-trial]`

use std::time::Instant;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

/// The same as `draw.rs` `changed_span`.
fn changed_span(had: &[u32], values: &[u32]) -> Option<(usize, usize)> {
    let lo = had.iter().zip(values).position(|(a, b)| a != b)?;
    let hi = had.iter().zip(values).rposition(|(a, b)| a != b)?;
    Some((lo, hi))
}

struct Rig {
    alloc: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    root: ID3D12RootSignature,
}

fn rig(device: &ID3D12Device, words: u32) -> Rig {
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
        Anonymous: D3D12_ROOT_PARAMETER_0 {
            Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: words },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: 1,
        pParameters: &param,
        NumStaticSamplers: 0,
        pStaticSamplers: std::ptr::null(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };
    let mut blob = None;
    // SAFETY: a valid description; the blob outlives its use below.
    unsafe {
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None).expect("serialize");
        let blob = blob.expect("root signature blob");
        let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
        let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes).expect("root signature");
        let alloc: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).expect("allocator");
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None).expect("list");
        Rig { alloc, list, root }
    }
}

/// Ns per call over `calls` sets of a `words`-word block whose `changed`
/// words starting at `at` differ from the last call's.
fn trial(rig: &Rig, words: usize, changed: usize, at: usize, calls: usize, span: bool) -> f64 {
    // SAFETY: the list was closed or is new; reset with its own allocator.
    unsafe {
        rig.list.Close().ok();
        rig.alloc.Reset().expect("allocator reset");
        rig.list.Reset(&rig.alloc, None).expect("list reset");
        rig.list.SetGraphicsRootSignature(&rig.root);
    }
    let mut had = vec![0u32; words];
    let mut values = vec![0u32; words];
    // SAFETY: `values` holds `words` words, the parameter's size.
    unsafe { rig.list.SetGraphicsRoot32BitConstants(0, words as u32, values.as_ptr().cast(), 0) };
    let start = Instant::now();
    for i in 0..calls {
        for w in &mut values[at..at + changed] {
            *w = w.wrapping_add(1 + i as u32);
        }
        if span {
            if let Some((lo, hi)) = changed_span(&had, &values) {
                had[lo..=hi].copy_from_slice(&values[lo..=hi]);
                // SAFETY: `lo..=hi` lies within the parameter.
                unsafe {
                    rig.list.SetGraphicsRoot32BitConstants(
                        0,
                        (hi - lo + 1) as u32,
                        values[lo..].as_ptr().cast(),
                        lo as u32,
                    )
                };
            }
        } else {
            // Stock: an equal block is skipped (the compare), a changed one sent whole.
            if had != values {
                had.copy_from_slice(&values);
                // SAFETY: as above.
                unsafe { rig.list.SetGraphicsRoot32BitConstants(0, words as u32, values.as_ptr().cast(), 0) };
            }
        }
    }
    let ns = start.elapsed().as_nanos() as f64 / calls as f64;
    std::hint::black_box(&had);
    ns
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let calls: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20_000);
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: plain device creation on the default adapter.
    unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device) }.expect("D3D12 device");
    let device = device.expect("device");
    // SAFETY: a live device.
    let luid = unsafe { device.GetAdapterLuid() };
    println!("device on adapter LUID {:08x}:{:08x}; {calls} calls per trial, median of 9 trials", luid.HighPart, luid.LowPart);
    println!("{:>6} {:>8} {:>6} {:>12} {:>12} {:>8}", "words", "changed", "at", "whole ns", "span ns", "saved");
    for words in [8usize, 16, 32, 60] {
        let r = rig(&device, words as u32);
        for (changed, at) in [(1usize, words / 2), (4, 0), (words / 2, words / 4), (words, 0)] {
            let changed = changed.min(words);
            // Warm both paths, then alternate trials so drift hits both.
            trial(&r, words, changed, at, calls, false);
            trial(&r, words, changed, at, calls, true);
            let (mut whole, mut span) = (Vec::new(), Vec::new());
            for _ in 0..9 {
                whole.push(trial(&r, words, changed, at, calls, false));
                span.push(trial(&r, words, changed, at, calls, true));
            }
            let (w, s) = (median(whole), median(span));
            println!("{words:>6} {changed:>8} {at:>6} {w:>12.1} {s:>12.1} {:>7.0}%", 100.0 * (w - s) / w);
        }
        // SAFETY: done with this list.
        unsafe { r.list.Close().ok() };
    }
    let _ = device.cast::<ID3D12Device>();
}
