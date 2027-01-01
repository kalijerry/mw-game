// 近处的灯：每盏有六面小阴影图，照到的地方按方向打光、带灯的颜色，照不到的地方留在影子里。
// 其余的灯见 lamps_more.wgsl。图和清单由 voxel/lamp_maps.rs 准备。
const LAMP_COUNT = 8;
const LAMP_MORE = 56;
// 与 lamp_maps.rs 的 NEAR、FAR、EDGE 一致。
const LAMP_NEAR = 0.1;
const LAMP_FAR = 17.;
const LAMP_EDGE = 256.;
// 发光的部分半径多少格，决定影子边缘多软。
const LAMP_SIZE = 0.11;

struct NearLamp {
    at: vec4<f32>,    // 世界坐标，w 照得到的格数
    color: vec4<f32>, // 线性颜色，w 淡入程度，0 不用
    side: vec4<f32>,  // 嵌灯出光方向。w 为宽 + 256 × 高，-1 表示仍按方向遮住背面的单格灯
}
// 移动灯表与 lighting.rs 一致。灯号从 1 开始，两个区块共用一个向量。
struct LocalLamp {
    at: vec4<f32>,    // 渲染原点下的位置、照射半径
    power: vec4<f32>, // 线性光强、内角余弦
    axis: vec4<f32>,  // 出射方向、外角余弦，点光为 -1
}
struct NearLamps {
    faces: array<mat4x4<f32>, 6>, // 以灯为原点的六面投影
    lamps: array<NearLamp, LAMP_COUNT>,
    more: array<NearLamp, LAMP_MORE>, // 没有图的灯，`color.w` 是图那边没算到的几成，0 是清单到头
    area: vec4<f32>,
    static_start: vec4<f32>, // 静态灯分箱最小角、启用分箱的额外灯数
    static_axes: array<vec4<u32>, 24>, // 每轴 16 段，xy、zw 各一段
    moving: array<LocalLamp, 128>,
    bins: array<vec4<u32>, 384>,
    beams: vec4<u32>, // 当前画面投进空气的聚光灯号，0 到头
    smoke: array<vec4<f32>, 8>, // 相对眼睛的烟团中心和随透明度缩小的半径
}
@group(2) @binding(0) var<uniform> near: NearLamps;
@group(2) @binding(1) var lamp_maps: texture_depth_2d_array;

fn lamp_face(v: vec3<f32>) -> u32 {
    let a = abs(v);
    if a.x >= a.y && a.x >= a.z { return select(1u, 0u, v.x > 0.); }
    if a.y >= a.z { return select(3u, 2u, v.y > 0.); }
    return select(5u, 4u, v.z > 0.);
}

// 从灯看过去，`v` 方向上落在图的哪里、多深。
fn lamp_place(v: vec3<f32>, face: u32) -> vec3<f32> {
    // 六面共用同一透视，先转到正 Z 面。左右面以 Y 为上，顶底面以 X 为上。
    // 矩阵只取固定列，保持深度偏置和灯影图完全相同。
    let sign_axis = select(1., -1., (face & 1u) != 0u);
    let xy = select(select(v.xy, v.zx, face < 4u), vec2(-v.z, v.y), face < 2u);
    let ahead = sign_axis * select(select(v.z, v.y, face < 4u), v.x, face < 2u);
    let proj = near.faces[4];
    let p = vec3(xy.x * sign_axis * proj[0].x, xy.y * proj[1].y, ahead * proj[2].z + proj[3].z) / ahead;
    return vec3(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5, p.z);
}

