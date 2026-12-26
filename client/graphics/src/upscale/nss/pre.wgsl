// The first lane is a half-size depth scatter surface, in the top left of
// the padded frame. The other lanes belong to full-size preprocessed pixels.
struct Cell {
    depth_key: atomic<u32>, nearest: u32, derivative: u32, mask: f32,
}
@group(0) @binding(7) var depths: texture_depth_2d;
@group(0) @binding(8) var<storage, read> prev: array<vec4u>;
@group(0) @binding(9) var<storage, read_write> aux: array<Cell>;
@group(0) @binding(10) var<storage, read_write> input_tensor: array<u32>;



@compute @workgroup_size(8, 8)
fn clear_depth(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2i(textureDimensions(depths));
    if any(vec2i(id.xy) >= logical(size) / 2) { return; }
    atomicStore(&aux[offset(vec2i(id.xy), padded(size))].depth_key, 0u);
}

// The coarser depth surface uses either a 2x2 or a 4x4 input footprint.
struct Surface { z: f32, span: f32, velocity: vec2f }
fn surface(pixel: vec2i, size: vec2i) -> Surface {
    let dims = logical(size) / 2;
    let uv = (vec2f(pixel) + 0.5) / vec2f(dims);
    let corner = vec2i(floor(uv * vec2f(size) - 0.5));
    let base = select(corner, pixel * size / dims, mid);
    let side = select(2, 4, mid);
    var z = 1.;
    var far_z = 0.;
    var best = base;
    for (var i = 0; i < side * side; i++) {
        let xy = base + vec2i(i % side, i / side);
        let depth = textureLoad(depths, xy, 0);
        far_z = max(far_z, depth);
        if depth <= z { best = xy; z = depth; }
    }
    let v = textureLoad(motion, best, 0).xy;
    let test = v * vec2f(select(dims, size, mid));
    let velocity = select(vec2f(0.), v * vec2f(dims), dot(test,test) > 0.01);
    return Surface(z, view_z(far_z) - view_z(z), velocity);
}

// Inverted positive float bit order makes atomicMax retain the nearest
// sample while zero remains the far-plane sentinel.
@compute @workgroup_size(8, 8)
fn scatter_depth(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2i(textureDimensions(depths));
    let half_size = logical(size) / 2;
    let pixel = vec2i(id.xy);
    if any(pixel >= half_size) { return; }
    let s = surface(pixel, size);
    let z = s.z;
    let pos = vec2f(pixel) + s.velocity;
    let f = fract(pos);
    for (var i = 0; i < 4; i++) {
        let step_xy = vec2i(i & 1, i >> 1);
        let q = vec2i(floor(pos)) + step_xy;
        let w = select(1. - f, f, step_xy > vec2i(0));
        if all(q >= vec2i(0)) && all(q < half_size) && w.x * w.y > 0.1 {
            atomicMax(&aux[offset(q, padded(size))].depth_key, 0x3f800000u - bitcast<u32>(z));
        }
    }
}

fn view_z(d: f32) -> f32 { return p.near * p.far / (p.near + (1. - d) * (p.far - p.near)); }

fn clip_mask(pos: vec2f, depth: f32, size: vec2i, tolerance: f32) -> f32 {
    let dims = vec2f(size);
    let diagonal = length(dims);
    let corner = length(vec3f(p.half_fovy_tan * dims / dims.y, 1.));
    let z = view_z(depth);
    let separation = 1.37e-5 * diagonal * corner * z + tolerance;
    let power = 1. + 2. * saturate(diagonal / 2202.90717);
    var sum = 0.;
    var weights = 0.;
    for (var i = 0; i < 4; i++) {
        let step_xy = vec2i(i & 1, i >> 1);
        let q = vec2i(floor(pos)) + step_xy;
        let w = select(1. - fract(pos), fract(pos), step_xy > vec2i(0));
        let weight = w.x * w.y;
        if any(q < vec2i(0)) || any(q >= logical(size) / 2) {
            weights += weight;
        } else if weight > 0.1 {
            let raw = atomicLoad(&aux[offset(q, padded(size))].depth_key);
            let diff = z - view_z(bitcast<f32>(0x3f800000u - raw));
            if diff > 0. {
                sum += weight * pow(saturate(separation / max(diff, 1e-7)), power);
                weights += weight;
            }
        }
    }
    return saturate(1. - sum / max(weights, 1e-7)) * f32(weights > 0.);
}

@compute @workgroup_size(8, 8)
fn depth_mask(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2i(textureDimensions(depths));
    let pixel = vec2i(id.xy);
    if any(pixel >= logical(size) / 2) { return; }
    let s = surface(pixel, size);
    let mask = clip_mask(vec2f(pixel) + s.velocity, s.z, size, s.span);
    aux[offset(pixel,padded(size))].mask = round(mask * 255.) / 255.;
}

