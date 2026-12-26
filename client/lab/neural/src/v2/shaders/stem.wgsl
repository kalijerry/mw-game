// V2 融合入口（1/2 渲染分辨率）：对每个 2×2 渲染像素块求特征均值，并拼接 8 通道递归潜在状态后做 1×1 投影。
// 前面拼上：OUT（输出组数）、IN_GROUPS（补齐到 4 的倍数的输入组数）。
@group(0) @binding(3) var reactive: texture_2d<f32>;
@group(0) @binding(4) var<storage, read> history_prev: array<u32>;
@group(0) @binding(5) var<storage, read> motion_buf: array<u32>;
@group(0) @binding(6) var<storage, read> depth_pair: array<u32>;
@group(0) @binding(7) var<storage, read> latent_prev: array<vec2<u32>>;
@group(0) @binding(8) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(9) var<storage, read_write> out_buf: array<vec2<u32>>;
// correct 模式额外绑定 binding(10) general。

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

fn latent_texel(p: vec2<u32>, g: u32) -> vec4<f32> {
    return unpack_f16x4(latent_prev[(p.y * frame.half_size.x + p.x) * 2u + g]);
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

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.half_size) { return; }
    var x: array<f32, 44>;
    for (var i = 0u; i < 44u; i++) { x[i] = 0.; }
    var m_sum = vec2(0.);
    for (var dy = 0u; dy < 2u; dy++) {
        for (var dx = 0u; dx < 2u; dx++) {
            let rp = id.xy * 2u + vec2(dx, dy);
            let here = vec2<i32>(rp);
            let ridx = rp.y * frame.render.x + rp.x;
            // 只有历史失效时才用 3×3 邻域重建初始颜色。正常帧只需中心样本。
            var center: vec3<f32>;
            var near: array<vec3<f32>, 9>;
            if frame.reset != 0u {
                for (var t = 0u; t < 9u; t++) {
                    near[t] = low(here + vec2(i32(t % 3u) - 1, i32(t / 3u) - 1));
                }
                center = near[4];
            } else {
                center = low(here);
            }
            for (var s = 0u; s < 4u; s++) {
                let out_p = rp * 2u + vec2(s % 2u, s / 2u);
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
                let diff = (past - center) * 4.;
                x[3u + s] += diff.r * 0.25;
                x[7u + s] += diff.g * 0.25;
                x[11u + s] += diff.b * 0.25;
            }
            let m = unpack2x16float(motion_buf[ridx]);
            m_sum += m;
            let z = decode_log16(depth_pair[ridx] >> 16u);
            var gone = 1.;
            if frame.reset == 0u {
                let before = old_depth(vec2<f32>(rp) + 0.5 + m);
                gone = clamp(abs(z - before) / max(z, 1e-3) * 10., 0., 1.);
            }
            x[0] += center.r * 0.25;
            x[1] += center.g * 0.25;
            x[2] += center.b * 0.25;
            x[15] += (log(max(z, 0.05)) / 6.) * 0.25;
            x[16] += gone * 0.25;
            x[17] += textureLoad(reactive, here, 0).x * 0.25;
            x[18] += clamp(length(m) / 4., 0., 1.) * 0.25;
            x[19] += frame.jitter.x * 0.25;
            x[20] += frame.jitter.y * 0.25;
            FILL_GENERAL
        }
    }
    var cursor = BASE_CH;
    let m_half = (m_sum * 0.25) * (vec2<f32>(frame.half_size) / vec2<f32>(frame.render));
    let half_pt = vec2<f32>(id.xy) + 0.5 + m_half;
    for (var g = 0u; g < 2u; g++) {
        var lv = vec4(0.);
        if frame.reset == 0u { lv = sample_latent(half_pt, g); }
        x[cursor] = lv.x;
        x[cursor + 1u] = lv.y;
        x[cursor + 2u] = lv.z;
        x[cursor + 3u] = lv.w;
        cursor += 4u;
    }
    var acc: array<vec4<f32>, OUT>;
    for (var o = 0u; o < OUT; o++) { acc[o] = weights[o]; }
    var at = OUT;
    for (var g = 0u; g < IN_GROUPS; g++) {
        let v = vec4<f32>(x[g * 4u], x[g * 4u + 1u], x[g * 4u + 2u], x[g * 4u + 3u]);
        for (var o = 0u; o < OUT; o++) {
            acc[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
    }
    let out_base = (id.y * frame.half_size.x + id.x) * OUT;
    for (var o = 0u; o < OUT; o++) {
        out_buf[out_base + o] = pack_f16x4(max(acc[o], acc[o] * 0.1));
    }
}
