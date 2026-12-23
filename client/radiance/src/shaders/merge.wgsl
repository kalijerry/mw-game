// 第三步：从最远一级往回合并。本级没挡住的部分，接上一级同方向四个子格的平均。
override LEVEL: u32 = 0u;

@group(0) @binding(5) var<storage, read> probes: array<vec4<i32>>;
@group(0) @binding(8) var<storage, read_write> bins: array<vec4<u32>>;
@group(0) @binding(11) var<storage, read_write> merged: array<vec4<f32>>;
@group(0) @binding(16) var<storage, read> near: array<u32>;

// 远场每级只存四分之一的项，存的是四个子方向的光乘权重之和与权重之和。
fn start_of(level: u32) -> u32 { return BINS + (level - 1u) * (BINS / 4u); }

// 四个子方向的空间权重相同。每个邻居只取一次，最后一起归一，以免空格拉低亮度。
fn farther(probe: u32, x: vec3<f32>, dir: u32) -> vec4<f32> {
    let up = LEVEL + 1u;
    let p = x / spacing(up) - 0.5;
    let f = p - floor(p);
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, (i >> 2u) & 1u);
        let index = near[probe * 8u + i];
        if (index == NONE) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec3<u32>(1u));
        let weight = w.x * w.y * w.z + 1e-4;
        sum += merged[start_of(up) + index * dirs(LEVEL) + dir] * weight;
    }
    if (sum.a > 0.0) {
        return vec4<f32>(sum.rgb / sum.a, 1.0);
    }
    return vec4<f32>(0.0);
}

fn combined(index: u32, info: vec4<i32>) -> vec4<f32> {
    let at = LEVEL * BINS + index;
    let data = bins[at];
    let count = data.w & 0xffffu;
    let passed = data.w >> 16u;
    var own = vec3<f32>(0.0);
    var through = 1.0;
    if (count > 0u) {
        // 追踪只往已登记的探针写，每格恰有一个合并线程，消费后清零供下帧复用。
        bins[at] = vec4<u32>(0u);
        own = vec3<f32>(data.xyz) / 256.0 / f32(count);
        through = f32(passed) / f32(count);
    }
    var far = vec4<f32>(0.0);
    if (LEVEL + 1u < CASCADES && through > 0.0) {
        let n = dirs(LEVEL);
        let x = (vec3<f32>(info.xyz) + 0.5) * spacing(LEVEL);
        far = farther(first_probe(LEVEL) + index / n, x, index % n);
    }
    // 穿过去的那部分要是远处没有数据，就只按看清的部分算，不能当成一片黑。
    let known = 1.0 - through * (1.0 - far.a);
    return vec4<f32>((own + through * far.rgb) / max(known, 1e-4), known);
}

var<workgroup> block: array<vec4<f32>, 64>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let probe = id.x / dirs(LEVEL);
    let info = probes[first_probe(LEVEL) + probe];
    // 近场一组两个探针，最后一个可能是补位，受光通道需要完整的 32 个方向。
    if (LEVEL == 0u) {
        if (info.w != 0) { merged[id.x] = combined(id.x, info); }
        return;
    }
    // 远场每探针 128 或 512 格，按整组派发。每组正好装 4 或 2 行，2×2 不跨组。
    let v = combined(id.x, info);
    block[lane] = vec4<f32>(v.rgb * v.a, v.a);
    workgroupBarrier();
    let width = grid_of(LEVEL).x;
    let x = lane % width;
    let y = lane / width;
    if (((x | y) & 1u) == 0u) {
        let dest = start_of(LEVEL) + (id.x - lane) / 4u + (y / 2u) * (width / 2u) + x / 2u;
        merged[dest] = block[lane] + block[lane + 1u] + block[lane + width] + block[lane + width + 1u];
    }
}
