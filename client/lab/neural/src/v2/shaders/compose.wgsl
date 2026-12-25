// V2 逐像素输出头与合成（渲染分辨率）：双线性上采样 1/2 潜在骨干特征 + 本像素精确局部线索 -> 1×1 head。
// 前面拼上：FEAT_GROUPS（b/4）、HEAD_IN_GROUPS（补齐到 4 的倍数）、OUT_HEAD（11 或 12）。
@group(0) @binding(3) var reactive: texture_2d<f32>;
@group(0) @binding(4) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> backbone: array<vec2<u32>>;
@group(0) @binding(6) var<storage, read> motion_buf: array<u32>;
@group(0) @binding(7) var<storage, read> depth_pair: array<u32>;
@group(0) @binding(8) var<storage, read> history_prev: array<u32>;
@group(0) @binding(9) var<storage, read_write> history_next: array<u32>;
@group(0) @binding(10) var result: texture_storage_2d<rgba16float, write>;
// correct 模式额外绑定 binding(11) general。

fn moved(p: vec2<i32>) -> vec2<f32> {
    let q = clamp(p, vec2(0), vec2<i32>(frame.render) - 1);
    return unpack2x16float(motion_buf[u32(q.y) * frame.render.x + u32(q.x)]);
}

fn motion_at(p: vec2<u32>) -> vec2<f32> {
    let at = clamp((vec2<f32>(p) + 0.5) * 0.5 - 0.5, vec2(0.), vec2<f32>(frame.render) - 1.);
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    let top = mix(moved(base), moved(base + vec2(1, 0)), f.x);
    let bot = mix(moved(base + vec2(0, 1)), moved(base + vec2(1, 1)), f.x);
    return mix(top, bot, f.y);
}

fn warp_history(point: vec2<f32>) -> vec3<f32> {
    let stride = frame.render.x * 2u;
    let limit = vec2<i32>(frame.render) * 2 - 1;
    let at = point - 0.5;
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    var sum = vec3(0.);
    for (var y = -1; y <= 2; y++) {
        let wy = cubic_weight(f32(y) - f.y);
        for (var x = -1; x <= 2; x++) {
            let p = clamp(base + vec2(x, y), vec2(0), limit);
            let c = unpack_rgb10(history_prev[u32(p.y) * stride + u32(p.x)]);
            sum += c * (cubic_weight(f32(x) - f.x) * wy);
        }
    }
    return clamp(sum, vec3(0.), vec3(1.));
}

fn old_depth(point: vec2<f32>) -> f32 {
    let at = clamp(point - 0.5, vec2(0.), vec2<f32>(frame.render) - 1.);
    let base = vec2<u32>(floor(at));
    let next = min(base + 1u, frame.render - 1u);
    let f = at - floor(at);
    let row = frame.render.x;
    let d00 = decode_log16(depth_pair[base.y * row + base.x]);
    let d10 = decode_log16(depth_pair[base.y * row + next.x]);
    let d01 = decode_log16(depth_pair[next.y * row + base.x]);
    let d11 = decode_log16(depth_pair[next.y * row + next.x]);
    return mix(mix(d00, d10, f.x), mix(d01, d11, f.x), f.y);
}

fn bb_texel(p: vec2<u32>, g: u32) -> vec4<f32> {
    return unpack_f16x4(backbone[(p.y * frame.half_size.x + p.x) * FEAT_GROUPS + g]);
}