const LAMP_TURN = 2.399963f;
// 两个循环共用螺旋方向。z、w 分别是搜索和滤波的归一化半径。
// 各档编译时确定采样数，低档不搜索，用 1 避免常量表达式除零。
const LAMP_SEARCH_STEPS = f32(max(LAMP_SEARCH, 1));
const LAMP_FILTER_STEPS = f32(LAMP_TAPS);
const LAMP_PATTERN = array(
    vec4(1.f, 0.f,
         sqrt(0.5f / LAMP_SEARCH_STEPS), sqrt(0.5f / LAMP_FILTER_STEPS)),
    vec4(cos(1.f * LAMP_TURN), sin(1.f * LAMP_TURN),
         sqrt(1.5f / LAMP_SEARCH_STEPS), sqrt(1.5f / LAMP_FILTER_STEPS)),
    vec4(cos(2.f * LAMP_TURN), sin(2.f * LAMP_TURN),
         sqrt(2.5f / LAMP_SEARCH_STEPS), sqrt(2.5f / LAMP_FILTER_STEPS)),
    vec4(cos(3.f * LAMP_TURN), sin(3.f * LAMP_TURN),
         sqrt(3.5f / LAMP_SEARCH_STEPS), sqrt(3.5f / LAMP_FILTER_STEPS)),
    vec4(cos(4.f * LAMP_TURN), sin(4.f * LAMP_TURN),
         sqrt(4.5f / LAMP_SEARCH_STEPS), sqrt(4.5f / LAMP_FILTER_STEPS)),
    vec4(cos(5.f * LAMP_TURN), sin(5.f * LAMP_TURN),
         sqrt(5.5f / LAMP_SEARCH_STEPS), sqrt(5.5f / LAMP_FILTER_STEPS)),
    vec4(cos(6.f * LAMP_TURN), sin(6.f * LAMP_TURN),
         sqrt(6.5f / LAMP_SEARCH_STEPS), sqrt(6.5f / LAMP_FILTER_STEPS)),
    vec4(cos(7.f * LAMP_TURN), sin(7.f * LAMP_TURN),
         sqrt(7.5f / LAMP_SEARCH_STEPS), sqrt(7.5f / LAMP_FILTER_STEPS)),
    vec4(cos(8.f * LAMP_TURN), sin(8.f * LAMP_TURN),
         sqrt(8.5f / LAMP_SEARCH_STEPS), sqrt(8.5f / LAMP_FILTER_STEPS)),
    vec4(cos(9.f * LAMP_TURN), sin(9.f * LAMP_TURN),
         sqrt(9.5f / LAMP_SEARCH_STEPS), sqrt(9.5f / LAMP_FILTER_STEPS)),
    vec4(cos(10.f * LAMP_TURN), sin(10.f * LAMP_TURN),
         sqrt(10.5f / LAMP_SEARCH_STEPS), sqrt(10.5f / LAMP_FILTER_STEPS)),
    vec4(cos(11.f * LAMP_TURN), sin(11.f * LAMP_TURN),
         sqrt(11.5f / LAMP_SEARCH_STEPS), sqrt(11.5f / LAMP_FILTER_STEPS)),
    vec4(cos(12.f * LAMP_TURN), sin(12.f * LAMP_TURN),
         sqrt(12.5f / LAMP_SEARCH_STEPS), sqrt(12.5f / LAMP_FILTER_STEPS)),
    vec4(cos(13.f * LAMP_TURN), sin(13.f * LAMP_TURN),
         sqrt(13.5f / LAMP_SEARCH_STEPS), sqrt(13.5f / LAMP_FILTER_STEPS)),
    vec4(cos(14.f * LAMP_TURN), sin(14.f * LAMP_TURN),
         sqrt(14.5f / LAMP_SEARCH_STEPS), sqrt(14.5f / LAMP_FILTER_STEPS)),
    vec4(cos(15.f * LAMP_TURN), sin(15.f * LAMP_TURN),
         sqrt(15.5f / LAMP_SEARCH_STEPS), sqrt(15.5f / LAMP_FILTER_STEPS)),
);

fn lamp_tap(j: i32, taps: i32, search: bool) -> vec3<f32> {
    if taps <= 16 {
        let tap = LAMP_PATTERN[j];
        return vec3(tap.xy, select(tap.w, tap.z, search));
    }
    let t = f32(j) * LAMP_TURN;
    return vec3(cos(t), sin(t), sqrt((f32(j) + 0.5) / f32(taps)));
}

// 每个轴最多移动 radius；主轴至少比次轴多两倍半径时，整片仍在同一面。
fn lamp_face_margin(a: vec3<f32>, ahead: f32) -> f32 {
    let next = max(min(a.x, a.y), min(max(a.x, a.y), a.z));
    return ahead - next - 1e-5;
}

