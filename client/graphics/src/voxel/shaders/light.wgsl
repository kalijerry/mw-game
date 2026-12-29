// 方块受光与空气：把顶点给出的天光、灯光和直射光合起来，再按距离融进天色。
// 水面碎光和漫反射共用同一点的影子。背光的水面也可能映出太阳。
fn sunlight_at(i: Out, reflects: bool) -> f32 {
    if i.sun.r > 0. || (reflects && i.sky > 0.) { return sunlit(i.shadow, i.world); }
    return 0.;
}

fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    return lit_surface(i, tex, sunlight_at(i, false));
}

fn lit_surface(i: Out, tex: vec4<f32>, visibility: f32) -> vec3<f32> {
    var light = i.ambient;
    let held = held_level(i.world);
    if held > 0. { light += lamp_colour(held); }
    if i.sun.r > 0. { light += i.sun * visibility; }
    // 岩浆、灯这类自己发光的方块比周围亮一截。
    let glow = select(1., 1.6, (i.flags & EMISSIVE) != 0u && on(FX_LAMP));
    return to_linear(tex.rgb) * light * glow;
}

fn haze(c: vec3<f32>, to: vec3<f32>) -> vec3<f32> {
    let d = length(to);
    let improved = on(FX_IMPROVED_FOG);
    let start = select(g.range.x, g.range.x * 0.72, improved);
    let f = smoothstep(start, g.range.y, d);
    // 雾带之前先有一层薄霭，开启天际融合雾效后更柔和地混入天空背景色。
    let thin = select(0.22, 0.42, improved) * smoothstep(select(0.15, 0.08, improved), 1., d / max(g.range.y, 1e-3));
    let amount = max(f, thin);
    if amount <= 0. { return c; }
    return mix(c, sky_glow(to / max(d, 1e-3)), amount);
}

// 阴影图边缘淡出成全亮，不留一道线。
fn shadow_edge(s: vec3<f32>) -> f32 {
    // 沿光线方向也有尽头，超出的地方图里没有东西可比。
    return max(smoothstep(0.85, 1., max(abs(s.x - 0.5), abs(s.y - 0.5)) * 2.), smoothstep(0.95, 1., s.z));
}
