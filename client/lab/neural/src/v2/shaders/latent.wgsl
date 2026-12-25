// V2 递归 8 通道半精度潜在时域状态更新（运行于 1/2 渲染分辨率）。
// 前面拼上：FEAT_GROUPS（dec2 输出通道/4）。
struct Frame {
    render: vec2<u32>,
    display: vec2<u32>,
    half_size: vec2<u32>,
    jitter: vec2<f32>,
    near: f32,
    far: f32,
    reset: u32,
    pad: u32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> feat: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read> motion_buf: array<u32>;
@group(0) @binding(4) var<storage, read> latent_prev: array<vec2<u32>>;
@group(0) @binding(5) var<storage, read_write> latent_next: array<vec2<u32>>;

fn unpack_v(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

fn latent_texel(p: vec2<u32>, g: u32) -> vec4<f32> {
    return unpack_v(latent_prev[(p.y * frame.half_size.x + p.x) * 2u + g]);
}

fn sample_latent(point: vec2<f32>, g: u32) -> vec4<f32> {
    let max_p = vec2<f32>(frame.half_size) - 1.;
    let at = clamp(point - 0.5, vec2(0.), max_p);
    let base = vec2<u32>(floor(at));
    let next = min(base + 1u, frame.half_size - 1u);
    let f = at - floor(at);
    let top = mix(latent_texel(vec2(base.x, base.y), g), latent_texel(vec2(next.x, base.y), g), f.x);
    let bot = mix(latent_texel(vec2(base.x, next.y), g), latent_texel(vec2(next.x, next.y), g), f.x);
    return mix(top, bot, f.y);
}

fn motion_half(p: vec2<u32>) -> vec2<f32> {
    // 平均 2×2 渲染像素运动并换算到 1/2 分辨率坐标。
    let base = p * 2u;
    var sum = vec2(0.);
    for (var dy = 0u; dy < 2u; dy++) {
        for (var dx = 0u; dx < 2u; dx++) {
            let q = min(base + vec2(dx, dy), frame.render - 1u);
            sum += unpack2x16float(motion_buf[q.y * frame.render.x + q.x]);
        }
    }
    return sum * 0.25 * (vec2<f32>(frame.half_size) / vec2<f32>(frame.render));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.half_size) { return; }
    var prev_l: array<vec4<f32>, 2>;
    if frame.reset != 0u {
        prev_l[0] = vec4(0.);
        prev_l[1] = vec4(0.);
    } else {
        let pt = vec2<f32>(id.xy) + 0.5 + motion_half(id.xy);
        prev_l[0] = sample_latent(pt, 0u);
        prev_l[1] = sample_latent(pt, 1u);
    }
    // 输出 4 组：前 2 组为候选值，后 2 组为更新门。
    var acc: array<vec4<f32>, 4>;
    for (var o = 0u; o < 4u; o++) { acc[o] = weights[o]; }
    var at = 4u;
    let base = (id.y * frame.half_size.x + id.x) * FEAT_GROUPS;
    for (var g = 0u; g < FEAT_GROUPS + 2u; g++) {
        var v: vec4<f32>;
        if g < FEAT_GROUPS {
            v = unpack_v(feat[base + g]);
        } else {
            v = prev_l[g - FEAT_GROUPS];
        }
        for (var o = 0u; o < 4u; o++) {
            acc[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
    }
    let out_base = (id.y * frame.half_size.x + id.x) * 2u;
    for (var g = 0u; g < 2u; g++) {
        let cand = tanh(clamp(acc[g], vec4(-10.), vec4(10.)));
        let gate = vec4<f32>(1.) / (vec4<f32>(1.) + exp(-clamp(acc[g + 2u], vec4(-20.), vec4(20.))));
        let next_v = mix(prev_l[g], cand, gate);
        latent_next[out_base + g] = vec2<u32>(pack2x16float(next_v.xy), pack2x16float(next_v.zw));
    }
}
