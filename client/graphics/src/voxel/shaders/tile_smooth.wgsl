// 不透明方块取颜色，减少走动时像素边缘和远处地面的爬动闪烁（看久了容易头晕）。
// 放大时仍是硬像素边，只在一个屏幕像素宽的缝上混色；缩小和斜看时线性加各向异性过滤。
// 镂空贴图的边照旧用最近点，透明纹素的颜色不会渗进来。
@group(1) @binding(14) var smooth_sampler: sampler;

fn tile_smooth(uv: vec2<f32>, tile: u32) -> vec4<f32> {
    let near = tile_color(uv, tile);
    var size = vec2<f32>(textureDimensions(tiles));
    if tile >= ATLAS {
        // 图集里和一层贴图一样大的一格。
        size = vec2<f32>(textureDimensions(atlas)) * ATLAS_STEP;
    } else if tile >= PAGE * 2u {
        size = vec2<f32>(textureDimensions(tiles_third));
    } else if tile >= PAGE {
        size = vec2<f32>(textureDimensions(tiles_more));
    }
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let width = clamp((abs(dx) + abs(dy)) * size, vec2(1e-5), vec2(1.));
    let texel = uv * size;
    let seam = floor(texel + 0.5);
    let at = (seam + clamp((texel - seam) / width, vec2(-0.5), vec2(0.5))) / size;
    let bias = exp2(g.range.w);
    var soft: vec4<f32>;
    if tile >= ATLAS {
        // 线性取样不能越过自己这一块的边。
        let inner = clamp(at, 0.5 / size, 4. - 0.5 / size);
        soft = textureSampleGrad(atlas, smooth_sampler, atlas_uv(inner, tile), atlas_layer(tile), dx * bias * ATLAS_STEP, dy * bias * ATLAS_STEP);
    } else if tile >= PAGE * 2u {
        soft = textureSampleGrad(tiles_third, smooth_sampler, at, tile - PAGE * 2u, dx * bias, dy * bias);
    } else if tile >= PAGE {
        soft = textureSampleGrad(tiles_more, smooth_sampler, at, tile - PAGE, dx * bias, dy * bias);
    } else {
        soft = textureSampleGrad(tiles, smooth_sampler, at, tile, dx * bias, dy * bias);
    }
    return select(near, soft, min(near.a, soft.a) >= 0.999);
}
