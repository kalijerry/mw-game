// 与 water/optics/mod.rs 的开关同序。半径为零时沿用原有水面。
const WET_TRACE = 1u;
const WET_BEND = 2u;
const WET_SUN = 4u;
const WET_RGB = 8u;
const WET_ABOVE = 16u;
const WET_BELOW = 32u;
const WET_BEAMS = 64u;
const WET_POOLS = 128u;

fn wet_on(bit: u32) -> bool {
    return (u32(g.water_optics.y) & bit) != 0u;
}

fn wet_reach(d: f32) -> f32 {
    let r = max(g.water_optics.x, 1.);
    return 1. - smoothstep(r * 0.75, r, d);
}

// 返回体素穿过的第一个实心面。未加载和待写入的区块不能当作墙。
fn wet_hit(start: vec3<f32>, dir: vec3<f32>, limit: f32) -> f32 {
    let slots = arrayLength(&wet_slots);
    if slots < u32(GRID_SPAN.x * GRID_SPAN.y * GRID_SPAN.z) { return -1.; }
    let inv = 1. / select(dir, vec3(1e-6), abs(dir) < vec3(1e-6));
    var t = 0.025;
    for (var k = 0; k < 16 && t < limit; k++) {
        let p = start + t * dir;
        let cell = vec3<i32>(floor(p));
        if wet_cell(cell) == ~0u {
            let chunk = cell >> vec3<u32>(4u);
            let slot = grid_fine_slot(chunk, slots);
            if any(wet_slots[slot].chunk != chunk) || wet_slots[slot].mask.z != 0u { return -1.; }
            return t;
        }
        let delta = (vec3<f32>(cell) + step(vec3(0.), dir) - p) * inv;
        t += min(delta.x, min(delta.y, delta.z)) + 0.002;
    }
    return -1.;
}

// 屏幕之外、相机背后和近裁面不读贴图；调用处回到原像素。
fn wet_uv(p: vec4<f32>, size: vec2<f32>) -> vec2<f32> {
    if p.w <= 1e-4 { return vec2(-1.); }
    let uv = vec2(p.x, -p.y) / p.w * 0.5 + 0.5;
    let pad = 0.5 / size;
    if all(uv >= pad) && all(uv <= 1. - pad) { return uv; }
    return vec2(-1.);
}

// 近平面用直视深度预测交点，再沿折射方向修正一次。
// 遇到前景或深度跳变才走格子，且只用能在原画面验证深度的命中。
fn traced_wet_uv(i: Water, dir: vec3<f32>, hint: vec4<f32>, size: vec2<f32>) -> vec2<f32> {
    let origin = i.clip.xy / size;
    if g.water_optics.x <= 0. {
        if hint.w <= 1e-5 { return origin; }
        let w = select(hint.w, max(hint.w, 0.05), dot(i.facing, dir) > 0.);
        return clamp(vec2(hint.x, -hint.y) / w * 0.5 + 0.5, vec2(0.), vec2(0.9999));
    }
    let d = distance(i.world, g.eye_time.xyz);
    let fallback = wet_uv(hint, size);
    let edge = min(origin, 1. - origin);
    let border = smoothstep(0., 0.11, min(edge.x, edge.y));
    let approx = mix(origin, select(origin, fallback, fallback.x >= 0.), border);
    if !wet_on(WET_TRACE) || d >= g.water_optics.x { return approx; }
    let direct = textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0);
    let to = i.world - g.eye_time.xyz;
    let advance = dot(dir, i.facing);
    if abs(advance) < 0.05 { return approx; }
    let t = dot(from_eye(origin, direct) - to, i.facing) / advance;
    let limit = min(12., g.water_optics.x);
    let estimate = clamp(t, 0.01, limit);
    var uv = wet_uv(on_film(i.world + dir * estimate), size);
    if uv.x >= 0. {
        let depth = textureLoad(behind_depth, vec2<i32>(uv * size), 0);
        if depth >= 1. && direct >= 1. { return mix(approx, uv, wet_reach(d) * border); }
        let target_t = dot(from_eye(uv, depth) - to, i.facing) / advance;
        if depth > i.clip.z && target_t > 0. && abs(target_t - estimate) < 0.25 + 0.1 * estimate {
            let refined = wet_uv(on_film(i.world + dir * target_t), size);
            if refined.x >= 0. { return mix(approx, refined, wet_reach(d) * border); }
        }
    }
    let hit = wet_hit(i.world, dir, limit);
    if hit <= 0. { return approx; }
    let placed = on_film(i.world + dir * hit);
    uv = wet_uv(placed, size);
    if uv.x < 0. { return origin; }
    let z = textureLoad(behind_depth, vec2<i32>(uv * size), 0);
    if abs(ahead_of(z) - placed.w) > max(0.15, 0.01 * d) { return origin; }
    return mix(approx, uv, wet_reach(d) * border);
}

