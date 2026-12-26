// 省掉边缘混色和第二次取样。沿用镂空面取色，保留贴图分页、缩小层级和透明裁剪。
fn tile_smooth(uv: vec2<f32>, tile: u32) -> vec4<f32> {
    return tile_color(uv, tile);
}
