// 原生 Metal 厂房洁净室漏风高亮叠加层着色器：自发光警示贴图与轻微呼吸脉冲。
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
@group(0) @binding(1) var breach_tex: texture_2d<f32>;
@group(0) @binding(2) var breach_sampler: sampler;

struct BreachIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct BreachVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

struct BreachOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

@vertex
fn vs_breach(v: BreachIn) -> BreachVarying {
    let rel = vec4<f32>(v.pos - u.eye_time.xyz, 1.0);
    return BreachVarying(u.view_proj * rel, v.uv);
}

@fragment
fn fs_breach(in: BreachVarying) -> BreachOut {
    let tex = textureSample(breach_tex, breach_sampler, in.uv);
    if tex.a < 0.04 {
        discard;
    }
    let pulse = 0.78 + 0.22 * sin(u.eye_time.w * 4.2);
    return BreachOut(vec4<f32>(tex.rgb * pulse, tex.a * pulse), vec2<f32>(0.0, 0.0));
}
