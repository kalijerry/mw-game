@group(0) @binding(7) var<storage, read> aux: array<vec4u>;
@group(0) @binding(8) var<storage, read> kpn: array<u32>;
@group(0) @binding(9) var next_history: texture_storage_2d<rgba16float,write>;
@group(0) @binding(10) var result: texture_storage_2d<rgba16float,write>;

// Signed kernel weights are attached to source pixels in a 6x6 region
// (HIGH) or 4x4 (MID). Each kernel covers 4x4 tensor cells.
fn kernel_weight(xy: vec2i, channel: i32, tex: vec2i) -> f32 {
    let tap = clamp(xy / select(4,8,mid), vec2i(0), tex / 4 - 1);
    let index = (tap.y * (tex.x / 4) + tap.x) * select(9,4,mid) + channel / 4;
    let v = extractBits(bitcast<i32>(kpn[index]), u32(channel & 3) * 8u, 8u);
    return max(f32(v + 127) * (1. / 254.), select(1e-7, 6.1035156e-5, mid));
}

struct Moments { mean: vec3f, second: vec3f, center: vec4f }

fn filter_color(pixel: vec2i, size: vec2i, display: vec2i, tex: vec2i) -> Moments {
    // Channel order follows the chosen preset, in increasing distance from
    // the output center. Up to nine projected source points are retained.
    let candidates = array<i32, 36>(
        14, 8, 13, 15, 20, 7, 9, 19, 21, 2, 12, 16, 26, 1, 3, 6, 10, 18,
        22, 25, 27, 0, 4, 24, 28, 17, 32, 11, 23, 31, 33, 5, 29, 30, 34, 35);
    let sparse = array<i32,16>(5,1,4,6,9,0,2,8,10,7,13,3,11,12,14,15);
    let radius = select(2, 1, mid);
    let edge = select(6, 4, mid);
    let samples = select(9, 4, mid);
    let exact = all(display == 2 * size);
    let scale = vec2f(display) / vec2f(size);
    let inv_scale = vec2f(size) / vec2f(display);
    let jitter = clamp(-p.jitter, vec2f(-0.5), vec2f(0.499999));
    let parity = (pixel + vec2i(jitter < vec2f(0.))) & vec2i(1);
    var mean = vec3f(0.);
    var second = vec3f(0.);
    var center = vec4f(0.);
    var sum = 0.;
    var count = 0;
    for (var n = 0; n < edge * edge && count < samples; n++) {
        var channel: i32;
        var xy: vec2i;
        if exact {
            // In a 2x lattice every second coordinate is a valid source.
            let tap = vec2i(n / (edge/2), n % (edge/2));
            var base = (pixel - 1 - parity) >> vec2u(1);
            var channels = vec2i(1) - parity;
            if mid {
                base = (pixel + parity - 1) >> vec2u(1);
                channels = parity;
            }
            xy = base + tap;
            let ch = channels + 2 * tap;
            channel = ch.x * edge + ch.y;
        } else {
            // Invert the jittered lattice rather than allocating a full
            // lookup texture for ratios with a large repeat period.
            if mid { channel = sparse[n]; } else { channel = candidates[n]; }
            let desired = pixel + vec2i(channel / edge, channel % edge) - radius;
            xy = vec2i(ceil(vec2f(desired) * inv_scale - jitter - 0.500001));
            let projected = vec2i(floor((vec2f(xy) + jitter + 0.5) * scale));
            if any(projected != desired) { continue; }
        }
        xy = clamp(xy, vec2i(0), size - 1);
        var c = textureLoad(color, xy, 0).rgb;
        if p.hdr < 0.5 { c = saturate(c); }
        if channel == radius * (edge + 1) { center = vec4f(c, 1.); }
        let w = kernel_weight(xy, channel, tex);
        mean += c * w;
        second += c * c * w;
        sum += w;
        count++;
    }
    let norm = 1. / max(sum, 6.1035156e-5);
    return Moments(mean * norm, second * norm, center);
}

