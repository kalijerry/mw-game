// 在矩形上取一个代表入射光的方向。每轴独立按 (h² + x²)^(-3/2) 加权取光心，
// h 是离灯板的距离。贴近时向最近处移动，越过板边时连续，不逐格点亮材质。
fn panel_light(lamp: NearLamp, center: vec3<f32>, eye_to: vec3<f32>) -> vec3<f32> {
    // side.w = 宽 + 256 × 高。点光、单格灯和远处仍用原来的灯心。
    let view2 = dot(eye_to, eye_to);
    if lamp.side.w <= 257. || view2 >= 32. * 32. { return center; }
    let reach = lamp.at.w + 1.;
    let range2 = dot(center, center) / (reach * reach);
    if range2 >= 1. { return center; }
    let packed = u32(lamp.side.w);
    let w = f32(packed & 255u) * 0.5;
    let h = f32(packed >> 8u) * 0.5;
    var extent = vec3(w, h, 0.);
    if lamp.side.y != 0. { extent = vec3(w, 0., h); }
    if lamp.side.x != 0. { extent = vec3(0., w, h); }
    let gap = max(abs(center) - extent, vec3(0.));
    let height2 = vec3(dot(gap, gap) + 0.25);
    let lo = center - extent;
    let hi = center + extent;
    // 一维光心 = (lo × 到 hi 的距离 + hi × 到 lo 的距离) / 两端距离之和。
    let a = sqrt(lo * lo + height2);
    let b = sqrt(hi * hi + height2);
    let middle = (lo * b + hi * a) / (a + b);
    // 远处和灯影图的照射范围边缘平滑退回点光，沿用原有投影范围。
    let fade = max(smoothstep(16. * 16., 32. * 32., view2),
                   smoothstep(0.64, 1., range2));
    return mix(middle, center, fade);
}