// 16 格周期整除原点步长。两组不同方向的波纹共用水中光柱和水面光斑的相位。
fn wet_ripple(p: vec2<f32>) -> vec2<f32> {
    let q = fract(p / 16.) * 6.283185;
    return sin(vec2(dot(q, vec2(9., 4.)), dot(q, vec2(-5., 13.))) + vec2(1.4, -1.8) * g.eye_time.w);
}

// 反推水面入射点。波浪改变法线，偏移量随深度增加，远处渐退。
fn wet_sun_way(at: vec3<f32>, deep: f32, reach: f32) -> vec3<f32> {
    let flat = sun_in_water();
    let p = at.xz + flat.xz * deep / flat.y;
    let slope = wet_ripple(p) * (0.045 * reach);
    let n = normalize(vec3(slope.x, 1., slope.y));
    return -refract(-g.sun.xyz, n, INTO_WATER);
}

fn water_focus(at: vec3<f32>, deep: f32, light: vec2<f32>, width: f32) -> vec3<f32> {
    if g.water_optics.x <= 0. { return vec3(caustic_on(at, deep, light, width)); }
    if !wet_on(WET_SUN) || deep <= CAUSTIC_START { return vec3(1.); }
    let reach = wet_reach(distance(g.eye_time.xyz, at));
    let sun = day.main_light.g * max(g.sun.y, 0.) * smoothstep(0.35, 0.95, light.x);
    if reach * sun <= 1e-5 { return vec3(1.); }
    let up = vec3(0., 1., 0.);
    var way = sun_in_water();
    var shadow = at;
    if wet_on(WET_BEND) {
        way = wet_sun_way(at, deep, reach);
        shadow += way * (deep * reach / max(way.y, 0.1));
    }
    let lit = sun * caustic_shadow(shadow_place(shadow, up), shadow) * cloud_shade(shadow);
    if lit == 0. { return vec3(1.); }
    let share = lit / (lit + surrounding(up, vec4(light, 0., 0.), 1.).g + 1e-5);
    let p = at.xz + way.xz * deep / max(way.y, 0.1);
    return 1. + share * reach * (caustic_rgb(p, deep, width, wet_on(WET_RGB)) - 1.);
}

// 先裁到聚光锥和水中可见段，再在每个光锥里取三个点，窄束也不会落在两步之间。
// 复用已有灯号和锥体求交。每束只在中点检查侧向遮挡。
fn wet_shafts(dir: vec3<f32>, reach: f32, extinct: vec3<f32>) -> vec3<f32> {
    var shafts = vec3(0.);
    for (var k = 0u; k < 4u; k++) {
        let id = wet_lamps.beams[k];
        if id == 0u { break; }
        let lamp = wet_lamps.moving[id - 1u];
        let offset = g.eye_time.xyz - lamp.at.xyz;
        let span = beam_span(lamp, offset, dir, min(reach, g.water_optics.x));
        if span.y <= span.x { continue; }
        let mid = (span.x + span.y) * 0.5;
        let centre = g.eye_time.xyz + dir * mid;
        let to = lamp.at.xyz - centre;
        let d = length(to);
        if on(FX_SHADOW) && d > 0.6 && wet_hit(centre, to / d, d - 0.55) > 0. { continue; }
        let step = (span.y - span.x) / 3.;
        let sway = wet_ripple(centre.xz);
        let shift = vec3(sway.x, sway.y, 0.) * (0.012 * d);
        var sum = 0.;
        for (var j = 0; j < 3; j++) {
            let q = g.eye_time.xyz + dir * (span.x + (f32(j) + 0.5) * step);
            sum += local_weight(lamp, q + shift, vec3(0.), 1.);
        }
        let ripple = 1. + 0.18 * (sway.x + sway.y);
        shafts += exp(-extinct * (mid + d)) * lamp.power.rgb * (sum * step * wet_reach(mid) * ripple);
    }
    return shafts / (1. + 0.06 * max(shafts.r, max(shafts.g, shafts.b)));
}