fn uncovered(cell: vec2i, pos: vec2f, depth: f32, size: vec2i) -> bool {
    if !mid { return clip_mask(pos,depth,size,0.) > 0.01; }
    let dims = logical(size) / 2;
    let xy = (vec2f(cell) + 0.5) * vec2f(dims) / vec2f(logical(size)) - 0.5;
    let tex = padded(size);
    let f = fract(xy);
    var result = 0.;
    for (var i = 0; i < 4; i++) {
        let tap = vec2i(i & 1, i >> 1);
        let q = clamp(vec2i(floor(xy)) + tap, vec2i(0), dims - 1);
        let w = select(1. - f, f, tap > vec2i(0));
        result += w.x * w.y * aux[offset(q,tex)].mask;
    }
    return result > 0.01;
}

fn ycocg(xy: vec2i, size: vec2i, e: f32) -> vec3f {
    let rgb = sqrt(max(textureLoad(color, clamp(xy, vec2i(0), size - 1), 0).rgb * e, vec3f(0.)));
    let t = (rgb.r + rgb.b) * 0.5;
    return vec3f((rgb.g + t) * 0.5, rgb.r - rgb.b, rgb.g - t);
}
fn delta(a: vec3f, b: vec3f) -> f32 { return length((a - b) * vec3f(1., 1.25, 1.25)); }
fn ramp(x: f32, a: f32, b: f32) -> f32 { return saturate((x - a) / (b - a)); }

fn prior(pos: vec2f, tex: vec2i) -> vec4f {
    let ids = corners(pos, tex);
    let r = vec4u(prev[ids.x].z, prev[ids.y].z, prev[ids.z].z, prev[ids.w].z);
    return bilinear(r, fract(pos)) * vec4f(4.,8.,8.,0.5) + vec4f(4.,0.,0.,0.5);
}

// MID uses extra support from two-pixel neighbors to identify unstable
// subpixel features and avoid escalating quiet blue surfaces into noise.
fn flicker(xy: vec2i, size: vec2i, c: vec3f, e: f32, pos: vec2f, previous: f32) -> f32 {
    let directions = array<vec2i,4>(vec2i(0,-1),vec2i(0,1),vec2i(-1,0),vec2i(1,0));
    var minimum = previous;
    var maximum = previous;
    var spatial = 0.;
    for (var i = 0; i < 4; i++) {
        let d = directions[i];
        let neighbor = xy + 2 * d;
        let lookup = min(max(neighbor, -neighbor-1), size * 2 - neighbor - 1);
        let pixel = ycocg(lookup,size,e);
        let temporal_delta = delta(pixel, prior(pos+vec2f(d), padded(size)).xyz);
        minimum = min(minimum, temporal_delta);
        maximum = max(maximum, temporal_delta);
        spatial = max(spatial, delta(c,pixel));
    }
    let moire = ramp(spatial,0.99,0.999) * ramp(maximum,0.1,0.3) * 0.5;
    let blue = ramp(-0.75*c.y - 0.5*c.z,0.22,0.30);
    let luma_gate = ramp(c.x,0.45,0.55) * (1.-ramp(c.x,1.05,1.25));
    let b = c.x - 0.5 * (c.y + c.z);
    let gate = ramp(b,0.8,0.9) * (1.-ramp(b,1.4,1.6)) * blue * luma_gate;
    let flatness = (1.-ramp(spatial,0.04,0.12)) * ramp(minimum,0.015,0.03);
    return max(moire, flatness * gate * 0.75);
}

// Returns the updated derivative state and the filtered instability feature.
fn instability(xy: vec2i, size: vec2i, c: vec3f, old: vec4f, e: f32, pos: vec2f) -> vec2f {
    let n = delta(c, ycocg(xy + vec2i(0, -1), size, e));
    let s = delta(c, ycocg(xy + vec2i(0, 1), size, e));
    let w = delta(c, ycocg(xy + vec2i(-1, 0), size, e));
    let east = delta(c, ycocg(xy + vec2i(1, 0), size, e));
    let support = (n + s + w + east - max(max(n,s), max(w,east))) / 3.;
    let value = mix(delta(c, old.xyz), support, 0.30) * 0.75;
    let recall = ramp(value, 0.065, 0.42);
    let jump = ramp(value - old.w, 0.025, 0.16);
    let gate = ramp(value, 0.07, 0.23);
    let heat = ramp(old.w, 0.11, 0.21);
    let sustain = ramp(mix(old.w, value, 0.3), mix(0.177,0.157,heat), mix(0.33,0.305,heat));
    let hold = ramp(old.w, 0.18, 0.28);
    let carry = max(sustain * sustain, hold * hold * 0.12);
    var extra = 0.;
    if mid { extra = flicker(xy,size,c,e,pos,delta(c,old.xyz)); }
    let raw = max(extra, max(sqrt(recall * jump) * gate, old.w * carry * 0.8));
    let fall = mix(0.24, 0.05, max(sustain * sustain, heat * heat * 0.5));
    let rise = mix(0.08, 0.22, sqrt(recall * gate));
    let updated = mix(old.w, raw, select(fall, rise, raw > old.w));
    let visible = mix(old.w, updated, select(0.8, 0.75, updated > old.w));
    return vec2f(updated, max(visible, min(extra, mix(old.w, extra, 0.25))));
}

