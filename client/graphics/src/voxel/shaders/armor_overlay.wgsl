// 载具各向异性装甲受损叠加层：条带纹路、接缝暗化、裂隙/断口、凹陷暗化与弹着焦痕。
// 顶点 light 约定为 [block_light, sky_light]，与 mw-scene 和 Metal 端一致。
// 前面拼接 frame.wgsl。

struct ArmorOverlayIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) params: vec4<f32>, // x: damage, y: dent, z: scorch, w: oriented seam_mask (0..15)
    @location(4) light: vec2<f32>,  // x: block_light, y: sky_light
}

struct ArmorOverlayOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) params: vec4<f32>,
    @location(4) light: vec2<f32>,
}

fn armor_seam_factor(uv: vec2<f32>, mask: u32, width: f32) -> f32 {
    var s = 0.0;
    if (mask & 1u) != 0u { s = max(s, 1.0 - smoothstep(0.0, width, uv.x)); }
    if (mask & 2u) != 0u { s = max(s, 1.0 - smoothstep(0.0, width, 1.0 - uv.x)); }
    if (mask & 4u) != 0u { s = max(s, 1.0 - smoothstep(0.0, width, uv.y)); }
    if (mask & 8u) != 0u { s = max(s, 1.0 - smoothstep(0.0, width, 1.0 - uv.y)); }
    return s;
}

fn armor_shade(uv: vec2<f32>, params: vec4<f32>) -> vec4<f32> {
    let damage = clamp(params.x, 0.0, 1.0);
    let dent = clamp(params.y, 0.0, 1.0);
    let scorch = clamp(params.z, 0.0, 1.0);
    let seam_mask = u32(round(params.w));

    // 沿条主轴 (uv.x) 呈现轻微纹路与横向条间暗缝。
    let grain = 0.5 + 0.5 * sin(uv.y * 25.132741);
    let grain_alpha = grain * 0.09 * max(damage, dent);

    let seam_w = mix(0.07, 0.16, damage);
    let seam = armor_seam_factor(uv, seam_mask, seam_w);

    // 损伤度 > 0.3 时沿条间方向浮现暗化裂隙；== 1.0 时加深为断口。
    let jag = 0.045 * sin(uv.x * 31.415926) + 0.02 * sin(uv.x * 75.398224);
    let fissure_dist = abs(uv.y - (0.5 + jag));
    let fissure_t = clamp((damage - 0.3) / 0.7, 0.0, 1.0);
    let fissure = fissure_t * (1.0 - smoothstep(0.015, mix(0.045, 0.11, fissure_t), fissure_dist));
    let fracture = smoothstep(0.97, 1.0, damage) * (1.0 - smoothstep(0.04, 0.09, fissure_dist));

    // 沿条轴略微拉长的塑性凹陷暗化与亮边倒角。
    let d_uv = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(1.35, 1.95);
    let d_r = length(d_uv);
    let dent_core = dent * (1.0 - smoothstep(0.08, 0.68, d_r));
    let dent_rim = dent * smoothstep(0.50, 0.66, d_r) * (1.0 - smoothstep(0.66, 0.80, d_r))
        * clamp((d_uv.y - d_uv.x) * 0.5 + 0.5, 0.0, 1.0);

    // 弹着焦痕。
    let scorch_r = length(uv - vec2<f32>(0.5, 0.5)) + 0.05 * sin(uv.x * 19.0) * sin(uv.y * 23.0);
    let char_mask = scorch * (1.0 - smoothstep(0.10, 0.62, scorch_r));

    var rgb = vec3<f32>(0.16, 0.17, 0.19);
    rgb = mix(rgb, vec3<f32>(0.05, 0.05, 0.06), max(seam, fissure));
    rgb = mix(rgb, vec3<f32>(0.01, 0.01, 0.015), fracture);
    rgb = mix(rgb, vec3<f32>(0.08, 0.09, 0.11), dent_core * 0.8);
    rgb = mix(rgb, vec3<f32>(0.36, 0.39, 0.43), dent_rim * 0.55);
    rgb = mix(rgb, vec3<f32>(0.04, 0.03, 0.025), char_mask * 0.9);

    var alpha = grain_alpha;
    alpha = max(alpha, seam * mix(0.45, 0.88, damage));
    alpha = max(alpha, fissure * 0.86);
    alpha = max(alpha, fracture * 0.98);
    alpha = max(alpha, dent_core * 0.52);
    alpha = max(alpha, dent_rim * 0.30);
    alpha = max(alpha, char_mask * 0.78);
    return vec4<f32>(rgb, clamp(alpha, 0.0, 0.98));
}

@vertex
fn armor_overlay_vs(i: ArmorOverlayIn) -> ArmorOverlayOut {
    return ArmorOverlayOut(on_film(i.pos), i.pos, i.normal, i.uv, i.params, i.light);
}

@fragment
fn armor_overlay_fs(i: ArmorOverlayOut) -> @location(0) vec4<f32> {
    let col = armor_shade(i.uv, i.params);
    if col.a < 0.01 { discard; }
    let block = max(i.light.x, held_level(i.world));
    let lit = mix(0.08, 1.0, max(i.light.y * g.sun.w, block));
    let dist = distance(i.world, g.eye_time.xyz);
    let fog_f = smoothstep(g.range.x, g.range.y, dist);
    let rgb = mix(col.rgb * lit, g.fog.rgb, fog_f);
    return vec4<f32>(encode(rgb).rgb, col.a);
}
