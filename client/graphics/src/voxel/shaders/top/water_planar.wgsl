// 平面倒影：从主水面底下翻上来看的一张画面（镜头在水里时是从上面翻下去看），画法见 voxel/water/planar.rs。
struct PlanarView {
    eye_proj: mat4x4<f32>, // 以 eye 为原点
    rays: Lens,
    eye: vec4<f32>, // 倒过来的视点；w 是水面高度，没有这张时非常低
}
// 各处的水有几成像海、是什么水色，算法见 voxel/water/seas.rs。每格一个区块列，四个数挤在一起。
const SEA_MAP = 64;
struct Seas {
    corner: vec4<f32>, // 左上角是哪一列；z 是远海的水面高度，没有时非常高
    cells: array<vec4<u32>, SEA_MAP * SEA_MAP / 4>,
    rivers: array<vec4<u32>, SEA_MAP * SEA_MAP / 16>,
}
struct Planar {
    views: array<PlanarView, 2>,
    lively: array<vec4<f32>, 4>, // 几个高度的水面：x 高度，y 波纹是大海的几分之几
    sunk: vec4<f32>, // 镜头头顶的水：高度（不在水里时非常低）、天光、方块光，w 空着
    seas: Seas,
}
@group(2) @binding(8) var<uniform> planar: Planar;
@group(2) @binding(9) var planar_color: texture_2d_array<f32>;
@group(2) @binding(10) var planar_depth: texture_depth_2d_array;

// 没有东西挡着的反射光线当作在这么远处碰上。
const OPEN_SKY = 2000.;

// 灯在水里的倒影按多亮的灯算（开方后的倍数）。画面上的灯为了看清花纹压得不刺眼，
// 照这个亮度倒映、再被波纹打散，就淹没在天光里了。
const LAMP_LIFT = 1.7;

// 画倒影用的几何：和 solid_fs 一样，只是去掉水面这一边的部分。
@fragment fn planar_fs(i: Solid) -> Layers {
    var seen = solid_layers(i);
    seen.light.z = min(seen.light.z * LAMP_LIFT, 1.);
    return above_water(i, seen);
}
@fragment fn planar_frame_fs(i: Solid) -> Layers { return above_water(i, frame_layers(i)); }

fn above_water(i: Solid, seen: Layers) -> Layers {
    let to = from_eye(i.clip.xy * vec2(lens.right.w, lens.down.w), i.clip.z);
    // 往水面那一侧多留一个半像素，远处的水边才不会漏出一线天；远处的深度也分不清这么小的高低。
    let lap = 1.5 * length(lens.down.xyz) * lens.down.w * ahead_of(i.clip.z);
    let side = select(1., -1., g.eye_time.y > lens.corner.w);
    if (g.eye_time.y + to.y - lens.corner.w) * side < -lap { discard; }
    return seen;
}

// 最小的水塘波纹有多大，与 levels.rs 相同。
const STILL = 0.3;

// 这处水面的波纹有多大：1 是大海，水塘小得多。
fn liveliness(height: f32) -> f32 {
    var size = STILL;
    var near = 0.3;
    for (var k = 0; k < 4; k++) {
        let off = abs(height - planar.lively[k].x);
        if off < near {
            near = off;
            size = planar.lively[k].y;
        }
    }
    return size;
}
fn water_cell(c: vec2<i32>) -> vec4<f32> {
    let q = clamp(c, vec2(0), vec2(SEA_MAP - 1));
    let k = q.y * SEA_MAP + q.x;
    return unpack4x8unorm(planar.seas.cells[k / 4][k % 4]);
}
// 这个地方的水：x 有几成像海，yzw 是第 1 到 3 种水色各占几成。
fn water_at(place: vec3<f32>) -> vec4<f32> {
    let p = place.xz / 16. - 0.5 - planar.seas.corner.xy;
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    return mix(mix(water_cell(c), water_cell(c + vec2(1, 0)), f.x),
        mix(water_cell(c + vec2(0, 1)), water_cell(c + vec2(1, 1)), f.x), f.y);
}
// 河湖是 0，大海是 1。
fn sea_at(place: vec3<f32>) -> f32 { return water_at(place).x; }
// 四张波形图各剩几成。大浪要很长的风程，细波很快就长足；
// 比水塘大又不是海的多是河，水流搅得比同样风吹的海面还碎。
// 大海另加的起伏：长浪高，细波照旧，斜阳下才看得出一道道波纹。
const SWELL = vec4(0.45, 0.4, 0.15, 0.);
fn chop(size: f32, sea: f32) -> vec4<f32> {
    let t = clamp((size - STILL) / (1. - STILL), 0., 1.);
    // 晨雾里河面的波光要短碎均匀：一格以内的波多加几倍，几格宽的压低，不然亮处连成一道道斜长条。
    let shown = 1. + vec4(-3., -0.3, 3.6, 1.) * misty() * risen();
    let stirred = vec4(0.3, 0.9, 1.4, 1.4) * shown * smoothstep(0., 0.35, t) * (1. - sea);
    return (STILL + (1. - STILL) * pow(vec4(t), vec4(1.2, 0.8, 0.35, 0.3))) * (0.85 + stirred + SWELL * sea);
}

