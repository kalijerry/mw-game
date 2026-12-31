// 高级镜头各步共用：这一帧的参数、整屏三角形、亮部提取。长度一律以画面高为 1，圆才不会变椭圆。
struct Frame {
    at: array<vec4<f32>, 2>,    // 日月：画面位置 xy、半径、在不在
    color: array<vec4<f32>, 2>, // 日月线性亮度
    a: vec4<f32>,               // 眩光、鬼影、光斑、星芒
    b: vec4<f32>,               // 光环、污渍、雾化眩光、点扩散
    view: vec4<f32>,            // 宽高比、遮挡取样数、本帧权重、有没有曝光
    q: vec4<f32>,               // 光斑圈数、光环取样数、提亮部每边几次、污渍尺寸比
}
@group(0) @binding(0) var<uniform> u: Frame;
@group(0) @binding(1) var linear_clamp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var exposure_map: texture_2d<f32>;
@group(0) @binding(4) var visibility_map: texture_2d<f32>;
@group(0) @binding(5) var depth_map: texture_depth_2d;
@group(0) @binding(6) var<uniform> p: vec4<f32>; // 各步自己的常数

struct Screen {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex fn screen(@builtin(vertex_index) i: u32) -> Screen {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Screen(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// 按指数位认非数和无穷：拿它们比大小的结果各家显卡不一样。
fn clean(c: vec3<f32>) -> vec3<f32> {
    let bad = (bitcast<vec3<u32>>(c) & vec3<u32>(0x7f800000u)) == vec3<u32>(0x7f800000u);
    return clamp(select(c, vec3<f32>(0.0), bad), vec3<f32>(0.0), vec3<f32>(60000.0));
}

fn exposure() -> f32 {
    if u.view.w < 0.5 { return 1.0; }
    let e = clean(vec3<f32>(textureLoad(exposure_map, vec2<i32>(0), 0).r)).x;
    return clamp(e, 0.001, 1000.0);
}

// 曝光后过了软膝阈值的部分，仍按未曝光的线性光给出。单点封顶，免得一个像素染亮整片。
fn bright_part(color: vec3<f32>, e: f32) -> vec3<f32> {
    var c = clean(color);
    var l = luma(c) * e;
    if l > 32.0 {
        c *= 32.0 / l;
        l = 32.0;
    }
    let knee = 0.3;
    let x = clamp(l - 1.2 + knee, 0.0, 2.0 * knee);
    let over = max(x * x / (4.0 * knee), l - 1.2);
    return c * (over / max(l, 1e-4));
}

// 3×3 帐篷滤波：放大时不出菱形格子。
fn tent(uv: vec2<f32>, lod: f32) -> vec3<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src, u32(lod)));
    var sum = vec3<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            sum += w * textureSampleLevel(src, linear_clamp, uv + t * vec2<f32>(f32(x), f32(y)), lod).rgb;
        }
    }
    return sum;
}