fn sample_history(pixel: vec2f, step_uv: vec2f) -> vec3f {
    return textureSampleLevel(history, linear_clamp, pixel * step_uv, 0.).rgb;
}

// Five bilinear samples reconstruct a Catmull-Rom cross, with a bound
// against negative ringing near bright high-contrast geometry.
fn catmull(uv: vec2f, display: vec2f) -> vec3f {
    let step_uv = 1. / display;
    let pixel = uv * display;
    let base = floor(pixel - 0.5) + 0.5;
    let f = pixel - base;
    let f2 = f * f;
    let w0 = f2 - 0.5 * (f2 * f + f);
    let w3 = 0.5 * (f2 * f - f2);
    let w2 = 0.5 * f + f2 * (2. - 1.5 * f);
    let w12 = 1. + 0.5 * (f - f2);
    let middle = base + w2 / w12;
    let c = sample_history(middle, step_uv);
    let n = sample_history(vec2f(middle.x, base.y - 1.), step_uv);
    let s = sample_history(vec2f(middle.x, base.y + 2.), step_uv);
    let w = sample_history(vec2f(base.x - 1., middle.y), step_uv);
    let e = sample_history(vec2f(base.x + 2., middle.y), step_uv);
    let c_weight = w12.x * w12.y;
    let wn = w0 * w12.yx;
    let es = w3 * w12.yx;
    let sum = w*wn.x + n*wn.y + c*c_weight + e*es.x + s*es.y;
    let value = sum / (c_weight + wn.x + wn.y + es.x + es.y);
    let low = min(c, min(min(w,n), min(e,s)));
    let high = max(c, max(max(w,n), max(e,s)));
    return select(value, clamp(value,low,high), any(value < low));
}

fn decode(c: vec3f, e: f32) -> vec3f {
    if p.hdr < 0.5 { return saturate(c); }
    let x = clamp(c, vec3f(0.), vec3f(1. - 1e-7));
    let peak = max(x.r, max(x.g, x.b));
    return min(x / ((1. - peak) * e), vec3f(65504.));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let display = vec2i(textureDimensions(result));
    let pixel = vec2i(id.xy);
    if any(pixel >= display) { return; }
    let size = vec2i(textureDimensions(color));
    let tex = padded(size);
    let uv = (vec2f(pixel) + 0.5) / vec2f(display);
    let moments = filter_color(pixel, size, display, tex);

    let pos = uv * vec2f(logical(size)) - 0.5;
    let control = feedback(corners(pos, tex), fract(pos));
    let t = control.x;
    let theta = t*t / (t*t + (1. - t)*(1. - t));
    let alpha = control.y * 0.35 + 0.05;
    let gamma = control.z * 2.;
    let base = pixel * size / display;
    let cell = min(logical(base), logical(size) - 1);
    let lane = select(0, (base.x & 1) + 2 * (base.y & 1), mid);
    let code = i32((aux[offset(cell,tex)].y >> u32(4 * lane)) & 15u);
    let coord = clamp(base + vec2i(code & 3, code >> 2) - 1, vec2i(0), size - 1);
    let prev_uv = uv + textureLoad(motion, coord, 0).xy;
    let onscreen = all(prev_uv >= vec2f(0.)) && all(prev_uv <= vec2f(1.));
    var rgb = moments.mean;
    if p.valid > 0. {
        let past = catmull(saturate(prev_uv), vec2f(display));
        let variance = abs(moments.second - moments.mean * moments.mean);
        let radius = gamma * sqrt(max(variance, vec3f(1e-7)));
        let clipped = clamp(past, moments.mean - radius, moments.mean + radius);
        rgb = mix(clipped, past, select(0., theta, onscreen));
    }
    let e = gain();
    let weight = alpha * moments.center.a * p.valid;
    let blended = mix(encode(rgb,e), encode(moments.center.rgb,e), weight);
    let out_color = vec4f(decode(blended,e), 1.);
    textureStore(next_history, pixel, out_color);
    textureStore(result, pixel, out_color);
}
