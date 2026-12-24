// 原生 Metal 世界体素着色器：支持 ChunkMesh、TileSet 纹理数组、方向光阴影 PCF、
// 天气湿润、水面反射/折射近似与 MetalFX 运动矢量。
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

struct ChunkPush {
    offset: vec4<f32>,
}

struct HandLampPush {
    pos_emission: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: SceneUniforms;
@group(0) @binding(1) var tiles0: texture_2d_array<f32>;
@group(0) @binding(2) var tile_sampler: sampler;
@group(0) @binding(3) var<uniform> chunk: ChunkPush;
@group(0) @binding(4) var tiles1: texture_2d_array<f32>;
@group(0) @binding(5) var tiles2: texture_2d_array<f32>;
@group(0) @binding(6) var tiles3: texture_2d_array<f32>;
@group(0) @binding(7) var shadow_tex: texture_depth_2d;
@group(0) @binding(8) var<uniform> hand_lamp: HandLampPush;

const TILE_PAGE: u32 = 2048u;

struct WorldIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) texture_index: u32,
    @location(4) ao: f32,
    @location(5) light: vec2<f32>,
    @location(6) tint: vec3<f32>,
    @location(7) flags: u32,
}

struct WorldVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) texture_index: u32,
    @location(4) ao: f32,
    @location(5) light: vec2<f32>,
    @location(6) tint: vec3<f32>,
    @location(7) @interpolate(flat) flags: u32,
    @location(8) curr_clip: vec4<f32>,
    @location(9) prev_clip: vec4<f32>,
}

struct WorldOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

fn clip_to_uv(clip: vec4<f32>) -> vec2<f32> {
    let ndc = clip.xy / max(abs(clip.w), 1e-6);
    return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

fn face_shade(n: vec3<f32>) -> f32 {
    let w = n * n;
    let y_shade = select(0.55, 1.0, n.y > 0.0);
    return w.x * 0.78 + w.z * 0.66 + w.y * y_shade;
}

@vertex
fn vs_world(v: WorldIn) -> WorldVarying {
    var pos = v.position + chunk.offset.xyz;
    let t = u.eye_time.w;
    if (v.flags & 1u) != 0u {
        pos.x += sin(t * 1.7 + pos.z * 0.9 + pos.y) * 0.04;
        pos.z += cos(t * 1.3 + pos.x * 0.8) * 0.04;
    }
    if (v.flags & 2u) != 0u {
        pos.y += sin(t * 1.1 + pos.x * 0.7 + pos.z * 0.5) * 0.03 - 0.08;
    }
    let rel = vec4<f32>(pos - u.eye_time.xyz, 1.0);
    let clip = u.view_proj * rel;
    let curr_clip = u.unjittered_vp * vec4<f32>(pos, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(pos, 1.0);
    return WorldVarying(
        clip,
        pos,
        v.normal,
        v.uv,
        v.texture_index,
        v.ao,
        v.light,
        v.tint,
        v.flags,
        curr_clip,
        prev_clip,
    );
}

fn sample_shadow(world_pos: vec3<f32>, n: vec3<f32>, sun: vec3<f32>) -> f32 {
    if u.shadow_params.x < 0.5 || u.shadow_params.w <= 0.001 {
        return 1.0;
    }
    let ndl = max(dot(n, sun), 0.0);
    if ndl <= 0.001 {
        return 1.0 - u.shadow_params.w * 0.5;
    }
    let sc = u.light_vp * vec4<f32>(world_pos, 1.0);
    let ndc = sc.xyz / max(abs(sc.w), 1e-6);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if uv.x <= 0.01 || uv.x >= 0.99 || uv.y <= 0.01 || uv.y >= 0.99 || ndc.z <= 0.0 || ndc.z >= 1.0 {
        return 1.0;
    }
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let fade = smoothstep(0.01, 0.08, edge);
    let bias = max(u.shadow_params.y * (1.5 - ndl), u.shadow_params.y * 0.5);
    let dim = vec2<i32>(textureDimensions(shadow_tex));
    let center = vec2<i32>(uv * vec2<f32>(dim));
    var lit = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let p = clamp(center + vec2<i32>(dx, dy), vec2<i32>(0), dim - vec2<i32>(1));
            let d = textureLoad(shadow_tex, p, 0);
            lit += select(0.0, 1.0, ndc.z - bias <= d);
        }
    }
    let factor = lit / 9.0;
    return 1.0 - (1.0 - factor) * u.shadow_params.w * fade;
}

