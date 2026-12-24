// 原生 Metal 监控屏叠加层着色器：绘制探头实况小纹理或无信号扫描纹。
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
@group(0) @binding(1) var feed_tex: texture_2d<f32>;
@group(0) @binding(2) var feed_sampler: sampler;

struct MonIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) live: f32,
}

struct MonVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) live: f32,
}

struct MonOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

@vertex
fn vs_monitor(v: MonIn) -> MonVarying {
    let rel = vec4<f32>(v.pos - u.eye_time.xyz, 1.0);
    return MonVarying(u.view_proj * rel, v.uv, v.live);
}

@fragment
fn fs_monitor(in: MonVarying) -> MonOut {
    if in.live < 0.5 {
        let bar = 0.04 + 0.03 * sin(in.uv.y * 90.0 + u.eye_time.w * 8.0);
        return MonOut(vec4<f32>(bar, bar * 1.15, bar * 1.35, 1.0), vec2<f32>(0.0, 0.0));
    }
    let tex = textureSample(feed_tex, feed_sampler, in.uv);
    let scan = 0.94 + 0.06 * sin(in.uv.y * 120.0);
    return MonOut(vec4<f32>(tex.rgb * scan, 1.0), vec2<f32>(0.0, 0.0));
}