// 这处水面该看哪一张倒影，都不合适时为 -1。
// 贴着高处水岸的一圈会高出八分之一格，流水会低一点，也算。
fn on_planar(height: f32) -> i32 {
    let off = abs(vec2(planar.views[0].eye.w, planar.views[1].eye.w) - height);
    if min(off.x, off.y) > 0.15 { return -1; }
    return select(0, 1, off.y < off.x);
}

fn planar_uv(k: i32, p: vec3<f32>) -> vec3<f32> {
    let c = planar.views[k].eye_proj * vec4(p - planar.views[k].eye.xyz, 1.);
    return vec3(vec2(c.x, -c.y) / max(c.w, 1e-3) * 0.5 + 0.5, c.w);
}

// 从水面到倒影里深度点的向量。
fn planar_offset(k: i32, uv: vec2<f32>, depth: f32, start: vec3<f32>) -> vec3<f32> {
    let r = planar.views[k].rays;
    let ahead = r.planes.x * r.planes.y / (r.planes.y - depth * (r.planes.y - r.planes.x));
    let hit = planar.views[k].eye.xyz + (r.corner.xyz + r.right.xyz * uv.x + r.down.xyz * uv.y) * ahead;
    return hit - start;
}

fn planar_depth_reach(k: i32, uv: vec2<f32>, depth: f32, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    if depth >= 1. { return OPEN_SKY; }
    return max(dot(planar_offset(k, uv, depth, start), dir), 0.);
}

struct PlanarStart {
    near: vec3<f32>,
    offset: vec3<f32>,
    empty: bool,
}

// 同一个像素所有波面都从这里出发。投影和起点深度只查一次，沿射线的距离仍分方向算。
fn planar_start(k: i32, start: vec3<f32>) -> PlanarStart {
    if k < 0 { return PlanarStart(); }
    let near = planar_uv(k, start);
    let uv = clamp(near.xy, vec2(0.), vec2(0.9999));
    let texel = vec2<i32>(uv * vec2<f32>(textureDimensions(planar_depth)));
    let depth = textureLoad(planar_depth, texel, k, 0);
    if depth >= 1. { return PlanarStart(near, vec3(0.), true); }
    return PlanarStart(near, planar_offset(k, uv, depth, start), false);
}

// 画面 `uv` 处的东西沿 `dir` 离 `start` 多远。
fn planar_look(k: i32, uv: vec2<f32>, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    let at = clamp(uv, vec2(0.), vec2(0.9999));
    let depth = textureLoad(planar_depth, vec2<i32>(at * vec2<f32>(textureDimensions(planar_depth))), k, 0);
    return planar_depth_reach(k, at, depth, start, dir);
}

// 光线在倒影画面里每走几个像素看一次，最多看几次。
const PLANAR_STRIDE = 6.;
// 比这近（格）的东西挡住了光线的去处时就当它是那样东西：草丛后面多半还是草。
const PLANAR_CLUMP = 48.;

