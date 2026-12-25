// 递归特征神经时域超分 V2 共用函数：颜色映射、抖动先验、fp16/rgb10/log16 打包与重投影。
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
const LOG_SPAN: f32 = 11.512925464970229; // ln(5000.0 / 0.05)

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var color: texture_2d<f32>;
@group(0) @binding(2) var exposure: texture_2d<f32>;

fn shown(rgb: vec3<f32>) -> vec3<f32> {
    let x = max(rgb, vec3(0.)) * textureLoad(exposure, vec2(0), 0).x;
    return pow(x / (1. + x), vec3(1. / 2.2));
}

fn low(p: vec2<i32>) -> vec3<f32> {
    let q = clamp(p, vec2(0), vec2<i32>(frame.render) - 1);
    return shown(textureLoad(color, q, 0).rgb);
}

fn prior(s: u32, t: u32) -> f32 {
    let at = vec2(f32(t % 3u) - 1., f32(t / 3u) - 1.) - frame.jitter;
    let center = vec2(f32(s % 2u), f32(s / 2u)) * 0.5 - 0.25;
    let d = at - center;
    return -2.5 * dot(d, d);
}

fn pack_f16x4(v: vec4<f32>) -> vec2<u32> {
    return vec2<u32>(pack2x16float(v.xy), pack2x16float(v.zw));
}

fn unpack_f16x4(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

fn pack_rgb10(rgb: vec3<f32>) -> u32 {
    let c = vec3<u32>(clamp(rgb, vec3(0.), vec3(1.)) * 1023. + 0.5);
    return c.r | (c.g << 10u) | (c.b << 20u);
}

fn unpack_rgb10(v: u32) -> vec3<f32> {
    let r = f32(v & 0x3ffu);
    let g = f32((v >> 10u) & 0x3ffu);
    let b = f32((v >> 20u) & 0x3ffu);
    return vec3<f32>(r, g, b) / 1023.;
}

fn encode_log16(depth: f32) -> u32 {
    let n = clamp(log(max(depth, LOG_MIN) / LOG_MIN) / LOG_SPAN, 0., 1.);
    return u32(n * 65535. + 0.5);
}

fn decode_log16(code: u32) -> f32 {
    return LOG_MIN * exp((f32(code & 0xffffu) / 65535.) * LOG_SPAN);
}

fn cubic_weight(x: f32) -> f32 {
    let a = -0.75;
    let t = abs(x);
    if t <= 1. { return ((a + 2.) * t - (a + 3.)) * t * t + 1.; }
    if t < 2. { return ((a * t - 5. * a) * t + 8. * a) * t - 4. * a; }
    return 0.;
}
