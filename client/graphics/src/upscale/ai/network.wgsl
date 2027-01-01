// 乙路线。每次只绑定一套滤波器。权重的列主序分块与开发工具导出的顺序一致。
struct FilterParams {
    project: array<mat4x4f, 24>,
    project_bias: array<vec4f, 4>,
    spatial: array<vec4f, 36>,
    spatial_bias: array<vec4f, 4>,
    mix_hidden: array<mat4x4f, 16>,
    hidden_bias: array<vec4f, 4>,
    predict: array<mat4x4f, 12>,
    predict_bias: array<vec4f, 3>,
}

struct GateParams {
    hidden: array<vec4f, 20>,
    bias: array<vec4f, 2>,
    project: array<vec4f, 2>,
    offset: vec4f,
}

@group(0) @binding(5) var<uniform> filter_net: FilterParams;
@group(0) @binding(6) var<uniform> gate: GateParams;

struct Candidates {
    a: vec3f, b: vec3f, c: vec3f, d: vec3f,
}

struct PackedColors {
    p: vec2u, q: vec2u, r: vec2u,
}

// 每组输出 8×8 个像素。投影保留两圈，融合保留一圈。候选沿用观测贴图的打包，
// 四项引导只存中心输出，合计 14240 字节，低于设备的 16 KiB 保证值。
var<workgroup> projected: array<array<vec4f, 4>, 144>;
var<workgroup> mixed: array<vec3f, 100>;
var<workgroup> candidates: array<PackedColors, 100>;
var<workgroup> guides: array<vec4f, 64>;

fn nn_activate(x: vec4f) -> vec4f {
    return max(x, 0.12 * x);
}

fn nn_bound(pos: vec2i) -> vec2i {
    return clamp(pos, vec2i(0), vec2i(globals.size.zw) - vec2i(1));
}

fn nn_colors(p: vec4f, q: vec4f, r: vec4f) -> Candidates {
    return Candidates(p.xyz, vec3f(p.w, q.xy), vec3f(q.zw, r.x), r.yzw);
}

// 24 → 16。四种候选先做差分和缩放，统计与引导通道保持原值。
fn nn_project(i: u32, s: Input) {
    let k = nn_colors(s.p, s.q, s.r);
    let b = k.b * 2.0 - vec3f(1.0);
    let c = (k.c - k.b) * 9.0;
    let x = vec4f((k.a - k.b) * 9.0, b.x);
    let y = vec4f(b.yz, c.xy);
    let z = vec4f(c.z, (k.d - k.c) * 12.0);
    for (var j = 0u; j < 4u; j++) {
        let o = 6u * j;
        let v = filter_net.project_bias[j] + filter_net.project[o] * x
            + filter_net.project[o + 1u] * y + filter_net.project[o + 2u] * z
            + filter_net.project[o + 3u] * s.m0 + filter_net.project[o + 4u] * s.m1
            + filter_net.project[o + 5u] * s.m2;
        projected[i][j] = nn_activate(v);
    }
}

// 逐通道 3×3 卷积与逐点混合。每个矩阵块计算四个输出。
fn nn_hidden(center: u32) -> array<vec4f, 4> {
    var depth: array<vec4f, 4>;
    var hidden: array<vec4f, 4>;
    for (var j = 0u; j < 4u; j++) {
        var v = filter_net.spatial_bias[j];
        for (var k = 0u; k < 9u; k++) {
            let pixel = center - 13u + k / 3u * 12u + k % 3u;
            v += projected[pixel][j] * filter_net.spatial[k * 4u + j];
        }
        depth[j] = nn_activate(v);
    }
    for (var j = 0u; j < 4u; j++) {
        var v = filter_net.hidden_bias[j];
        for (var k = 0u; k < 4u; k++) {
            v += filter_net.mix_hidden[j * 4u + k] * depth[k];
        }
        hidden[j] = nn_activate(v);
    }
    return hidden;
}

fn nn_block(hidden: array<vec4f, 4>, j: u32) -> vec4f {
    var v = filter_net.predict_bias[j];
    for (var k = 0u; k < 4u; k++) {
        v += filter_net.predict[j * 4u + k] * hidden[k];
    }
    return v;
}

fn nn_mix(origin: vec2i, at: vec2u) -> array<vec4f, 4> {
    // 先夹住输出中心，再取其邻域。两层分别复制边缘，角点也保持相同规则。
    let pos = origin + vec2i(at) - vec2i(1);
    let local = vec2u(nn_bound(pos) - origin + vec2i(2));
    let hidden = nn_hidden(local.y * 12u + local.x);
    let v = nn_block(hidden, 0u);
    let peak = max(max(v.x, v.y), max(v.z, v.w));
    let ex = exp(v - vec4f(peak));
    let p = ex / dot(ex, vec4f(1.0));
    let i = at.y * 10u + at.x;
    let s = candidates[i];
    let c = nn_colors(unpack4(s.p), unpack4(s.q), unpack4(s.r));
    mixed[i] = p.x * c.a + p.y * c.b + p.z * c.c + p.w * c.d;
    return hidden;
}

fn nn_mean(v: vec3f) -> f32 {
    return (v.x + v.y + v.z) / 3.0;
}

fn nn_expose(color: vec3f, scale: f32) -> vec3f {
    let x = pow(color, vec3f(2.2));
    let seen = x * scale / (vec3f(1.0) + x * (scale - 1.0));
    return pow(seen, vec3f(1.0 / 2.2));
}

