// 加局部细节，再按机位做时域融合：静止用融合门，走动只在近乎不动处短时混合。结果换回线性亮度。

@group(0) @binding(1) var<storage, read> features: array<array<u32, 12>>;
@group(0) @binding(2) var<storage, read> weights: array<f32>;
@group(0) @binding(3) var<storage, read> mid: array<array<u32, 6>>;
@group(0) @binding(4) var<storage, read> exposure: array<f32>;
// rgb 是上一帧的显示值，a 打包了上一帧的运动特征与反应值。
@group(0) @binding(5) var<storage, read> previous: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> next: array<vec4f>;
@group(0) @binding(7) var result: texture_storage_2d<rgba16float, write>;

const GATE = 2072u;

fn feature(at: u32, k: u32) -> f32 {
    return unpack2x16float(features[at][k / 2u])[k % 2u];
}

fn colour_at(q: vec2i) -> vec3f {
    let c = clamp(q, vec2i(0), vec2i(frame.size.zw) - 1);
    let row = mid[u32(c.y) * frame.size.z + u32(c.x)];
    return vec3f(unpack2x16float(row[0]), unpack2x16float(row[1]).x);
}

fn re_expose(v: vec3f, ratio: f32) -> vec3f {
    let t = power(clamp(v, vec3f(1e-7), vec3f(1.0)), 2.2);
    return power(t * ratio / (1.0 + t * (ratio - 1.0)), 1.0 / 2.2);
}

fn mean(v: vec3f) -> f32 {
    return (v.x + v.y + v.z) / 3.0;
}

fn fuse(rgb: vec3f, at: u32, ratio: f32, age: u32) -> vec3f {
    let old = previous[at];
    let guides = unpack2x16float(bitcast<u32>(old.a));
    let prev = re_expose(old.rgb, ratio);
    let speed = max(feature(at, 14u), guides.x);
    let reaction = max(feature(at, 15u), guides.y);
    let spread = feature(at, 18u);
    let noise = feature(at, 19u);
    let current = vec3f(feature(at, 0u), feature(at, 1u), feature(at, 2u));
    let delta = abs(rgb - prev);
    let peak = max(delta.x, max(delta.y, delta.z));
    let now = mean(abs(current - rgb));
    let prior = mean(abs(current - prev));
    let sigma = 0.005 + (noise * 0.20 + now * 0.25) * spread;
    var key = array<f32, 10>(
        speed * 12.0, reaction, spread, noise * 3.0, peak * 24.0,
        mean(delta) / sigma, now * 16.0, prior * 16.0, mean(rgb), 2.0 / f32(age),
    );
    var sum = weights[GATE + 96u];
    for (var o = 0u; o < 8u; o++) {
        var hidden = weights[GATE + 80u + o];
        for (var i = 0u; i < 10u; i++) {
            hidden += weights[GATE + o * 10u + i] * min(key[i], 3.0);
        }
        sum += weights[GATE + 88u + o] * leaky(hidden, 0.1);
    }
    let trust = 1.0 / (1.0 + exp(-sum));
    let cap = clamp(min(min(2.0 - reaction * 2.0, 1.65 - speed * 5.0), 1.75 - peak * 7.0), 0.0, 0.995);
    return rgb + (prev - rgb) * (trust * cap);
}

fn confidence(speed: f32, reaction: f32) -> f32 {
    return clamp(1.0 - speed * 19.0, 0.0, 1.0) * (1.0 - reaction);
}

fn walk(rgb: vec3f, at: u32, ratio: f32) -> vec3f {
    let old = previous[at];
    let guides = unpack2x16float(bitcast<u32>(old.a));
    var prev = old.rgb;
    if (ratio != 1.0) {
        let base = power(prev, 2.2);
        prev = power(base * ratio / (1.0 + base * (ratio - 1.0)), 1.0 / 2.2);
    }
    let d = abs(prev - rgb);
    let delta = max(d.x, max(d.y, d.z));
    let sure = min(confidence(feature(at, 14u), feature(at, 15u)), confidence(guides.x, guides.y));
    return rgb + (prev - rgb) * (0.68 * sure / (1.0 + sq(delta / 0.095)));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= frame.size.z || id.y >= frame.size.w) {
        return;
    }
    let at = id.y * frame.size.z + id.x;
    let p = vec2i(id.xy);
    let middle = colour_at(p);
    var detail = vec3f(0.0);
    var k = 3u;
    for (var tap = 0; tap < 9; tap++) {
        if (tap == 4) {
            continue;
        }
        let w = unpack2x16float(mid[at][k / 2u])[k % 2u];
        detail += w * (colour_at(p + vec2i(tap % 3 - 1, tap / 3 - 1)) - middle);
        k += 1u;
    }
    var rgb = clamp(middle + detail, vec3f(0.0), vec3f(1.0));
    let now = exposure[frame.info.x];
    if (frame.flags.z == 0u) {
        let ratio = now / exposure[frame.info.y];
        if (frame.flags.y == 0u) {
            rgb = fuse(rgb, at, ratio, max(frame.info.w, 1u));
        } else if (frame.info.w > 0u) {
            rgb = walk(rgb, at, ratio);
        }
    }
    let guides = pack2x16float(vec2f(feature(at, 14u), feature(at, 15u)));
    next[at] = vec4f(rgb, bitcast<f32>(guides));
    // 显示值换回线性亮度，交给原来的后处理。
    let t = min(power(rgb, 2.2), vec3f(0.999));
    let linear = vec4f(t / (1.0 - t) / now, 1.0);
    // 窗口边长为奇数时，网格比窗口多一行或少一行。
    let size = frame.target_size.xy;
    if (id.x < size.x && id.y < size.y) {
        textureStore(result, p, linear);
    }
    if (id.x + 1u == frame.size.z && size.x > frame.size.z) {
        textureStore(result, p + vec2i(1, 0), linear);
    }
    if (id.y + 1u == frame.size.w && size.y > frame.size.w) {
        textureStore(result, p + vec2i(0, 1), linear);
    }
}
