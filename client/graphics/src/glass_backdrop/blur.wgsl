// 两个独立步骤只读已经完成的世界颜色，写进每边为窗口四分之一的贴图。
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex fn fullscreen(@builtin(vertex_index) k: u32) -> Vertex {
    let uv = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Vertex(vec4(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.), uv);
}

fn sample(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, linear_sampler, uv, 0.).rgb;
}

@fragment fn reduce(v: Vertex) -> @location(0) vec4<f32> {
    let texel = 1. / vec2<f32>(textureDimensions(source));
    let color = sample(v.uv + vec2(-1., -1.) * texel)
        + sample(v.uv + vec2(1., -1.) * texel)
        + sample(v.uv + vec2(-1., 1.) * texel)
        + sample(v.uv + texel);
    return vec4(color * 0.25, 1.);
}

@fragment fn blur(v: Vertex) -> @location(0) vec4<f32> {
    let texel = 1.5 / vec2<f32>(textureDimensions(source));
    var color = vec3(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y)));
            color += sample(v.uv + vec2(f32(x), f32(y)) * texel) * weight;
        }
    }
    return vec4(color / 16., 1.);
}
