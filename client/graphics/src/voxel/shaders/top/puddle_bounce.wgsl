// 地面向邻近墙面和屋底的反光，保留原有草坡散射。
// 云洞照亮草坡时，草地把这几成日光反到旁边竖着的面上，带着泥和草的暖色。
const SLOPE_BOUNCE = vec3(0.105, 0.095, 0.060);
// 看面前这么多格处晒不晒得到太阳，要躲开这个面自己的影子。
const SLOPE_AHEAD = 1.5;

// 云洞照亮的草坡反到竖着的面 `p` 上的光。只有面前的地真的晒着太阳才有：屋里、载具里、树荫下没有；
// 高到云里，脚下也没有地面能反光。
fn slope_bounce(p: vec3<f32>, face: vec3<f32>, sky: f32) -> vec3<f32> {
    let part = day.cloud.w * (1. - under_clouds()) * sky * sky * (1. - abs(face.y))
        * (1. - smoothstep(CLOUD_LOW - 80., CLOUD_LOW - 20., p.y));
    if part <= 0.01 { return vec3(0.); }
    return day.main_light.rgb * ground_shade(p) * SLOPE_BOUNCE * (part * air_unshaded(p + face * SLOPE_AHEAD));
}

// 只在分层打光阶段查场景网格。水面通道用另一组绑定。
fn water_grid() -> bool {
    return tracing.steps > 0. && arrayLength(&grid_slots) >= 2048u;
}

fn in_pool(at: vec3<f32>) -> bool {
    let value = grid_cell(vec3<i32>(floor(at)));
    return (value & (GRID_WATER | 0xffffu)) == GRID_WATER;
}

// 从较低的一端向上找水面，遇到顶板或深水不猜。没有网格时只接受相机已在水中。
fn pool_depth(at: vec3<f32>) -> f32 {
    if !water_grid() {
        return max(g.water_optics.w - at.y, 0.);
    }
    if !in_pool(at) { return 0.; }
    let cell = vec3<i32>(floor(at));
    for (var i = 1; i <= 8; i++) {
        let c = grid_cell(cell + vec3(0, i, 0));
        if (c & 0xffffu) != 0u { break; }
        if (c & GRID_WATER) == 0u { return f32(i) - fract(at.y); }
    }
    return 0.;
}

// 水中光段伸到入射点，阴影查询沿同一条弯折后的光路。
fn pool_sun(world: vec3<f32>, face: vec3<f32>, face_sun: f32, sun: vec3<f32>, thin: f32) -> vec4<f32> {
    if sun.r + sun.b <= 1e-5 { return vec4(g.sun.xyz, 0.); }
    var incident = g.sun.xyz;
    var facing = face_sun;
    var entry = world;
    if wet_on(WET_BEND) {
        let reach = wet_reach(distance(world, g.eye_time.xyz));
        if reach > 0. {
            let deep = pool_depth(world + face * 0.055);
            if deep > 0. {
                let way = wet_sun_way(world, deep, reach);
                incident = mix(g.sun.xyz, way, reach);
                facing = dot(face, incident);
                entry += incident * (deep * reach / max(way.y, 0.1));
            }
        }
    }
    var lit = 0.;
    if facing > 0. || thin > 0. { lit = sunlit(shadow_place(entry, face), entry); }
    return vec4(incident, lit);
}

// 窄光束横截面在两个主方向的缩放，取有界面积倒数。波峰聚焦，波谷摊开。
fn ripple_gain(p: vec2<f32>, depth: f32) -> f32 {
    let curve = wet_ripple(p) * min(0.55, depth * 0.38);
    return min(2.5, 1. / ((1. + curve.x) * (1. + curve.y)));
}

// 只调制已有的可见灯光，不穿过挡板，也不增加灯影采样。水下灯反过来照桥底。
fn lamp_crossing(world: vec3<f32>, face: vec3<f32>, light: vec3<f32>) -> f32 {
    let down = light.y > world.y;
    if !wet_on(select(WET_BELOW, WET_ABOVE, down)) { return 1.; }
    let reach = wet_reach(distance(world, g.eye_time.xyz));
    if reach <= 0. { return 1.; }
    let lower = select(light, world + face * 0.055, down);
    let upper = select(world + face * 0.055, light, down);
    let depth = pool_depth(lower);
    let air = upper.y - lower.y - depth;
    if depth <= 0. || air <= 0. { return 1.; }
    // 浅水近轴折射，水中水平跨度按折射率缩短。
    let t = depth * INTO_WATER / (depth * INTO_WATER + air);
    let entry = mix(lower.xz, upper.xz, t);
    if water_grid() && !in_pool(vec3(entry.x, lower.y + depth - 0.05, entry.y)) { return 1.; }
    let spread = select(air, depth, down);
    let strength = 0.75 * reach * exp(-0.16 * spread);
    return 1. + (ripple_gain(entry, spread) - 1.) * strength;
}

// 保留淡入程度或聚光锥角，避免改动选灯次序。
fn pool_energy(power: vec4<f32>, world: vec3<f32>, face: vec3<f32>, lamp: vec3<f32>) -> vec4<f32> {
    return vec4(power.rgb * lamp_crossing(world, face, lamp), power.w);
}

