// 原生 Metal 挖掘裂纹叠加层着色器：10 阶段 2D 纹理数组，随光照变暗并输出 MRT。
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
@group(0) @binding(1) var crack_tiles: texture_2d_array<f32>;
@group(0) @binding(2) var crack_sampler: sampler;

struct CrackIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) light: vec2<f32>,
    @location(3) stage: u32,
}

struct CrackVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) light: vec2<f32>,
    @location(2) @interpolate(flat) stage: u32,
    @location(3) world: vec3<f32>,
}

struct CrackOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

@vertex
fn vs_crack(v: CrackIn) -> CrackVarying {
    let rel = vec4<f32>(v.pos - u.eye_time.xyz, 1.0);
    return CrackVarying(u.view_proj * rel, v.uv, v.light, v.stage, v.pos);
}

@fragment
fn fs_crack(in: CrackVarying) -> CrackOut {
    let safe = min(in.stage, max(textureNumLayers(crack_tiles), 1u) - 1u);
    let tex = textureSample(crack_tiles, crack_sampler, in.uv, i32(safe));
    if tex.a < 0.04 {
        discard;
    }
    let day = max(u.sun_dir.w, 0.14);
    let lit = mix(0.18, 1.0, max(in.light.y * day, in.light.x * 0.92));
    let dist = length(in.world - u.eye_time.xyz);
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), dist) * u.fog_params.z;
    let rgb = mix(tex.rgb * lit, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    return CrackOut(vec4<f32>(rgb, tex.a * (1.0 - fog * 0.5)), vec2<f32>(0.0, 0.0));
}
