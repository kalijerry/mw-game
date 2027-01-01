// 用透光面上的局部曲率估计光束截面。玻璃只在倒角附近弯折，冰面还有低频起伏。
// 染色图的空通道按最大值混合，重叠层不重复放大。0 保留给完全关闭。
fn focus_at(uv: vec2<f32>, glass: bool) -> vec2<f32> {
    let gain = select(media.items[0].w, media.items[0].z, glass);
    if gain <= 0. { return vec2(0.); }
    let p = fract(uv) - 0.5;
    let edge = max(abs(p.x), abs(p.y));
    let bevel = 1. - smoothstep(0.015, 0.105, abs(edge - 0.37));
    let ripple = cos(6.283185 * (p.x + p.y)) * cos(6.283185 * (p.x - p.y));
    let bend = select(0.55 * ripple + 0.35 * (bevel - 0.35), bevel - 0.35, glass);
    let curvature = 1. + 0.4 * gain * bend;
    return select(vec2(0., curvature), vec2(curvature, 0.), glass);
}

// 聚焦和散开成对出现。沿光轴渐入并随距离淡出，钳住焦点附近的极值。
fn focus_gain(pair: vec2<f32>, distance_z: f32) -> f32 {
    let bend = select(vec2(0.), pair - 1., pair > vec2(0.));
    let focus = smoothstep(0.0015, 0.009, distance_z) * (1. - smoothstep(0.019, 0.08, distance_z));
    let area = 1. - clamp(bend.x + bend.y, -0.45, 0.4) * focus;
    return 1. / area;
}