// 只接收屏幕里确实存在、朝上、积了水的地面。薄湿膜没有聚焦能力。
// xyz 为水洼位置，w 为覆盖率。找不到时不从画面边缘取色。
fn visible_pool(world: vec3<f32>, face: vec3<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth_map));
    for (var k = 0; k < 3; k++) {
        let point = world + face * (0.55 + 0.5 * f32(k)) - vec3(0., 0.65 + 1.2 * f32(k), 0.);
        let uv = wet_uv(on_film(point), size);
        if uv.x < 0. { continue; }
        let found = vec2<i32>(uv * size);
        let z = textureLoad(depth_map, found, 0);
        if z >= 1. || unfold(textureLoad(shape_map, found, 0).xy).y < 0.85 { continue; }
        // 第一次只确定地面高度。按墙高连续移动反射点，避免三个搜索高度形成横带。
        let y = g.eye_time.y + from_eye(uv, z).y;
        let h = world.y - y;
        if h < 0.06 || h > 4.5 { continue; }
        let floor_at = world.xz + face.xz * (0.18 + 0.53 * h);
        let projected = wet_uv(on_film(vec3(floor_at.x, y, floor_at.y)), size);
        if projected.x < 0. { continue; }
        let pixel = vec2<i32>(projected * size);
        let depth = textureLoad(depth_map, pixel, 0);
        let to = from_eye(projected, depth);
        let at = g.eye_time.xyz + to;
        if abs(at.y - y) > 0.15 || at.y >= world.y - 0.06 || distance(at, world) > 4.5 || dot(at - world, face) < 0.12 { continue; }
        if unfold(textureLoad(shape_map, pixel, 0).xy).y < 0.85 { continue; }
        var pool = clamp(textureLoad(material_map, pixel, 0).w * 2. - 1., 0., 1.);
        let code = u32(textureLoad(albedo_map, pixel, 0).a * 255. + 0.5);
        if code == SOAKED + TURF {
            pool = max(pool, turf_pool(TURF, to, textureLoad(light_map, pixel, 0).x).depth);
        }
        if pool > 0.1 { return vec4(at, pool); }
    }
    return vec4(0.);
}

// 从积水指向墙的出射方向，先求镜面入射的方向，再按水面粗糙度展宽。
fn pool_glint(incident: vec3<f32>, aim: vec3<f32>) -> f32 {
    let alignment = max(dot(incident, aim), 0.);
    let a = alignment * alignment;
    return max(incident.y, 0.) * a * a * a * a;
}

fn puddle_bounce(world: vec3<f32>, face: vec3<f32>, dist: f32) -> vec3<f32> {
    if !wet_on(WET_POOLS) || g.far.w <= 0. || face.y > 0.25 || dist >= min(g.water_optics.x, 24.) {
        return vec3(0.);
    }
    let pool = visible_pool(world, face);
    if pool.w <= 0. { return vec3(0.); }
    let at = pool.xyz;
    let to = at - world;
    let d = length(to);
    let aim = to * vec3(1., -1., 1.) / d;
    let sun = pool_glint(g.sun.xyz, aim);
    var power = vec3(0.);
    let up = vec3(0., 1., 0.);
    if sun > 0.001 {
        power = day.main_light.rgb * sun * ground_shade(at) * air_sunlit(at + up * 0.05);
    }
    if on(FX_LAMP) {
        for (var k = 0; k < LAMP_COUNT; k++) {
            let lamp = near.lamps[k];
            if lamp.color.w <= 0. || lamp.at.y <= at.y { continue; }
            let delta = lamp.at.xyz - at;
            let size = length(delta);
            let w = lamp_bright(lamp, size) * pool_glint(delta / max(size, 1e-4), aim);
            if w <= 1e-4 { continue; }
            let side = lamp_face(-delta);
            let p = lamp_place(-delta, side);
            let lit = textureSampleCompareLevel(lamp_maps, shadow_cmp, p.xy, k * 6 + i32(side), p.z - 0.0005);
            power += lamp.color.rgb * (w * lit);
        }
    }
    var ids = vec2(0u);
    if near.area.w > 0. { ids = local_at(at); }
    for (var k = 0u; k < 4u; k++) {
        let id = (ids.x >> (8u * k)) & 255u;
        if id == 0u { break; }
        let lamp = near.moving[id - 1u];
        let w = local_weight(lamp, at, up, 0.);
        if w <= 0. { continue; }
        let direction = normalize(lamp.at.xyz - at);
        let glint = w * pool_glint(direction, aim);
        if glint <= 1e-4 { continue; }
        if water_grid() && on(FX_SHADOW) {
            let hit = walk_grid_visibility(at - g.eye_time.xyz + up * 0.04, direction,
                distance(at, lamp.at.xyz), vec3<i32>(floor(lamp.at.xyz)), false);
            if hit.end == MET_BLOCK { continue; }
        }
        power += lamp.power.rgb * glint;
    }
    let reach = wet_reach(dist) * (1. - smoothstep(18., 24., dist));
    let gain = 0.25 * pool.w * reach * ripple_gain(at.xz, d) / (1. + d * d * 0.25);
    return power * (gain * max(dot(to / d, face), 0.));
}
