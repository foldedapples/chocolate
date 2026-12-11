//! An upscaling when DLSS cannot do it: the colour input's render-size
//! region, sampled bilinearly into the whole output, by a compute pass at the
//! upscaling's place in the title's list.
//!
//! Where DLSS answers the title's upscaler ([`crate::dlss`]) and NGX refuses
//! the feature for the sizes asked, nothing was recorded at the upscaling's
//! place and the output kept its last frame: a frozen picture with a moving
//! interface. This keeps the picture moving, unsharpened and without
//! temporal accumulation, until the sizes change to ones NGX takes.
//!
//! `LARP_UPSCALE_FALLBACK=0` turns it off (back to the frozen picture). The
//! switch is there to compare against while the fallback is new; it goes once
//! the fallback has been seen to run in game.
//!
//! From Darner (tyr0nsur/Darner 57764a64, crates/darner-gpu/src/upscale_fallback.rs,
//! GPL-3.0-or-later), by trustno1-coder. Changed: the switch is `LARP_UPSCALE_FALLBACK`,
//! read once through `larp_core::switch`; the root constants are made by a function of their
//! own ([`constants`]) with tests that need no device; the device test is not taken.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::host::Host;

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=8, b0), DescriptorTable(SRV(t0), UAV(u0)), StaticSampler(s0, filter=FILTER_MIN_MAG_MIP_LINEAR, addressU=TEXTURE_ADDRESS_CLAMP, addressV=TEXTURE_ADDRESS_CLAMP)"
Texture2D<float4> source : register(t0);
RWTexture2D<float4> output : register(u0);
SamplerState smooth_ : register(s0);
cbuffer Sizes : register(b0) {
    float2 scale; // the render region over the source texture
    uint2 size;   // the output
    // Half a texel inside the render region: nothing past it is blended in.
    float2 low;
    float2 high;
};
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void cs(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= size)) return;
    float2 uv = clamp((float2(id.xy) + 0.5) / float2(size) * scale, low, high);
    output[id.xy] = source.SampleLevel(smooth_, uv, 0);
}
"#;

/// Upscalings recorded at once: a slot's two views are written again only
/// after this many more, long after the frame that read them has run.
const RING: u32 = 32;

/// The switch that turns the fallback off.
const SWITCH: &str = "LARP_UPSCALE_FALLBACK";

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    step: u32,
    next: u32,
}
// SAFETY: D3D12 objects are free-threaded; `next` is behind the mutex.
unsafe impl Send for Pass {}

static PASS: Mutex<Option<Pass>> = Mutex::new(None);
static RAN: AtomicU64 = AtomicU64::new(0);

/// Whether the fallback runs: on unless [`SWITCH`] is set to an off word.
fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os(SWITCH).is_none() || larp_core::switch::on(SWITCH))
}

/// Records the pass in place of an upscaling DLSS refused, and says so in
/// the log (the first, then at powers of two). Whether it was recorded.
pub(crate) fn instead_of_dlss(
    list: &ID3D12GraphicsCommandList,
    colour: &ID3D12Resource,
    render: [u32; 2],
    output: &ID3D12Resource,
    size: [u32; 2],
) -> bool {
    if render.contains(&0) || size.contains(&0) || !enabled() {
        return false;
    }
    let Some(host) = crate::host::host_if_initialized() else { return false };
    if !record(host, list, colour, render, output, size) {
        return false;
    }
    let n = RAN.fetch_add(1, Relaxed) + 1;
    if n == 1 || n.is_power_of_two() {
        tracing::info!(
            n,
            ?render,
            ?size,
            "fallback upscaling (bilinear): DLSS took none at these sizes (LARP_UPSCALE_FALLBACK=0 off)"
        );
    }
    true
}

fn compile() -> windows::core::Result<ID3DBlob> {
    let mut code: Option<ID3DBlob> = None;
    // SAFETY: the source and names live through the call.
    unsafe {
        D3DCompile(
            SOURCE.as_ptr().cast(),
            SOURCE.len(),
            s!("upscale_fallback"),
            None,
            None,
            s!("cs"),
            s!("cs_5_1"),
            0,
            0,
            &mut code,
            None,
        )?;
    }
    code.ok_or_else(windows::core::Error::empty)
}

impl Pass {
    fn new(host: &Host) -> windows::core::Result<Pass> {
        let cs = compile()?;
        // SAFETY: the blob's own bytes, alive through the calls.
        unsafe {
            let bytes = std::slice::from_raw_parts(cs.GetBufferPointer().cast::<u8>(), cs.GetBufferSize());
            let root: ID3D12RootSignature = host.device.CreateRootSignature(0, bytes)?;
            let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.GetBufferPointer(), BytecodeLength: cs.GetBufferSize() },
                ..Default::default()
            };
            let pso = host.device.CreateComputePipelineState(&desc)?;
            let views = host.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 2 * RING,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            let step = host.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            Ok(Pass { root, pso, views, step, next: 0 })
        }
    }
}

/// The typed format a texture is read and written as here: its own, or its
/// typeless family's, among those a compute shader can store to without an
/// extra format check. `None` for others (and sRGB, which takes no UAV).
fn store_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match format.0 {
        1 | 2 => DXGI_FORMAT_R32G32B32A32_FLOAT,
        9 | 10 => DXGI_FORMAT_R16G16B16A16_FLOAT,
        23 | 24 => DXGI_FORMAT_R10G10B10A2_UNORM,
        26 => DXGI_FORMAT_R11G11B10_FLOAT,
        27 | 28 => DXGI_FORMAT_R8G8B8A8_UNORM,
        _ => return None,
    })
}

/// The format the colour input is read as (any shader-readable one).
fn read_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    store_format(format).or(match format.0 {
        29 | 87 | 91 => Some(format),
        90 => Some(DXGI_FORMAT_B8G8R8A8_UNORM),
        _ => None,
    })
}

