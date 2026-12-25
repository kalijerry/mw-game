// V2 运动与深度扩张：将 3×3 最近点的运动写入紧凑 fp16x2 缓冲，
// 并将本帧与上一帧对数深度打包进单个 u32（高 16 位本帧，低 16 位上一帧）。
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

const LOG_MIN: f32 = 0.05;
const LOG_SPAN: f32 = 11.512925464970229;

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var motion: texture_2d<f32>;
@group(0) @binding(3) var<storage, read_write> motion_out: array<u32>;
@group(0) @binding(4) var<storage, read_write> depth_pair: array<u32>;

fn distance_at(p: vec2<i32>) -> f32 {
    let d = textureLoad(depth, p, 0);
    return frame.near * frame.far / (frame.far - d * (frame.far - frame.near));
}

fn encode_log16(z: f32) -> u32 {
    let n = clamp(log(max(z, LOG_MIN) / LOG_MIN) / LOG_SPAN, 0., 1.);
    return u32(n * 65535. + 0.5);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.render) { return; }
    let here = vec2<i32>(id.xy);
    var best = 1e30;
    var origin = here;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let p = here + vec2(x, y);
            if any(p < vec2(0)) || any(p >= vec2<i32>(frame.render)) { continue; }
            let d = distance_at(p);
            if d < best {
                best = d;
                origin = p;
            }
        }
    }
    let idx = id.y * frame.render.x + id.x;
    let m = textureLoad(motion, origin, 0).xy * vec2<f32>(frame.render);
    motion_out[idx] = pack2x16float(m);
    let prev = select(depth_pair[idx] >> 16u, 0u, frame.reset != 0u);
    let cur = encode_log16(distance_at(here));
    depth_pair[idx] = (cur << 16u) | (prev & 0xffffu);
}
