// 原生 Metal 世界体素基线着色器：支持 ChunkMesh（opaque / translucent）、TileSet
// 2D 纹理数组采样、AO、天光/方块光、色调、基础 flags、昼夜天空雾与 MetalFX 运动矢量。
struct SceneUniforms {
    view_proj: mat4x4<f32>,
    unjittered_vp: mat4x4<f32>,
    prev_unjittered_vp: mat4x4<f32>,
    inv_vp: mat4x4<f32>,
    prev_sky_vp: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    fog_color: vec4<f32>,
    fog_params: vec4<f32>,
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
@group(0) @binding(7) var<uniform> hand_lamp: HandLampPush;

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

fn shade_world(in: WorldVarying, tex_rgb: vec3<f32>) -> vec3<f32> {
    let n = normalize(in.normal);
    let sky_level = clamp(in.light.x, 0.0, 1.0);
    let block_level = select(clamp(in.light.y, 0.0, 1.0), 1.0, (in.flags & 4u) != 0u);
    let day = max(u.sun_dir.w, 0.12);
    let level = max(sky_level * day, block_level * 0.92);
    let lamp_power = hand_lamp.pos_emission.w;
    let lamp_dist = length(in.world - hand_lamp.pos_emission.xyz);
    let lamp_level = select(0.0, clamp(lamp_power * (1.0 - lamp_dist / 12.0), 0.0, 1.0), lamp_power > 0.01);
    let lit = mix(0.07, 1.0, pow(max(level, lamp_level * 0.9), 1.35));
    let sun = normalize(u.sun_dir.xyz);
    let sun_boost = max(dot(n, sun), 0.0) * 0.25 * day * sky_level;
    let is_liquid = (in.flags & 2u) != 0u;
    let light_color = select(in.tint * vec3<f32>(1.0, 0.93, 0.82), vec3<f32>(1.0, 0.93, 0.82), is_liquid);
    let warm_tint = mix(vec3<f32>(1.0), light_color, max(block_level, lamp_level) * 0.65);
    let base_rgb = select(tex_rgb, tex_rgb * in.tint, is_liquid);
    let rgb = base_rgb * (lit + sun_boost) * face_shade(n) * in.ao * warm_tint;
    let dist = length(in.world - u.eye_time.xyz);
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    return mix(rgb, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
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
    let rgb = shade_world(in, tex.rgb);
    let dist = length(in.world - u.eye_time.xyz);
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return WorldOut(vec4<f32>(rgb, tex.a * (1.0 - fog * 0.6)), mv);
}
