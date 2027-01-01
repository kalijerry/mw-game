// 按本帧的探针数写派发大小，并算好所有探针共用的方向和天光。
@group(0) @binding(4) var<storage, read_write> counters: array<atomic<u32>, 4>;
@group(0) @binding(17) var<storage, read_write> args: array<u32>;
@group(0) @binding(19) var<storage, read_write> terms: FrameTerms;

fn put(slot: u32, items: u32) {
    args[slot * 3u] = (items + 63u) / 64u;
    args[slot * 3u + 1u] = 1u;
    args[slot * 3u + 2u] = 1u;
}

fn dispatch_sizes() {
    var n: array<u32, 3>;
    for (var c = 0u; c < CASCADES; c++) {
        n[c] = min(atomicLoad(&counters[c]), capacity(c));
        // 第 0～2 项：各级合并，最远一级每个任务走四个子方向。
        put(c, n[c] * dirs(c) / select(1u, 4u, c == 2u));
    }
    // 第 3、4 项：查邻居；第 5 项：受光。
    put(3u, n[0]);
    put(4u, n[1]);
    put(5u, n[0]);
    // 第 6 项：保留射线的二维采样顺序。没有任何探针时，射线不会写出结果。
    let stride = u.stride * 8u;
    let rays = (u.size + vec2<u32>(stride - 1u)) / vec2<u32>(stride);
    args[18] = select(0u, rays.x, (n[0] | n[1] | n[2]) != 0u);
    args[19] = rays.y;
    args[20] = max(1u, u.gi.x);
}

// 一个方向格里的平均天光。
fn flat_sky(d: u32) -> vec3<f32> {
    let cell = vec2<u32>(d % 8u, d / 8u) * 2u;
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        sum += sky_from(direction(1u, cell + vec2<u32>(k & 1u, k >> 1u)));
    }
    return sum * 0.25;
}

@compute @workgroup_size(32)
fn main(@builtin(local_invocation_index) lane: u32) {
    if (lane == 0u) {
        dispatch_sizes();
    }
    // 派发大小每帧重算。只有球谐系数变化时才重建方向表。
    if (u.limits.w == 0u) {
        return;
    }
    terms.skies[lane] = vec4<f32>(flat_sky(lane), 0.0);
    terms.directions[lane] = vec4<f32>(direction(0u, vec2<u32>(lane % 8u, lane / 8u)), 0.0);
    if (lane < 6u) {
        terms.axes[lane] = vec4<f32>(sky_on(axis(lane)), 0.0);
    }
}