// 已确认整片在同一面。只在能查完所有双线性过滤 texel 时尝试全暗早退。
fn lamp_fully_blocked(v: vec3<f32>, ahead: f32, radius: f32, bias: f32, face: u32, layer: i32) -> bool {
    if radius * LAMP_EDGE >= 3. * (ahead - radius) { return false; }
    let center = lamp_place(v, face).xy;
    // 透视除法：任一分子至多变 radius，分母至少为 ahead - radius。
    // 六面略宽于 90 度，分子缩放小于 1。
    let ndc = abs(center * 2. - 1.);
    let extent = 0.5 * (1. + ndc) * radius / (ahead - radius);
    // 双线性以 texel 中心为基准。额外留出子像素取整余量。
    let first = floor((center - extent) * LAMP_EDGE - 0.5625);
    let last = floor((center + extent) * LAMP_EDGE - 0.4375) + 1.;
    if any(last - first > vec2(3.)) || any(first < vec2(0.)) || any(first + 3. >= vec2(LAMP_EDGE)) {
        return false;
    }
    // 深度随主轴距离增大；按原 bias 计算最浅的可能深度并留出浮点余量。
    let z = lamp_place(v * ((1. - radius / ahead) * bias), face).z - 1e-5;
    if z <= 0. || z > 1. { return false; }
    let uv = (first + 1.) / LAMP_EDGE;
    let a = textureGatherCompare(lamp_maps, shadow_cmp, uv, layer, z);
    if any(a != vec4(0.)) { return false; }
    let b = textureGatherCompare(lamp_maps, shadow_cmp, uv, layer, z, vec2<i32>(2, 0));
    let c = textureGatherCompare(lamp_maps, shadow_cmp, uv, layer, z, vec2<i32>(0, 2));
    let d = textureGatherCompare(lamp_maps, shadow_cmp, uv, layer, z, vec2<i32>(2, 2));
    return all(max(b, max(c, d)) == vec4(0.));
}

// 相对灯 `v` 处看得见灯的多少，0..1。遮挡物离得越远影子边缘越软。
fn lamp_seen(k: i32, v: vec3<f32>) -> f32 {
    let away = length(v);
    let dir = v / away;
    let side = normalize(cross(dir, select(vec3(0., 1., 0.), vec3(1., 0., 0.), abs(dir.y) > 0.9)));
    let over = cross(side, dir);
    let a = abs(v);
    let ahead = max(a.x, max(a.y, a.z));
    let center_face = lamp_face(v);
    let layer = k * 6;
    let margin = lamp_face_margin(a, ahead);
    let search_same_face = margin > 2.0002 * LAMP_SIZE;
    var blocked = 0.;
    var blockers = 0.;
    for (var j = 0; j < LAMP_SEARCH; j++) {
        let tap = lamp_tap(j, LAMP_SEARCH, true);
        let r = tap.z * LAMP_SIZE;
        let q = v + (side * tap.x + over * tap.y) * r;
        var face = center_face;
        if !search_same_face { face = lamp_face(q); }
        let s = lamp_place(q, face);
        let z = textureLoad(lamp_maps, vec2<i32>(clamp(s.xy, vec2(0.), vec2(0.999)) * LAMP_EDGE), layer + i32(face), 0);
        let d = LAMP_NEAR * LAMP_FAR / (LAMP_FAR - z * (LAMP_FAR - LAMP_NEAR));
        if d < ahead - 0.06 { blocked += d; blockers += 1.; }
    }
    if LAMP_SEARCH > 0 && blockers == 0. { return 1.; }
    let d = select(ahead, blocked / max(blockers, 1.), blockers > 0.);
    let spread = clamp(LAMP_SIZE * (ahead - d) / max(d, 0.2), 1.2 * ahead / LAMP_EDGE, 0.7);
    let bias = 1. - 0.03 / ahead;
    let radius = spread * 1.0001;
    let single_face = bias > 0. && margin > 2. * radius;
    // 搜到了部分无遮蔽的点时直接滤波。全命中只用来筛选值得查的足迹。
    if LAMP_SEARCH > 0 && LAMP_TAPS > 4 && blockers == f32(LAMP_SEARCH) && single_face
        && lamp_fully_blocked(v, ahead, radius, bias, center_face, layer + i32(center_face)) {
        return 0.;
    }
    var open = 0.;
    for (var j = 0; j < LAMP_TAPS; j++) {
        let tap = lamp_tap(j, LAMP_TAPS, false);
        let r = tap.z * spread;
        let q = (v + (side * tap.x + over * tap.y) * r) * bias;
        var face = center_face;
        if !single_face { face = lamp_face(q); }
        let s = lamp_place(q, face);
        open += textureSampleCompareLevel(lamp_maps, shadow_cmp, s.xy, layer + i32(face), s.z);
    }
    return open / f32(LAMP_TAPS);
}

// 灯光在屋里弹来弹去，照到背着灯的墙上的那部分。
const LAMP_BOUNCE = 0.3;