// 静止时把像素差异与当前观测的不确定度比较，遮挡和高反应区域限制历史权重。
fn nn_still(guide: vec4f, current: vec3f, rgb: vec3f, old: Previous) -> vec3f {
    let prev = nn_expose(clamp(old.rgb, vec3f(1e-7), vec3f(1.0)), ratio());
    let speed = max(guide.x, old.guides.x);
    let reaction = max(guide.y, old.guides.y);
    let delta = abs(rgb - prev);
    let peak = max(delta.x, max(delta.y, delta.z));
    let now = nn_mean(abs(current - rgb));
    let prior = nn_mean(abs(current - prev));
    let sigma = 0.005 + (guide.w * 0.20 + now * 0.25) * guide.z;
    let key = array<f32, 10>(
        speed * 12.0, reaction, guide.z, guide.w * 3.0, peak * 24.0,
        nn_mean(delta) / sigma, now * 16.0, prior * 16.0, nn_mean(rgb), 2.0 / f32(globals.state.y)
    );
    var a = gate.bias[0];
    var b = gate.bias[1];
    for (var i = 0u; i < 10u; i++) {
        let value = min(key[i], 3.0);
        a += gate.hidden[i] * value;
        b += gate.hidden[i + 10u] * value;
    }
    let logit = dot(max(a, 0.1 * a), gate.project[0])
              + dot(max(b, 0.1 * b), gate.project[1]) + gate.offset.x;
    let trust = 1.0 / (1.0 + exp(-logit));
    let limit = min(2.0 - reaction * 2.0, 1.65 - speed * 5.0);
    let cap = clamp(min(limit, 1.75 - peak * 7.0), 0.0, 0.995);
    return rgb + (prev - rgb) * (trust * cap);
}

// 走动时只在局部运动和颜色变化都小的地方沿用前一帧同位置的颜色。
fn nn_walking(rgb: vec3f, confidence: f32, old: Previous) -> vec3f {
    var prev = old.rgb;
    let scale = ratio();
    if scale != 1.0 {
        prev = nn_expose(prev, scale);
    }
    let delta = abs(prev - rgb);
    let relative = max(delta.x, max(delta.y, delta.z)) / 0.095;
    let share = 0.68 * min(confidence, old.confidence) / (1.0 + relative * relative);
    return rgb + (prev - rgb) * share;
}

fn nn_finish(i: u32, guide: vec4f, current: vec3f, color: vec3f) {
    var rgb = color;
    var confidence = 0.0;
    if globals.state.z != 0u {
        confidence = clamp(1.0 - guide.x * 19.0, 0.0, 1.0) * (1.0 - guide.y);
        if globals.state.y > 0u {
            rgb = nn_walking(color, confidence, previous(i));
        }
    } else if globals.state.y > 0u {
        rgb = nn_still(guide, current, color, previous(i));
    }
    save(i, rgb, confidence, guide.xy);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let origin = vec2i(group.xy * 8u);
    for (var i = lane; i < 144u; i += 64u) {
        let offset = vec2i(vec2u(i % 12u, i / 12u)) - vec2i(2);
        let pos = nn_bound(origin + offset);
        let a = textureLoad(features, pos, 0, 0);
        let b = textureLoad(features, pos, 1, 0);
        let c = textureLoad(features, pos, 2, 0);
        let s = Input(unpack4(a.xy), unpack4(a.zw), unpack4(b.xy), unpack4(b.zw),
                      unpack4(c.xy), unpack4(c.zw));
        nn_project(i, s);
        if all(offset >= vec2i(-1)) && all(offset < vec2i(9)) {
            let j = u32((offset.y + 1) * 10 + offset.x + 1);
            candidates[j] = PackedColors(a.xy, a.zw, b.xy);
        }
        if all(offset >= vec2i(0)) && all(offset < vec2i(8)) {
            guides[u32(offset.y * 8 + offset.x)] = vec4f(s.m0.zw, s.m1.zw);
        }
    }
    workgroupBarrier();

    // 各线程混合自己的中心像素。外圈只供读相邻的混合色，略过它的八个残差系数。
    let offset = vec2u(lane % 8u, lane / 8u);
    let at = offset + vec2u(1);
    let hidden = nn_mix(origin, at);
    let first = 0.28 * tanh(nn_block(hidden, 1u));
    let last = 0.28 * tanh(nn_block(hidden, 2u));
    if lane < 20u {
        _ = nn_mix(origin, vec2u(lane % 10u, (lane / 10u) * 9u));
    } else if lane < 36u {
        let side = lane - 20u;
        _ = nn_mix(origin, vec2u((side % 2u) * 9u, side / 2u + 1u));
    }
    workgroupBarrier();
    // 即便最后一组没有填满，也等两个共享区域全部写完后再退出。
    let pos = vec2u(origin) + offset;
    if any(pos >= globals.size.zw) { return; }
    let i = at.y * 10u + at.x;
    let mid = mixed[i];
    var detail = vec3f(0.0);
    let offsets = array<i32, 8>(-11, -10, -9, -1, 1, 9, 10, 11);
    for (var k = 0u; k < 8u; k++) {
        let color = mixed[u32(i32(i) + offsets[k])];
        let weight = select(first[k % 4u], last[k % 4u], k >= 4u);
        detail += weight * (color - mid);
    }
    let color = clamp(mid + detail, vec3f(0.0), vec3f(1.0));
    let current = unpack4(candidates[i].p).xyz;
    nn_finish(pos.y * globals.size.z + pos.x, guides[lane], current, color);
}
