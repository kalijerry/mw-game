// 近处用降水粒子同一张高度表，覆盖屋檐、雪区与不下雨的列。
// 远处和未采集雨遮时保守要求直射天光。原点偏移是 4096 的整倍数，不影响模 32。
fn exposed_sky(sky: f32, at: vec3<f32>) -> f32 {
    if g.rain_surface.x == 0. { return sky; }
    if sky < 0.985 || g.far.w <= 0. { return 0.; }
    let world = g.eye_time.xyz + at;
    let cell = vec2<i32>(floor(world.xz));
    let offset = cell - vec2<i32>(floor(g.eye_time.xz));
    if g.rain_surface.w > 0. && all(offset >= vec2(-16)) && all(offset < vec2(16)) {
        let column = u32((cell.y & 31) * 32 + (cell.x & 31));
        let height = surface_groups.rain_height[column >> 2u][column & 3u];
        if world.y + 0.025 < height { return 0.; }
    }
    return sky;
}

// 雨后有多湿：0 干，0.5 湿透，再往上是积水，1 时完全是水面。露天才湿，屋檐下和洞里是干的。
// 水先积在缝里（`deep` 是贴图上凹下去多少格，远处凹凸画平了也不变），再漫上来。
fn dampness(p: Spot, sky: f32, top: f32, deep: f32, soaks: bool) -> f32 {
    let wet = g.far.w * smoothstep(0.93, 0.99, sky);
    if wet <= 0. { return 0.; }
    // 细丝之间留着空气，不会像石头那样湿得发亮。
    if soaks { return 0.3 * wet; }
    if g.rain_surface.x > 0. && (top == 0. || g.rain_surface.y == 0.) { return 0.5 * wet; }
    // 积水连成片，边缘由两层大小不同的起伏决定，越湿漫得越开。
    let low = soft_noise(lattice(p, 1, 5, vec2(0.))) * 0.7 + soft_noise(lattice(p, 5, 8, vec2(17.))) * 0.3;
    let edge = 1. - wet * select(0.62, g.rain_surface.y, g.rain_surface.x > 0.);
    let pool = top * wet * smoothstep(edge, edge + 0.12, low + min(deep * 5., 0.3));
    return 0.5 * wet + 0.5 * pool * (2. - wet);
}

// 雨点在积水上砸出的一圈圈涟漪，给出法线的偏移。雨停了就平静下来。
fn drops(p: Spot, away: f32) -> vec3<f32> {
    let rain = select(smoothstep(0.5, 0.9, g.shadow.w), g.rain_surface.z, g.rain_surface.x > 0.) * (1. - smoothstep(12., 30., away));
    if rain <= 0. { return vec3(0.); }
    var bend = vec2(0.);
    for (var k = 0; k < 3; k++) {
        // 三层网格错开，每格每隔一阵落一滴，位置每次都换。
        let q = lattice(p, 9, 4, f32(k) * vec2(3.7, 9.1));
        let cell = q.cell;
        let clock = g.eye_time.w * 1.3 + cell_hash(cell + k * 57) * 8.;
        let turn = i32(floor(clock));
        let age = clock - floor(clock);
        let seed = cell + turn * vec2(31, 17);
        let spot = vec2(cell_hash(seed), cell_hash(seed + 91)) * 0.5 + 0.25;
        let out = q.at - spot;
        let r = length(out);
        let front = r - age * 0.5;
        let ring = sin(front * 55.) * exp(-front * front * 180.) * (1. - age) * (1. - smoothstep(0.2, 0.25, r));
        bend += out / max(r, 1e-3) * ring;
    }
    return vec3(bend.x, 0., bend.y) * 0.07 * rain;
}

// 薄玻璃与冰的外表面。反射水膜的部分从透射光中扣除，不让背后的光也亮一遍。
fn wet_slab(i: Thick, slab: Slab) -> Slab {
    if g.rain_surface.x == 0. || g.far.w < 0.003 || i.normal.y < -0.1 { return slab; }
    let open = exposed_sky(i.light.x, i.near);
    if open <= 0. { return slab; }
    let dist = length(i.near);
    let v = -i.near / max(dist, 0.001);
    var n = i.normal;
    if n.y > 0.99 && dist < 30. && g.rain_surface.y > 0. {
        let eye = floor(g.eye_time.xz);
        let spot = Spot(vec2<i32>(eye) + g.origin.xz * 4096, i.near.xz + (g.eye_time.xz - eye));
        n = normalize(n + drops(spot, dist) * g.rain_surface.y);
    }
    let edge = 1. - clamp(dot(n, v), 0., 1.);
    let share = (0.02 + 0.21 * edge * edge * edge) * g.far.w;
    let ray = reflect(-v, n);
    let sky = albedo(mix(g.horizon.rgb, g.zenith.rgb, clamp(ray.y, 0., 1.)));
    return Slab(mix(slab.add, sky, share), slab.left * (1. - share));
}
