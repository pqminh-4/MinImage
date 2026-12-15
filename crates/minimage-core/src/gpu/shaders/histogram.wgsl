// GPU 256-bin RGB + Luminance Histogram Compute Shader (wgpu DX12)

struct Params {
    width: u32,
    height: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> pixels: array<u32>;
@group(0) @binding(2) var<storage, read_write> global_bins: array<atomic<u32>, 1024>;

var<workgroup> local_bins: array<atomic<u32>, 1024>;

@compute @workgroup_size(16, 16, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lidx: u32,
) {
    // 256 threads clear 1024 shared bins (4 bins per thread)
    for (var k = 0u; k < 4u; k = k + 1u) {
        let bin_idx = lidx + k * 256u;
        atomicStore(&local_bins[bin_idx], 0u);
    }
    workgroupBarrier();

    if (gid.x < params.width && gid.y < params.height) {
        let idx = gid.y * params.width + gid.x;
        let packed = pixels[idx];
        let r = packed & 0xFFu;
        let g = (packed >> 8u) & 0xFFu;
        let b = (packed >> 16u) & 0xFFu;
        let luma = clamp(u32(round(0.2126 * f32(r) + 0.7152 * f32(g) + 0.0722 * f32(b))), 0u, 255u);

        atomicAdd(&local_bins[r], 1u);
        atomicAdd(&local_bins[256u + g], 1u);
        atomicAdd(&local_bins[512u + b], 1u);
        atomicAdd(&local_bins[768u + luma], 1u);
    }
    workgroupBarrier();

    for (var k = 0u; k < 4u; k = k + 1u) {
        let bin_idx = lidx + k * 256u;
        let count = atomicLoad(&local_bins[bin_idx]);
        if (count > 0u) {
            atomicAdd(&global_bins[bin_idx], count);
        }
    }
}
