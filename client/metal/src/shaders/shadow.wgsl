// 原生 Metal 方向光阴影深度着色器：支持分层世界体素与实例化立方体。
struct ShadowUniforms {
    light_vp: mat4x4<f32>,
    offset: vec4<f32>,
}

@group(0) @binding(0) var<uniform> s: ShadowUniforms;

struct WorldShadowIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) texture_index: u32,
    @location(4) ao: f32,
    @location(5) light: vec2<f32>,
    @location(6) tint: vec3<f32>,
    @location(7) flags: u32,
}

@vertex
fn vs_shadow_world(v: WorldShadowIn) -> @builtin(position) vec4<f32> {
    let pos = v.position + s.offset.xyz;
    return s.light_vp * vec4<f32>(pos, 1.0);
}

struct CubeShadowIn {
    @location(0) corner: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) size: vec3<f32>,
    @location(4) color: vec4<f32>,
}

@vertex
fn vs_shadow_cube(v: CubeShadowIn) -> @builtin(position) vec4<f32> {
    let pos = v.center + v.corner * v.size;
    return s.light_vp * vec4<f32>(pos, 1.0);
}
