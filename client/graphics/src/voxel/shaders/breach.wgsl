// 洁净室漏风处高亮叠加层：单层像素风边框贴图，最近邻采样，无阴影高对比显示并随雾效衰减。
// 前面拼接 frame.wgsl。
@group(0) @binding(1) var breach_tex: texture_2d<f32>;
@group(0) @binding(2) var breach_sampler: sampler;

struct BreachIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct BreachOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
}

@vertex
fn breach_vs(i: BreachIn) -> BreachOut {
    return BreachOut(on_film(i.pos), i.uv, i.pos);
}

@fragment
fn breach_fs(i: BreachOut) -> @location(0) vec4<f32> {
    let tex = textureSampleLevel(breach_tex, breach_sampler, i.uv, 0.0);
    if tex.a < 0.01 { discard; }
    let dist = distance(i.world, g.eye_time.xyz);
    let fog_f = smoothstep(g.range.x, g.range.y, dist);
    let rgb = mix(tex.rgb, g.fog.rgb, fog_f);
    return vec4(encode(rgb).rgb, tex.a);
}
