// 手画机器的整张贴图（图集，见 voxel/atlas.rs）。一个编号是一块，4×4 张展开小层大小，
// 每一大层排 8×8 块。块里的贴图坐标 0..4 是整块，和一张普通贴图的像素密度相同。
const ATLAS: u32 = 6144u;
const ATLAS_STEP = 1. / 32.; // 贴图坐标走 1，在大层上走多远
fn atlas_layer(tile: u32) -> u32 { return (tile - ATLAS) >> 6u; }
fn atlas_uv(uv: vec2<f32>, tile: u32) -> vec2<f32> {
    let k = (tile - ATLAS) & 63u;
    let within = clamp(uv * 0.25, vec2(0.), vec2(0.99997));
    return (vec2(f32(k & 7u), f32(k >> 3u)) + within) / 8.;
}
// 图集里的块没有材质图，按缺失贴图那一层的平面材质处理。
fn mapless(tile: u32) -> u32 { return select(tile, 0u, tile >= ATLAS); }