fn shade_world_lit(in: WorldVarying, tex_rgb: vec3<f32>) -> vec3<f32> {
    let n = normalize(in.normal);
    let sky_level = clamp(in.light.x, 0.0, 1.0);
    let block_level = select(clamp(in.light.y, 0.0, 1.0), 1.0, (in.flags & 4u) != 0u);
    let overcast = clamp(u.weather_params.x, 0.0, 1.0);
    let wetness = clamp(u.weather_params.y, 0.0, 1.0);
    let day = max(u.sun_dir.w, 0.12);
    let sun = normalize(u.sun_dir.xyz);
    let shadow = mix(1.0, sample_shadow(in.world, n, sun), sky_level * (1.0 - overcast * 0.75));
    let lamp_power = hand_lamp.pos_emission.w;
    let lamp_dist = length(in.world - hand_lamp.pos_emission.xyz);
    let lamp_level = select(0.0, clamp(lamp_power * (1.0 - lamp_dist / 12.0), 0.0, 1.0), lamp_power > 0.01);
    let level = max(max(sky_level * day * mix(0.68, 1.0, shadow), block_level * 0.92), lamp_level * 0.9);
    let lit = mix(0.07, 1.0, pow(level, 1.35));
    let sun_boost = max(dot(n, sun), 0.0) * 0.30 * day * sky_level * shadow * (1.0 - overcast * 0.7);
    let is_liquid = (in.flags & 2u) != 0u;
    let light_color = select(in.tint * vec3<f32>(1.0, 0.93, 0.82), vec3<f32>(1.0, 0.93, 0.82), is_liquid);
    let warm_tint = mix(vec3<f32>(1.0), light_color, max(block_level, lamp_level) * 0.65);
    var base_rgb = select(tex_rgb, tex_rgb * in.tint, is_liquid);
    // 露天表面受雨打湿后略微压暗并带微弱天空反光。
    let damp = select(wetness * sky_level * clamp(n.y, 0.0, 1.0), 0.0, is_liquid);
    base_rgb *= 1.0 - damp * 0.16;
    var rgb = base_rgb * (lit + sun_boost) * face_shade(n) * in.ao * warm_tint;
    if damp > 0.01 {
        let view_dir = normalize(u.eye_time.xyz - in.world);
        let ndv = max(dot(n, view_dir), 0.0);
        let sheen = pow(1.0 - ndv, 3.0) * damp * 0.18 * day;
        rgb += u.sky_horizon.rgb * sheen;
    }
    return rgb;
}

