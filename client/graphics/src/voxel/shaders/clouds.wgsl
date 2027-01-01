// 立体云：在一层有厚度的空气里沿视线步进。形状由低频的平面噪声决定哪里有云，
// 再用另一层雕出团块；明暗由朝太阳方向的几步密度决定。
// 这里是两套画法都用的噪声、浓度和云图取样；步进和水面倒影分层画法见 clouds_march.wgsl，轻量画法见 lite/clouds.wgsl。
@group(3) @binding(2) var cloud_noise: texture_3d<f32>;
@group(3) @binding(3) var cloud_repeat: sampler;
@group(3) @binding(4) var cloud_sheet: texture_2d<f32>;
@group(3) @binding(5) var cloud_clamp: sampler;

const CLOUD_LOW = 250.;
const CLOUD_HIGH = 420.;
// 每格的消光系数。
const CLOUD_THICK = 0.055;

// 云的图案每次取噪声时在平面上怎么转、多大、飘多快，由 clouds/grains.rs 列出；名字和次序有测试核对。
struct Grain { across: vec4<f32>, along: vec4<f32> } // xy 是两个方向的系数，z 是相位
struct CloudGrains {
    lines: array<Grain, 27>,
    shape: vec4<f32>, // 云量、平展度、高度、边缘侵蚀
    sampling: vec4<f32>, // 最远距离（零为原画法）、散射阶数、彩光、保留的棋盘颜色
    sparks: array<vec4<f32>, 4>, // 两团近处的烟花，各有位置和亮度
}
@group(3) @binding(9) var<uniform> cloud_grains: CloudGrains;
const GRAIN_COVER_WIDE = 0;
const GRAIN_COVER_SMALL = 1;
const GRAIN_BODY = 2;
const GRAIN_FLUFF = 3;
const GRAIN_MASS_WIDE = 4;
const GRAIN_MASS_SMALL = 5;
const GRAIN_MASS_EDGE = 6;
const GRAIN_HEAP = 7;
const GRAIN_PUFF = 8;
const GRAIN_CURL = 9;
const GRAIN_VEIL = 10;
const GRAIN_SLIT = 11;
const GRAIN_BEND = 12;
const GRAIN_HAIR = 13;
const GRAIN_THREAD = 14;
const GRAIN_FIELD = 15;
const GRAIN_TWIST = 16;
const GRAIN_SCALE_BIG = 17;
const GRAIN_SCALE_BODY = 18;
const GRAIN_SCALE_EDGE = 19;
const GRAIN_MASS_BAND = 20;
const GRAIN_SLIT_FINE = 21;
const GRAIN_WEATHER_AMOUNT = 22;
const GRAIN_WEATHER_KIND = 23;
const GRAIN_MID_FIELD = 24;
const GRAIN_MID_ROLL = 25;
const GRAIN_MID_PUFF = 26;

// 平面上一点在第 k 种图案里的噪声坐标，已经算上飘移。
fn grain_at(k: i32, p: vec2<f32>) -> vec2<f32> {
    let q = cloud_grains.lines[k];
    return vec2(dot(q.across.xy, p) + q.across.z, dot(q.along.xy, p) + q.along.z);
}

// 取云的噪声，每 1 重复一次。先折回 0..1：坐标数值大了，有的显卡取样时小数位不够，
// 离出生点一万格的云就碎成一块块菱形。软件渲染看不出来，别处不要直接取 cloud_noise。
fn cloud_grain(at: vec3<f32>) -> vec4<f32> { return textureSampleLevel(cloud_noise, cloud_repeat, fract(at), 0.); }

// 横竖两个方向用第 k 种图案，另给第三个坐标。
fn flat_grain(k: i32, p: vec2<f32>, level: f32) -> vec4<f32> { return cloud_grain(vec3(grain_at(k, p), level)); }
fn deep_grain(k: i32, p: vec3<f32>, tall: f32) -> vec4<f32> { return cloud_grain(vec3(grain_at(k, p.xz), p.y / tall).xzy); }

// 云从开始到现在飘了多远。算图案不用它，见 grain_at。
fn cloud_drift() -> vec2<f32> { return vec2(g.eye_time.w * 1.6, g.eye_time.w * 0.5); }

// 平面上一点有多少云，0 没有，1 最厚。阴天时盖满。
fn cloud_cover(p: vec2<f32>) -> f32 {
    // 两层各转一个角度，周期错开，看不出重复。
    let a = flat_grain(GRAIN_COVER_WIDE, p, 0.3).r;
    let b = flat_grain(GRAIN_COVER_SMALL, p, 0.7).r;
    let n = a * 0.55 + b * 0.45;
    let grey = g.shadow.w;
    return smoothstep(0.42 - 0.45 * grey, 0.66 - 0.36 * grey, n);
}

// 云里一点的浓度，0..1。
fn cloud_density(p: vec3<f32>, cover: f32) -> f32 {
    let h = (p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW);
    // 底面平，顶面圆；云越厚长得越高。
    let top = mix(0.22, 1., cover);
    let shape = cover * smoothstep(0., 0.10, h) * (1. - smoothstep(top * 0.45, top, h));
    if shape <= 0.02 { return 0.; }
    let body = deep_grain(GRAIN_BODY, p, 300.).r;
    let solid = body - (1. - shape);
    if solid <= 0. { return 0.; }
    // 细节只啃边缘，越往上越蓬松。
    let fluff = deep_grain(GRAIN_FLUFF, p, 85.).g;
    return clamp((solid - (1. - fluff) * 0.22) * 3.5, 0., 1.);
}

// 从 `at` 朝太阳穿过多少云。路不长，沿用起点那里的云量。
fn cloud_depth_to_sun(at: vec3<f32>, cover: f32, steps: i32) -> f32 {
    var sum = 0.;
    var far = 0.;
    var stride = 14.;
    for (var k = 0; k < steps; k++) {
        let p = at + g.sun.xyz * (far + stride * 0.5);
        sum += cloud_density(p, cover) * stride;
        far += stride;
        stride *= 2.2;
    }
    return sum;
}

fn cloud_layer(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = cloud_seen(at, dir);
    return back * (1. - s.a) + s.rgb;
}

// 云图上朝 `dir` 那一点。
fn cloud_seen(at: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    let c = on_film(at + dir);
    let uv = vec2(c.x, -c.y) / c.w * 0.5 + 0.5;
    let texel = 0.5 / vec2<f32>(textureDimensions(cloud_sheet));
    return 0.25 * (textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(1., 1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(-1., 1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(1., -1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(-1., -1.), 0.));
}
