// 最远一级没有更远的邻居。每个任务直接消耗一个 2×2 子方向块，写一个压缩方向。
@group(0) @binding(8) var<storage, read_write> bins: array<vec4<u32>>;
@group(0) @binding(11) var<storage, read_write> merged: array<vec4<f32>>;

fn consume(index: u32) -> vec4<f32> {
    let data = bins[index];
    let count = data.w & 0xffffu;
    if (count == 0u) {
        return vec4<f32>(0.0);
    }
    bins[index] = vec4<u32>(0u);
    // 射线上最后一个方向只记录终点，不会记录穿透。
    return vec4<f32>(vec3<f32>(data.xyz) / 256.0 / f32(count), 1.0);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let width = grid_of(2u).x;
    let parent_width = width / 2u;
    // 每个探针恰有 128 个压缩方向，派发不会有补位。
    let first = 2u * BINS + 2u * (id.x % parent_width + id.x / parent_width * width);
    var light = consume(first);
    light += consume(first + 1u);
    light += consume(first + width);
    light += consume(first + width + 1u);
    merged[BINS + BINS / 4u + id.x] = light;
}
