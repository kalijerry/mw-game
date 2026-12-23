// 不透明方块取颜色，减少走动时像素边缘和远处地面的爬动闪烁（看久了容易头晕）。
// 放大时仍是硬像素边，只在一个屏幕像素宽的缝上混色；缩小和斜看时线性加各向异性过滤。
// 镂空贴图的边照旧用最近点，透明纹素的颜色不会渗进来。
@group(1) @binding(14) var smooth_sampler: sampler;

fn tile_smooth(uv: vec2<f32>, tile: u32) -> vec4<f32> {
    let near = tile_color(uv, tile);
    let more = tile >= PAGE;
    let size = vec2<f32>(select(textureDimensions(tiles), textureDimensions(tiles_more), more));
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let width = clamp((abs(dx) + abs(dy)) * size, vec2(1e-5), vec2(1.));
    let texel = uv * size;
    let seam = floor(texel + 0.5);
    let at = (seam + clamp((texel - seam) / width, vec2(-0.5), vec2(0.5))) / size;
    let bias = exp2(g.range.w);
    var soft: vec4<f32>;
    if more {
        soft = textureSampleGrad(tiles_more, smooth_sampler, at, tile - PAGE, dx * bias, dy * bias);
    } else {
        soft = textureSampleGrad(tiles, smooth_sampler, at, tile, dx * bias, dy * bias);
    }
    return select(near, soft, min(near.a, soft.a) >= 0.999);
}