// Graph int8 QAT scale, NHWC layout and a zero point of -128.
fn quantize(x: vec4f) -> u32 {
    let scale = select(0.003912401385605335, 0.003919049631804228, mid);
    let i = vec4i(clamp(round(x / scale - 128.), vec4f(-128.), vec4f(127.)));
    let u = bitcast<vec4u>(i) & vec4u(255u);
    return u.x | (u.y << 8u) | (u.z << 16u) | (u.w << 24u);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2i(textureDimensions(depths));
    let tex = padded(size);
    let cell = vec2i(id.xy);
    if any(cell >= tex) { return; }
    let px = min(cell, logical(size) * 2 - cell - 1);
    let xy = select(px, px * 2 + 1, mid);
    let dims = vec2f(size);
    let uv = (vec2f(xy) + 0.5) / dims;
    let idx = offset(cell, tex);
    let candidates = array<i32,16>(5,4,1,0,6,2,3,7,9,8,13,12,10,11,14,15);
    let e = gain();
    var z = 1.;
    var velocity = vec2f(0.);
    var nearest_code = 0u;
    var past = vec3f(0.);
    let lanes = select(1,4,mid);
    for (var lane = 0; lane < lanes; lane++) {
        let center = select(xy, px * 2 + vec2i(lane & 1, lane >> 1), mid);
        var nearest = 5;
        z = 1.;
        for (var k = 0; k < 16; k++) {
            let i = candidates[k];
            let q = center + vec2i(i & 3, i >> 2) - 1;
            if all(q >= vec2i(0)) && all(q < size) {
                let d = textureLoad(depths, q, 0);
                if d <= z { z = d; nearest = i; }
            }
        }
        nearest_code |= u32(nearest) << u32(4 * lane);
        let sample_xy = center + vec2i(nearest & 3, nearest >> 2) - 1;
        let v = textureLoad(motion, sample_xy, 0).xy * dims;
        velocity = select(vec2f(0.), v, dot(v,v) > 0.01);
        if p.valid > 0. {
            let prev_uv = (vec2f(center) + 0.5 + velocity) / dims;
            past += encode(textureSampleLevel(history, linear_clamp, prev_uv, 0.).rgb, e);
        }
    }
    past /= f32(lanes);
    let move_uv = velocity / dims;
    let sample_uv = uv + p.jitter / dims;
    let current = encode(textureSampleLevel(color, linear_clamp, sample_uv, 0.).rgb, e);
    let c = ycocg(xy, size, e);
    var controls = vec4f(0.);
    var change = vec2f(0.);
    if p.valid > 0. {
        let half_size = vec2f(size / 2);
        let depth_pixel = floor(uv * half_size) + move_uv * half_size;
        if !uncovered(px, depth_pixel, z, size) {
            let pos = vec2f(cell) + move_uv * vec2f(logical(size));
            controls = feedback(corners(pos, tex), fract(pos));
            let old = prior(pos, tex);
            if dot(abs(old), vec4f(1.)) >= 1e-4 && any(old != vec4f(4.,0.,0.,0.5)) {
                change = instability(xy, size, c, old, e, pos);
            }
        }
    }
    let detector = sqrt(saturate((length(move_uv) / length(1. / dims) - 1.) / 199.));
    let packed = vec4f(c, change.x) * vec4f(0.25,0.125,0.125,2.) + vec4f(-1.,0.,0.,-1.);
    aux[idx].nearest = nearest_code;
    aux[idx].derivative = pack4x8snorm(select(packed, vec4f(-1.,0.,0.,-1.), any(cell >= logical(size))));
    input_tensor[3u * idx] = quantize(vec4f(past, current.r));
    input_tensor[3u * idx + 1u] = quantize(vec4f(current.gb, detector, controls.r));
    input_tensor[3u * idx + 2u] = quantize(vec4f(controls.gba, change.y));
}
