// 外圈深度压进了远裁剪面，后续屏幕雾无法区分同一深度附近的远山。
// 普通雾已经覆盖绘制深度，只补 band_depth 压掉的那段路。
fn aerial_share(hit: Ground) -> f32 {
    let d = hit.flat_distance;
    let shown = max(length(hit.at.xz - u.eye.xz), 1.);
    let run = max(0., d - max(shown, 2048.));
    // 用未压缩的高度估计贴地的雾量，抬高视点后仍能看清下面的群峰。
    let rise = (hit.at.y - u.eye.y) * (d / shown);
    let height = u.eye.y + rise;
    let valley = 1. - smoothstep(64., 265., height);
    let thick = mix(0.54, 1.0, valley) * mix(1., 0.68, smoothstep(400., 1400., u.eye.y));
    return run * thick / (run * thick + 6500.);
}

// 天光决定背光面的蓝色，靠近日月方向的光额外进入视线。
// 所有颜色来自本帧照明，阴天、夜间和水中倒影沿用同一份光照。
fn through_air(rgb: vec3<f32>, hit: Ground) -> vec3<f32> {
    if (u.rings.w <= 0. || hit.flat_distance <= 2048.) { return rgb; }
    // at 和 distance 使用同一份压缩距离。近处刚接管地面时交点可能就在眼前。
    let dir = (hit.at - u.eye.xyz) / max(hit.distance, 1.);
    let sun = clamp(dot(dir, u.sun.xyz), 0., 1.);
    let forward = sun * sun * sun * sun;
    let side = u.sky_side.rgb * vec3(0.69, 0.86, 1.08);
    let beam = u.main_light.rgb * (vec3(0.028, 0.052, 0.086) + 0.094 * forward);
    let scatter = side + beam;
    let share = aerial_share(hit);
    return mix(rgb, scatter, share);
}
