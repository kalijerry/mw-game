// 3 页 × 2048 层，每层两位。雨高另占 32 × 32 个浮点数。
struct SurfaceGroups {
    groups: array<vec4<u32>, 96>,
    rain_height: array<vec4<f32>, 256>,
}
@group(1) @binding(18) var<uniform> surface_groups: SurfaceGroups;

fn surface_group(tile: u32) -> u32 {
    if g.rain_surface.x == 0. || tile >= PAGE * 3u { return 0u; }
    let word = surface_groups.groups[tile >> 6u][(tile >> 4u) & 3u];
    return (word >> ((tile & 15u) * 2u)) & 3u;
}

// 近处没有高度图的像素，按明暗作小幅凹凸。透明边缘不把轮廓外的黑色拉进来。
// 使用显式梯度，分支中的采样沿用颜色图自身的缩放级别。
fn relief_luma(p: vec4<f32>, center: f32) -> f32 {
    return mix(center, dot(p.rgb, vec3(0.25, 0.65, 0.1)), p.a);
}

fn generated_tilt(uv: vec2<f32>, tile: u32, ux: vec2<f32>, uy: vec2<f32>, side: f32, drawn: f32, color: vec3<f32>) -> vec2<f32> {
    let middle = dot(color, vec3(0.25, 0.65, 0.1));
    let dx = vec2(1. / side, 0.);
    let left = relief_luma(tile_grad(uv - dx, tile, ux, uy), middle);
    let right = relief_luma(tile_grad(uv + dx, tile, ux, uy), middle);
    let above = relief_luma(tile_grad(uv - dx.yx, tile, ux, uy), middle);
    let below = relief_luma(tile_grad(uv + dx.yx, tile, ux, uy), middle);
    return clamp(vec2(left - right, above - below), vec2(-0.42), vec2(0.42))
        * g.physical.x * (1. - smoothstep(0.6, 1.7, drawn));
}

// 作者有明确标注的像素不改。冷中性色金属片与暖木、皮革在同一张图上也分开打光。
fn local_metal(rgb: vec3<f32>, group_id: u32) -> f32 {
    // 暖金属工具取偏黄、明亮的部分，褐色把手仍是漫反射。
    if group_id == 3u {
        let amber = smoothstep(-0.01, 0.055, (rgb.g - rgb.b) - (rgb.r - rgb.g));
        return g.physical.y * amber * smoothstep(0.55, 0.82, rgb.r) * smoothstep(0.06, 0.15, rgb.g - rgb.b);
    }
    if group_id != 1u { return 0.; }
    let neutral = 1. - smoothstep(0.06, 0.19, max(abs(rgb.g - rgb.r), abs(rgb.g - rgb.b)));
    let cold = smoothstep(-0.025, 0.025, rgb.b - rgb.r);
    return g.physical.y * neutral * cold * smoothstep(0.2, 0.46, rgb.g);
}