fn shade_world(in: WorldVarying, tex_rgb: vec3<f32>) -> vec3<f32> {
    let rgb = shade_world_lit(in, tex_rgb);
    let dist = length(in.world - u.eye_time.xyz);
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    return mix(rgb, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
}

fn shade_water_surface(in: WorldVarying, tex: vec4<f32>) -> vec4<f32> {
    let t = u.eye_time.w;
    let n0 = normalize(in.normal);
    let view_vec = u.eye_time.xyz - in.world;
    let dist = length(view_vec);
    let v = view_vec / max(dist, 1e-4);
    let sun = normalize(u.sun_dir.xyz);
    let day = max(u.sun_dir.w, 0.12);
    let overcast = clamp(u.weather_params.x, 0.0, 1.0);

    // 多向波纹法线扰动（仅影响水体表面反射/折射近似）。
    let p = in.world.xz;
    let w1 = sin(p.x * 1.9 + p.y * 0.7 + t * 2.1);
    let w2 = cos(p.x * 0.8 - p.y * 2.3 + t * 1.7);
    let w3 = sin((p.x + p.y) * 3.1 - t * 2.8) * 0.5;
    let ripple = vec3<f32>((w1 + w3) * 0.06, 0.0, (w2 - w3) * 0.06);
    let n = normalize(n0 + ripple * clamp(abs(n0.y), 0.25, 1.0));

    // Schlick 菲涅耳近似：掠射角偏向天空反射，俯视角偏向折射深色水体。
    let ndv = max(dot(n, v), 0.0);
    let fresnel = clamp(0.06 + 0.94 * pow(1.0 - ndv, 4.0), 0.06, 0.88);
    let r = reflect(-v, n);
    let sky_h = clamp(r.y * 1.2 + 0.1, 0.0, 1.0);
    let refl = mix(u.sky_horizon.rgb, u.sky_zenith.rgb, sky_h);

    // 焦散与折射近似色带。
    let ca = sin(p.x * 3.4 + t * 1.6 + sin(p.y * 2.1 - t * 1.1));
    let cb = cos(p.y * 3.1 - t * 1.4 + sin(p.x * 2.5 + t * 1.3));
    let caustic = max(ca * cb, 0.0) * 0.12 * day * clamp(in.light.x, 0.0, 1.0);
    let base_lit = shade_world_lit(in, tex.rgb);
    let deep_tint = mix(vec3<f32>(0.05, 0.26, 0.42), base_lit * vec3<f32>(0.78, 0.96, 1.05), ndv);
    var rgb = mix(deep_tint + vec3<f32>(0.18, 0.42, 0.52) * caustic, refl, fresnel * 0.72);

    // 太阳高光反射（阴天自动减弱）。
    let h = normalize(sun + v);
    let spec = pow(max(dot(n, h), 0.0), 48.0) * (1.0 - overcast * 0.82) * day * clamp(in.light.x, 0.0, 1.0);
    rgb += vec3<f32>(1.0, 0.94, 0.82) * spec * 1.15;

    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    rgb = mix(rgb, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    let alpha = clamp(mix(tex.a, 0.92, fresnel * 0.65) * (1.0 - fog * 0.55), 0.15, 0.96);
    return vec4<f32>(rgb, alpha);
}

fn sample_tile(uv: vec2<f32>, idx: u32) -> vec4<f32> {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let page = idx / TILE_PAGE;
    let slice = idx % TILE_PAGE;
    if page == 0u {
        let safe = min(slice, max(textureNumLayers(tiles0), 1u) - 1u);
        return textureSampleGrad(tiles0, tile_sampler, uv, i32(safe), dx, dy);
    } else if page == 1u {
        let safe = min(slice, max(textureNumLayers(tiles1), 1u) - 1u);
        return textureSampleGrad(tiles1, tile_sampler, uv, i32(safe), dx, dy);
    } else if page == 2u {
        let safe = min(slice, max(textureNumLayers(tiles2), 1u) - 1u);
        return textureSampleGrad(tiles2, tile_sampler, uv, i32(safe), dx, dy);
    } else {
        let safe = min(slice, max(textureNumLayers(tiles3), 1u) - 1u);
        return textureSampleGrad(tiles3, tile_sampler, uv, i32(safe), dx, dy);
    }
}

@fragment
fn fs_world_opaque(in: WorldVarying) -> WorldOut {
    let tex = sample_tile(in.uv, in.texture_index);
    if tex.a < 0.5 {
        discard;
    }
    let rgb = shade_world(in, tex.rgb);
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return WorldOut(vec4<f32>(rgb, 1.0), mv);
}

@fragment
fn fs_world_translucent(in: WorldVarying) -> WorldOut {
    let tex = sample_tile(in.uv, in.texture_index);
    if tex.a < 0.02 {
        discard;
    }
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    let is_liquid = (in.flags & 2u) != 0u;
    let is_glow = (in.flags & 4u) != 0u;
    if is_liquid && !is_glow {
        return WorldOut(shade_water_surface(in, tex), mv);
    }
    let rgb = shade_world(in, tex.rgb);
    let dist = length(in.world - u.eye_time.xyz);
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    return WorldOut(vec4<f32>(rgb, tex.a * (1.0 - fog * 0.6)), mv);
}
