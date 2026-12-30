const PATH_REUSE = false;

// 轮换内外散射层，现有时域超分用接收面的运动和深度重投影其颜色。
// 不保存命中或重新连接旧射线。整块错开双层刷新，相邻像素也提供另一层的样本。
var<private> path_surface: bool;
var<private> path_single: bool;

fn path_receiver(to: vec3<f32>, face: vec3<f32>, n: vec3<f32>, code: u32, mat: vec4<f32>) {
    // 面编号 8 起包含斜面和转面（含已解码的拉丝转面），用像素法线判断连续性。轴向面用几何法线。
    let turned = code > BRUSH_TURNED;
    let geometric = select(face, n, turned);
    let span = fwidthFine(to);
    let bend = dot(fwidthFine(geometric), vec3(1.));
    // 只用打光阶段已有的材质和法线。TAA 在揭露遮挡的像素上拒绝历史。
    let joint = bend > 0.45 || max(span.x, max(span.y, span.z)) > 0.7;
    // 接缝处只对粗糙度大于 0.34 的表面轮换采样，较光滑的接缝保留两层高光。
    path_surface = code != LOFTY && mat.w <= 0. && mat.x >= 0.15 && (!joint || mat.x > 0.34);
}

fn path_phase(flat_side: bool, rays: f32) -> f32 {
    if !path_surface || !flat_side || rays != 2. || tracing.turn == 0. || mover_brushed { return -1.; }
    let p = vec2<u32>(sun_pixel);
    let frame = u32(tracing.turn) - 1u;
    // 8×8 像素块错开刷新，每块每八帧完整采两层。
    let tile = p / 8u;
    let refresh = frame + tile.x * 3u + tile.y * 5u;
    if (refresh & 7u) == 0u { return -1.; }
    // 每两帧切换单像素和 2×2 棋盘格，减少匀速平移时连续选中同层的情况。
    let cells = (p.x ^ p.y) >> ((frame / 2u) & 1u);
    return f32((frame ^ cells ^ (frame / 8u)) & 1u);
}
