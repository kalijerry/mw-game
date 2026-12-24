// 原生 Metal 载具各向异性装甲受损叠加层着色器：与 WGPU 端保持相同顶点与视觉语义。
// 顶点 light 约定为 [block_light, sky_light]，与 mw-scene 和 WGPU 端一致。
struct SceneUniforms {
    view_proj: mat4x4<f32>,
    unjittered_vp: mat4x4<f32>,
    prev_unjittered_vp: mat4x4<f32>,
    inv_vp: mat4x4<f32>,
    prev_sky_vp: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    fog_color: vec4<f32>,
    fog_params: vec4<f32>,
    shadow_params: vec4<f32>,
    weather_params: vec4<f32>,
    water_params: vec4<f32>,
    cloud_params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: SceneUniforms;

struct ArmorOverlayIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) params: vec4<f32>, // x: damage, y: dent, z: scorch, w: oriented seam_mask (0..15)
    @location(4) light: vec2<f32>,  // x: block_light, y: sky_light
}

struct ArmorOverlayVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) params: vec4<f32>,
    @location(4) light: vec2<f32>,
    @location(5) curr_clip: vec4<f32>,
    @location(6) prev_clip: vec4<f32>,
}

struct ArmorOverlayOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

fn clip_to_uv(clip: vec4<f32>) -> vec2<f32> {
    let ndc = clip.xy / max(abs(clip.w), 1e-6);
    return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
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

    let grain = 0.5 + 0.5 * sin(uv.y * 25.132741);
    let grain_alpha = grain * 0.09 * max(damage, dent);

    let seam_w = mix(0.07, 0.16, damage);
    let seam = armor_seam_factor(uv, seam_mask, seam_w);

    let jag = 0.045 * sin(uv.x * 31.415926) + 0.02 * sin(uv.x * 75.398224);
    let fissure_dist = abs(uv.y - (0.5 + jag));
    let fissure_t = clamp((damage - 0.3) / 0.7, 0.0, 1.0);
    let fissure = fissure_t * (1.0 - smoothstep(0.015, mix(0.045, 0.11, fissure_t), fissure_dist));
    let fracture = smoothstep(0.97, 1.0, damage) * (1.0 - smoothstep(0.04, 0.09, fissure_dist));

    let d_uv = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(1.35, 1.95);
    let d_r = length(d_uv);
    let dent_core = dent * (1.0 - smoothstep(0.08, 0.68, d_r));
    let dent_rim = dent * smoothstep(0.50, 0.66, d_r) * (1.0 - smoothstep(0.66, 0.80, d_r))
        * clamp((d_uv.y - d_uv.x) * 0.5 + 0.5, 0.0, 1.0);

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
fn vs_armor_overlay(i: ArmorOverlayIn) -> ArmorOverlayVarying {
    let rel = vec4<f32>(i.pos - u.eye_time.xyz, 1.0);
    let clip = u.view_proj * rel;
    let curr_clip = u.unjittered_vp * vec4<f32>(i.pos, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(i.pos, 1.0);
    return ArmorOverlayVarying(clip, i.pos, i.normal, i.uv, i.params, i.light, curr_clip, prev_clip);
}

@fragment
fn fs_armor_overlay(in: ArmorOverlayVarying) -> ArmorOverlayOut {
    let col = armor_shade(in.uv, in.params);
    if col.a < 0.01 { discard; }
    let lit = mix(0.08, 1.0, max(in.light.y * max(u.sun_dir.w, 0.12), in.light.x));
    let dist = length(in.world - u.eye_time.xyz);
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    let final_rgb = mix(col.rgb * lit, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return ArmorOverlayOut(vec4<f32>(final_rgb, col.a), mv);
}
