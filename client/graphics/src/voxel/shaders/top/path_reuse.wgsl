const PATH_REUSE = false;

// 轮换内外散射层，现有时域超分用接收面的运动和深度重投影其颜色。
// 不保存命中或重新连接旧射线。整块错开双层刷新，相邻像素也提供另一层的样本。
var<private> path_surface: bool;

fn path_receiver(to: vec3<f32>, face: vec3<f32>, n: vec3<f32>, code: u32, mat: vec4<f32>, metal: f32) {
    // 在全屏打光的统一控制流中计算。复用几何贴图的数据，识别斜面与转面，也保留表面的边界。
    let dx = dpdxFine(to);
    let dy = dpdyFine(to);
    let normal_change = fwidthFine(n);
    let material_change = fwidthFine(vec3(mat.x, metal, mat.w));
    if code == LOFTY || mat.x < 0.30 || mat.w > 0. || metal < 0.9 { return; }
    // 方块和斜面用解码后的几何朝向，TURNED（含 BRUSH_TURNED）用像素法线。
    // 深度差投到其法线，避免把连续斜坡当成深度边。像素法线也须局部连续。
    let span = vec2(length(dx), length(dy));
    let slip = abs(vec2(dot(face, dx), dot(face, dy)));
    path_surface = all(span < vec2(0.40)) && all(slip <= 0.001 + 0.16 * span)
        && dot(normal_change, vec3(1.)) <= 0.24 && all(material_change <= vec3(0.035, 0.08, 0.));
}

fn path_phase(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, flat_side: bool, rays: f32) -> f32 {
    if !path_surface || !flat_side || rays != 2. || tracing.turn == 0. || s.rough < 0.30
        || dot(face, v) < 0.38 || mover_brushed { return -1.; }
    let p = vec2<u32>(sun_pixel);
    let size = textureDimensions(depth_map);
    if any(p == vec2(0u)) || any(p + 1u >= size) { return -1.; }
    let frame = u32(tracing.turn) - 1u;
    let tile = p / 16u;
    let refresh = frame + tile.x * 3u + tile.y * 5u;
    // 每八帧双层刷新一次。每两帧换一次棋盘格尺寸，减少匀速平移时连续选中同层的情况。
    if (refresh & 7u) == 0u || (any_movers() && on_mover(to)) { return -1.; }
    let cells = (p.x ^ p.y) >> ((frame / 2u) & 1u);
    return f32((frame ^ cells ^ (frame / 8u)) & 1u);
}