fn sample_bb(point: vec2<f32>, g: u32) -> vec4<f32> {
    let max_p = vec2<f32>(frame.half_size) - 1.;
    let at = clamp(point - 0.5, vec2(0.), max_p);
    let base = vec2<u32>(floor(at));
    let next = min(base + 1u, frame.half_size - 1u);
    let f = at - floor(at);
    let top = mix(bb_texel(vec2(base.x, base.y), g), bb_texel(vec2(next.x, base.y), g), f.x);
    let bot = mix(bb_texel(vec2(base.x, next.y), g), bb_texel(vec2(next.x, next.y), g), f.x);
    return mix(top, bot, f.y);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.render) { return; }
    let here = vec2<i32>(id.xy);
    let pixel = id.y * frame.render.x + id.x;
    let center = low(here);
    var near: array<vec3<f32>, 9>;
    for (var t = 0u; t < 9u; t++) {
        near[t] = low(here + vec2(i32(t % 3u) - 1, i32(t / 3u) - 1));
    }
    var past_arr: array<vec3<f32>, 4>;
    var hin: array<f32, 60>;
    for (var i = 0u; i < 60u; i++) { hin[i] = 0.; }
    let bb_pt = (vec2<f32>(id.xy) + 0.5) * (vec2<f32>(frame.half_size) / vec2<f32>(frame.render));
    for (var g = 0u; g < FEAT_GROUPS; g++) {
        let v = sample_bb(bb_pt, g);
        hin[g * 4u] = v.x;
        hin[g * 4u + 1u] = v.y;
        hin[g * 4u + 2u] = v.z;
        hin[g * 4u + 3u] = v.w;
    }
    let off = FEAT_GROUPS * 4u;
    for (var s = 0u; s < 4u; s++) {
        let out_p = id.xy * 2u + vec2(s % 2u, s / 2u);
        var past = vec3(0.);
        if frame.reset != 0u {
            var total = 0.;
            for (var t = 0u; t < 9u; t++) {
                let w = exp(prior(s, t));
                past += near[t] * w;
                total += w;
            }
            past /= total;
        } else {
            past = warp_history(vec2<f32>(out_p) + 0.5 + motion_at(out_p) * 2.);
        }
        past_arr[s] = past;
        let diff = (past - center) * 4.;
        hin[off + s] = diff.r;
        hin[off + 4u + s] = diff.g;
        hin[off + 8u + s] = diff.b;
    }
    let m = unpack2x16float(motion_buf[pixel]);
    let z = decode_log16(depth_pair[pixel] >> 16u);
    var gone = 1.;
    if frame.reset == 0u {
        let before = old_depth(vec2<f32>(id.xy) + 0.5 + m);
        gone = clamp(abs(z - before) / max(z, 1e-3) * 10., 0., 1.);
    }
    hin[off + 12u] = gone;
    hin[off + 13u] = textureLoad(reactive, here, 0).x;
    hin[off + 14u] = clamp(length(m) / 4., 0., 1.);
    FILL_HEAD_GENERAL

    var head: array<vec4<f32>, OUT_HEAD>;
    for (var o = 0u; o < OUT_HEAD; o++) { head[o] = weights[o]; }
    var at = OUT_HEAD;
    for (var g = 0u; g < HEAD_IN_GROUPS; g++) {
        let v = vec4<f32>(hin[g * 4u], hin[g * 4u + 1u], hin[g * 4u + 2u], hin[g * 4u + 3u]);
        for (var o = 0u; o < OUT_HEAD; o++) {
            head[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
    }
    let stride = frame.render.x * 2u;
    let inv_exp = 1. / textureLoad(exposure, vec2(0), 0).x;
    for (var s = 0u; s < 4u; s++) {
        var logits: array<f32, 9>;
        var top = -1e30;
        for (var t = 0u; t < 9u; t++) {
            let k = s * 9u + t;
            logits[t] = head[k / 4u][k % 4u] + prior(s, t);
            top = max(top, logits[t]);
        }
        var current = vec3(0.);
        var total = 0.;
        for (var t = 0u; t < 9u; t++) {
            let w = exp(logits[t] - top);
            current += near[t] * w;
            total += w;
        }
        current /= total;
        let out_p = id.xy * 2u + vec2(s % 2u, s / 2u);
        let past = past_arr[s];
        var y = vec3(0.);
        COMPOSE_BLEND
        history_next[out_p.y * stride + out_p.x] = pack_rgb10(y);
        if all(out_p < frame.display) {
            let zout = min(pow(max(y, vec3(0.)), vec3(2.2)), vec3(0.999));
            textureStore(result, out_p, vec4(zout / (1. - zout) * inv_exp, 1.));
        }
    }
}