fn bright_of(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

struct FromLamps {
    light: vec3<f32>, // 直接照到、已按材质反射的亮度，不含遮蔽
    rest: vec3<f32>,  // 这里的方块光换成多亮：来自这几盏灯的已经逐盏算过，只留一点四处弹开的，颜色随灯
}

// 没被挡住时灯有多亮，不分颜色。`d` 是离灯几格。
fn lamp_bright(lamp: NearLamp, d: f32) -> f32 {
    let edge = 1. - smoothstep(0.75, 1., d / (lamp.at.w + 1.));
    return edge * lamp.color.w / (1. + LAMP_FALL * d * d);
}

// 这里的方块光有几成是这盏灯照出来的。
fn lamp_known(lamp: NearLamp, to: vec3<f32>, block: f32) -> f32 {
    let steps = abs(to.x) + abs(to.y) + abs(to.z);
    let level = (lamp.at.w - steps) / 15.;
    return lamp.color.w * smoothstep(-0.13, -0.05, level - block);
}

// 四处弹开的光随哪盏灯的颜色：取按步数算最近的那盏。
struct Bounced {
    color: vec3<f32>,
    nearest: f32,
    hue: f32, // 认定是它的把握
}

// 几块挨着的灯合成一盏后，路程会差几格：颜色放宽了认，亮度才按 `lamp_known` 扣。
fn bounce_of(was: Bounced, lamp: NearLamp, to: vec3<f32>, block: f32) -> Bounced {
    let level = (lamp.at.w - abs(to.x) - abs(to.y) - abs(to.z)) / 15.;
    let hue = lamp.color.w * smoothstep(-0.40, -0.25, level - block);
    // 正在淡入淡出的灯两边清单里各有几成，加起来。
    if level == was.nearest { return Bounced(was.color, level, min(was.hue + hue, 1.)); }
    if level < was.nearest { return was; }
    return Bounced(lamp.color.rgb, level, hue);
}

// `eye_to` 是相对相机的位置，`face` 是几何面的法线，`block` 是方块光。
fn near_lamps(s: Skin, v: vec3<f32>, eye_to: vec3<f32>, face: vec3<f32>, block: f32, pixel: vec2<f32>) -> FromLamps {
    let world = eye_to + g.eye_time.xyz;
    var light = vec3(0.);
    var known = 0.;
    let all = lamp_light(block);
    var bounced = Bounced(vec3(1.), -1., 0.);
    // 方块光按走格子的步数衰减，斜着看得见灯的地方也可能是 0，不能拿它当照不到。
    if !on(FX_LAMP) { return FromLamps(light, all); }
    for (var k = 0; k < LAMP_COUNT; k++) {
        let lamp = near.lamps[k];
        if lamp.color.w <= 0. { continue; }
        let center = lamp.at.xyz - world;
        let to = panel_light(lamp, center, eye_to);
        let d = length(to);
        if d > lamp.at.w + 1. { continue; }
        known = max(known, lamp_known(lamp, to, block));
        bounced = bounce_of(bounced, lamp, to, block);
        // 叶片透光，背面来的灯也要算。
        if dot(face, to) <= 0. && s.thin <= 0. { continue; }
        if (lamp.side.w > 257. || lamp.side.w < 0.) && dot(center, lamp.side.xyz) > 0.05 { continue; }
        var bright = lamp_bright(lamp, d);
        if bright < 1e-4 { continue; }
        bright *= lamp_crossing(world, face, lamp.at.xyz);
        let side = face * select(-0.04, 0.04, dot(face, to) > 0.);
        // 灯影图的投影原点仍在板心，整块板共用一次可见性查询。
        light += material_direct(s, v, to / max(d, 1e-3), lamp.color.rgb * bright * lamp_seen(k, side - center));
    }
    let more = more_lamps(s, v, eye_to, face, block, pixel, bounced);
    // 同一盏灯可能两边各算了几成，加起来才是全部。
    known = min(known + more.known, 1.);
    let tint = more.bounced.color * (bright_of(all) / max(bright_of(more.bounced.color), 1e-4));
    return FromLamps(light + more.light, mix(all, tint, more.bounced.hue) * mix(1., LAMP_BOUNCE, known));
}

// 画阴影图。发光的面和灯自己那一格里的东西不挡自己的光。
struct LampFace {
    faces: mat4x4<f32>,
    at: vec4<f32>,
}
@group(3) @binding(0) var<uniform> casting: LampFace;

struct LampCaster {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) apart: vec3<f32>,
}

@vertex fn lamp_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> LampCaster {
    let flags = i.a.w >> 2u;
    var o: LampCaster;
    o.apart = i.pos + (origins[inst].xyz - casting.at.xyz);
    o.clip = select(casting.faces * vec4(o.apart, 1.), vec4(2., 2., 2., 1.), (flags & EMISSIVE) != 0u);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@fragment fn lamp_shadow_fs(i: LampCaster) {
    let a = abs(i.apart);
    if max(a.x, max(a.y, a.z)) < 0.499 || tile_alpha(i.uv, i.tile) < 0.5 { discard; }
}
