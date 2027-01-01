// 叶片内的多次散射用宽的包裹漫反射和朝前的窄瓣近似。
// 从原有体色分一部分能量给薄片，沿用同一份入射光、阴影和天空遮蔽。
fn thin_scatter(s: Skin, body: vec3<f32>, through: vec3<f32>, nl: f32, forward: f32) -> vec3<f32> {
    let share = 0.45 * g.physical.z * s.thin * (1. - s.metal);
    let wrap = clamp((nl + 0.45) / 1.45, 0., 1.);
    let phase = 0.34 + 0.66 * forward * forward;
    let scatter = s.albedo * wrap + through * phase * (1. - wrap);
    return mix(body, scatter, share);
}

// 雪面和浅色晶体透光很浅；深色夹杂物与金属没有这层透光。
fn crystal_thin(color: vec3<f32>, metal: f32) -> f32 {
    return 0.28 * g.physical.z * smoothstep(0.32, 0.8, max(color.b, color.g)) * (1. - metal);
}