// 沿 `dir` 离开 `start` 的光线走多远碰上东西。每个波面各找各的：只按平的水面猜一次的话，
// 倒影的边会跟着平水面的边走，树干成了笔直的方条，不会被波纹打碎。
fn planar_reach(k: i32, start: vec3<f32>, dir: vec3<f32>, origin: PlanarStart, far: vec3<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(planar_depth));
    let near = origin.near;
    if near.z <= 0. || far.z <= near.z { return OPEN_SKY; }
    // 整段反射射线都在平面倒影画面外时直接跳过步进。
    if any(min(near.xy, far.xy) >= vec2(1.)) || any(max(near.xy, far.xy) <= vec2(0.)) { return OPEN_SKY; }
    let path = (far.xy - near.xy) * size;
    let steps = clamp(ceil(length(path) / PLANAR_STRIDE), 1., PLANAR_STEPS);
    // 贴着岸脚和礁石脚：东西就在眼前，一步就会迈过去，先看脚下。
    let foot = select(max(dot(origin.offset, dir), 0.), OPEN_SKY, origin.empty);
    let at_foot = foot * far.z / (OPEN_SKY * near.z + foot * (far.z - near.z)) * length(path);
    if at_foot < PLANAR_STRIDE { return foot; }
    var before = 0.;
    var found = OPEN_SKY;
    // 相邻两步的取样位置只依赖投影，可以先一起读深度，再按从近到远的顺序判定。
    // 最后一对若只剩一步，第二次读取复用第一步的坐标，不参与命中和回退。
    for (var n = 1.; n <= steps; n += 2.) {
        let s = vec2(n, min(n + 1., steps)) / steps;
        let a = mix(near.xy, far.xy, s.x);
        let b = mix(near.xy, far.xy, s.y);
        if any(a < vec2(0.)) || any(a >= vec2(1.)) { break; }
        // 第二步可能出界。读取前夹到图内，第一步没命中时再用原坐标判断是否越界。
        let uv = clamp(vec4(a, b), vec4(0.), vec4(0.9999));
        let da = textureLoad(planar_depth, vec2<i32>(uv.xy * size), k, 0);
        let db = textureLoad(planar_depth, vec2<i32>(uv.zw * size), k, 0);
        // 在画面上走了 s 成时，实际走了多远。走过的遮挡物背面仍不算命中。
        let gone = s * OPEN_SKY * near.z / (far.z - s * (far.z - near.z));
        found = planar_depth_reach(k, uv.xy, da, start, dir);
        if found > 0. && found <= gone.x && found >= before * 0.7 { return found; }
        if n + 1. > steps || any(b < vec2(0.)) || any(b >= vec2(1.)) { break; }
        found = planar_depth_reach(k, uv.zw, db, start, dir);
        if found > 0. && found <= gone.y && found >= gone.x * 0.7 { return found; }
        before = gone.y;
    }
    // 步子太大会漏：平的水面该映出的那样东西，落点对得上就还是它。
    if foot < OPEN_SKY {
        let again = planar_look(k, planar_uv(k, start + dir * foot).xy, start, dir);
        if abs(again - foot) < 0.15 * foot { return again; }
    }
    return select(OPEN_SKY, found, found < PLANAR_CLUMP);
}

// 画面 `uv` 处取颜色用到的四个像素里，最近的那样东西沿 `dir` 离 `start` 多远。
fn nearest_reach(k: i32, uv: vec2<f32>, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    let last = vec2<i32>(textureDimensions(planar_depth)) - 1;
    let corner = vec2<i32>(floor(uv * vec2<f32>(last + 1) - 0.5));
    var depth = 1.;
    for (var n = 0; n < 4; n++) {
        depth = min(depth, textureLoad(planar_depth, clamp(corner + vec2(n & 1, n >> 1u), vec2(0), last), k, 0));
    }
    return planar_depth_reach(k, uv, depth, start, dir);
}

struct Mirrored {
    color: vec4<f32>, // 已乘不透明度；a 为 0 的地方没有东西
    inside: f32,      // 0 表示落在这张画面外，不知道有没有
    reach: f32,       // 离水面多远
}

// 远处的水面照实按波纹打散，礁石和树的倒影就只剩一片糊影，认不出形状。
// 这是画面上的取舍：越远，光线 `d` 越往平水面反射的方向 `still` 收，最多收到只剩 `GATHERED` 成。
const GATHERED = 0.35;
fn gathered(d: vec3<f32>, still: vec3<f32>, far: f32) -> vec3<f32> {
    return normalize(mix(still, d, mix(1., GATHERED, smoothstep(10., 45., far))));
}

// 沿 `dir` 看到的倒影。
fn planar_seen(k: i32, start: vec3<f32>, dir: vec3<f32>, origin: PlanarStart) -> Mirrored {
    let far = planar_uv(k, start + dir * OPEN_SKY);
    let reach = planar_reach(k, start, dir, origin, far);
    // 没有命中时仍需天空落点的边缘权重，直接沿用步进前的投影。
    var at = far;
    if reach != OPEN_SKY { at = planar_uv(k, start + dir * reach); }
    if at.z <= 0. { return Mirrored(vec4(0.), 0., 0.); }
    let edge = min(at.xy, 1. - at.xy);
    let inside = smoothstep(0., 0.02, edge.x) * smoothstep(0., 0.02, edge.y);
    if inside == 0. || reach >= OPEN_SKY { return Mirrored(vec4(0.), inside, reach); }
    let color = textureSampleLevel(planar_color, panorama_sampler, at.xy, k, 0.);
    // 距离只按倒影的不透明度累加，透明处不用再查附近四个深度。
    if color.a == 0. { return Mirrored(color * inside, inside, reach); }
    // 盖雾按取颜色的四个像素里最近的算，不然草叶边上会蒙上一块灰。
    return Mirrored(color * inside, inside, nearest_reach(k, at.xy, start, dir));
}

// 看不清的起伏分成 `count` 档时第 `k` 档偏几个标准差，各档一样常见；`dither` 在档内错开，-0.5 到 0.5。
fn tilt_of(k: i32, count: i32, dither: f32) -> f32 {
    if count == 2 { return f32(2 * k - 1) + dither; }
    return array(-1.36, -0.38, 0.38, 1.36)[k] + 0.8 * dither;
}