/// The pass's root constants (`Sizes` in [`SOURCE`]) and the output size
/// dispatched: the `render` region of a `source`-sized texture stretched over
/// `size` of an `output`-sized one (`size` held to the output).
fn constants(render: [u32; 2], source: [u32; 2], size: [u32; 2], output: [u32; 2]) -> ([u32; 8], [u32; 2]) {
    let size = [size[0].min(output[0]), size[1].min(output[1])];
    let texels = source.map(|t| t as f32);
    let scale = [0, 1].map(|i| (render[i] as f32 / texels[i]).clamp(0.0, 1.0));
    let low = texels.map(|t| 0.5 / t);
    let high = [0, 1].map(|i| ((render[i] as f32 - 0.5) / texels[i]).max(low[i]));
    let words = [
        scale[0].to_bits(),
        scale[1].to_bits(),
        size[0],
        size[1],
        low[0].to_bits(),
        low[1].to_bits(),
        high[0].to_bits(),
        high[1].to_bits(),
    ];
    (words, size)
}

/// Records the pass into `list`: `source` (in a shader-readable state) at
/// `render` of its size, into all of `output` (in the unordered access
/// state), at `size`. Whether it was recorded.
fn record(
    host: &Host,
    list: &ID3D12GraphicsCommandList,
    source: &ID3D12Resource,
    render: [u32; 2],
    output: &ID3D12Resource,
    size: [u32; 2],
) -> bool {
    // SAFETY: live resources.
    let (s, o) = unsafe { (source.GetDesc(), output.GetDesc()) };
    let (Some(read), Some(store)) = (read_format(s.Format), store_format(o.Format)) else {
        return false;
    };
    if s.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || o.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || o.Flags & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS != D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
    {
        return false;
    }
    let mut pass = PASS.lock().unwrap_or_else(|e| e.into_inner());
    if pass.is_none() {
        match Pass::new(host) {
            Ok(p) => *pass = Some(p),
            Err(e) => {
                tracing::warn!(error = %e, "fallback upscaling: the pass was not made");
                return false;
            }
        }
    }
    let Some(p) = pass.as_mut() else { return false };
    let slot = p.next % RING;
    p.next = p.next.wrapping_add(1);
    let (constants, size) = constants(
        render,
        [s.Width as u32, s.Height],
        size,
        [o.Width as u32, o.Height],
    );
    // SAFETY: an open list, live resources, a slot no frame in flight reads.
    unsafe {
        let cpu = p.views.GetCPUDescriptorHandleForHeapStart();
        let gpu = p.views.GetGPUDescriptorHandleForHeapStart();
        let at = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + ((2 * slot + i) * p.step) as usize };
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: read,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
        };
        host.device.CreateShaderResourceView(source, Some(&srv), at(0));
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: store,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
        };
        host.device.CreateUnorderedAccessView(output, None, Some(&uav), at(1));
        list.SetDescriptorHeaps(&[Some(p.views.clone())]);
        list.SetComputeRootSignature(&p.root);
        list.SetPipelineState(&p.pso);
        list.SetComputeRoot32BitConstants(0, 8, constants.as_ptr().cast(), 0);
        list.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu.ptr + u64::from(2 * slot * p.step) });
        list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        // What reads the output next sees all of it.
        list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::transmute_copy(output) }),
            },
        }]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(bits: u32) -> f32 {
        f32::from_bits(bits)
    }

    /// Half of a 4 x 2 source over a 4 x 2 output: the region is half the
    /// texture across, all of it down, and the sample is held half a texel
    /// inside the region at both ends.
    #[test]
    fn the_render_region_is_stretched_over_the_output() {
        let (c, size) = constants([2, 2], [4, 2], [4, 2], [4, 2]);
        assert_eq!(size, [4, 2]);
        assert_eq!([f(c[0]), f(c[1])], [0.5, 1.0]);
        assert_eq!([c[2], c[3]], [4, 2]);
        assert_eq!([f(c[4]), f(c[5])], [0.125, 0.25]);
        assert_eq!([f(c[6]), f(c[7])], [0.375, 0.75]);
    }

    /// The size asked is held to the output's, and a render region larger
    /// than its texture reads no more than the texture.
    #[test]
    fn sizes_are_held_to_the_textures() {
        let (c, size) = constants([8, 8], [4, 4], [3840, 2160], [1920, 1080]);
        assert_eq!(size, [1920, 1080]);
        assert_eq!([c[2], c[3]], [1920, 1080]);
        assert_eq!([f(c[0]), f(c[1])], [1.0, 1.0]);
        // A one-texel region: the low and high bounds meet.
        let (c, _) = constants([1, 1], [4, 4], [8, 8], [8, 8]);
        assert_eq!(f(c[6]), f(c[4]));
    }

    /// Typeless and sRGB inputs are read as their typed family; sRGB is
    /// never stored to (it takes no UAV).
    #[test]
    fn formats_read_and_stored() {
        assert_eq!(store_format(DXGI_FORMAT_R16G16B16A16_TYPELESS), Some(DXGI_FORMAT_R16G16B16A16_FLOAT));
        assert_eq!(store_format(DXGI_FORMAT_R8G8B8A8_TYPELESS), Some(DXGI_FORMAT_R8G8B8A8_UNORM));
        assert_eq!(store_format(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB), None);
        assert_eq!(read_format(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB), Some(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB));
        assert_eq!(read_format(DXGI_FORMAT_B8G8R8A8_TYPELESS), Some(DXGI_FORMAT_B8G8R8A8_UNORM));
        assert_eq!(read_format(DXGI_FORMAT_D32_FLOAT), None);
    }
}
