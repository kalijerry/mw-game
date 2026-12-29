// 原生 Metal 附着空间、动态实体网格、移动部件实例与旋转线框立方体着色器。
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

struct SpaceUniform {
    model: mat4x4<f32>,
    ring: vec4<f32>,
}

struct HandLampPush {
    pos_emission: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: SceneUniforms;
@group(0) @binding(1) var tiles0: texture_2d_array<f32>;
@group(0) @binding(2) var tile_sampler: sampler;
@group(0) @binding(3) var<uniform> space: SpaceUniform;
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

struct DynamicPrev {
    @location(12) prev_pos: vec3<f32>,
}

struct PartInst {
    @location(8) row0: vec4<f32>,
    @location(9) row1: vec4<f32>,
    @location(10) row2: vec4<f32>,
    @location(11) p_light: vec2<f32>,
}

struct OutVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) texture_index: u32,
    @location(4) ao: f32,
    @location(5) light: vec2<f32>,
    @location(6) tint: vec3<f32>,
    @location(7) @interpolate(flat) flags: u32,
    @location(8) @interpolate(flat) fog_scale: f32,
    @location(9) curr_clip: vec4<f32>,
    @location(10) prev_clip: vec4<f32>,
}

struct MrtOut {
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

fn sample_tile(uv: vec2<f32>, idx: u32) -> vec4<f32> {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let page = idx / TILE_PAGE;
    let slice = idx % TILE_PAGE;
    if page == 0u {
        return textureSampleGrad(tiles0, tile_sampler, uv, i32(min(slice, max(textureNumLayers(tiles0), 1u) - 1u)), dx, dy);
    } else if page == 1u {
        return textureSampleGrad(tiles1, tile_sampler, uv, i32(min(slice, max(textureNumLayers(tiles1), 1u) - 1u)), dx, dy);
    } else if page == 2u {
        return textureSampleGrad(tiles2, tile_sampler, uv, i32(min(slice, max(textureNumLayers(tiles2), 1u) - 1u)), dx, dy);
    }
    return textureSampleGrad(tiles3, tile_sampler, uv, i32(min(slice, max(textureNumLayers(tiles3), 1u) - 1u)), dx, dy);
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

@vertex
fn vs_space(v: WorldIn) -> OutVarying {
    let local = v.position + space.ring.xyz;
    let world = (space.model * vec4<f32>(local, 1.0)).xyz;
    let normal = normalize((space.model * vec4<f32>(v.normal, 0.0)).xyz);
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    let curr_clip = u.unjittered_vp * vec4<f32>(world, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(world, 1.0);
    return OutVarying(u.view_proj * rel, world, normal, v.uv, v.texture_index, v.ao, v.light, v.tint, v.flags, max(space.ring.w, 1.0), curr_clip, prev_clip);
}

@vertex
fn vs_dynamic(v: WorldIn, prev: DynamicPrev) -> OutVarying {
    let rel = vec4<f32>(v.position - u.eye_time.xyz, 1.0);
    let curr_clip = u.unjittered_vp * vec4<f32>(v.position, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(prev.prev_pos, 1.0);
    return OutVarying(u.view_proj * rel, v.position, v.normal, v.uv, v.texture_index, v.ao, v.light, v.tint, v.flags, 1.0, curr_clip, prev_clip);
}

@vertex
fn vs_part(v: WorldIn, inst: PartInst) -> OutVarying {
    let p = vec4<f32>(v.position, 1.0);
    let world = vec3<f32>(dot(inst.row0, p), dot(inst.row1, p), dot(inst.row2, p));
    let n = vec3<f32>(dot(inst.row0.xyz, v.normal), dot(inst.row1.xyz, v.normal), dot(inst.row2.xyz, v.normal));
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    let sky = max(v.light.x, inst.p_light.y);
    let blk = max(v.light.y, inst.p_light.x);
    let curr_clip = u.unjittered_vp * vec4<f32>(world, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(world, 1.0);
    return OutVarying(u.view_proj * rel, world, normalize(n), v.uv, v.texture_index, v.ao, vec2<f32>(sky, blk), v.tint, v.flags, 1.0, curr_clip, prev_clip);
}

fn shade_hit(in: OutVarying, tex_rgb: vec3<f32>) -> vec3<f32> {
    let n = normalize(in.normal);
    let sky_level = clamp(in.light.x, 0.0, 1.0);
    let block_level = select(clamp(in.light.y, 0.0, 1.0), 1.0, (in.flags & 4u) != 0u);
    let overcast = clamp(u.weather_params.x, 0.0, 1.0);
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
    let base_rgb = select(tex_rgb, tex_rgb * in.tint, is_liquid);
    let rgb = base_rgb * (lit + sun_boost) * face_shade(n) * in.ao * warm_tint;
    let dist = length(in.world - u.eye_time.xyz);
    let start = u.fog_params.x * in.fog_scale;
    let end = max(u.fog_params.y * in.fog_scale, start + 1.0);
    let fog = smoothstep(start, end, dist) * u.fog_params.z;
    return mix(rgb, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
}

@fragment
fn fs_attached_opaque(in: OutVarying) -> MrtOut {
    let tex = sample_tile(in.uv, in.texture_index);
    if tex.a < 0.5 {
        discard;
    }
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return MrtOut(vec4<f32>(shade_hit(in, tex.rgb), 1.0), mv);
}

@fragment
fn fs_attached_translucent(in: OutVarying) -> MrtOut {
    let tex = sample_tile(in.uv, in.texture_index);
    if tex.a < 0.02 {
        discard;
    }
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return MrtOut(vec4<f32>(shade_hit(in, tex.rgb), tex.a), mv);
}

struct TurnedIn {
    @location(0) corner: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) size: vec3<f32>,
    @location(4) quat: vec4<f32>,
    @location(5) color: vec4<f32>,
}

struct TurnedVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

fn quat_rot(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@vertex
fn vs_turned(v: TurnedIn) -> TurnedVarying {
    let world = v.center + quat_rot(v.quat, v.corner * v.size);
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    return TurnedVarying(u.view_proj * rel, v.color);
}

@fragment
fn fs_turned(in: TurnedVarying) -> MrtOut {
    return MrtOut(vec4<f32>(in.color.rgb * (1.0 + in.color.a * 0.4), 1.0), vec2<f32>(0.0, 0.0));
}
