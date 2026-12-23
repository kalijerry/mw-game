//! 厂房缺口的高亮：优先使用 `cleanroom_breach_highlight` 贴图，未载入时退回橙色描边。

#[cfg(feature = "factory")]
use super::outline_cubes;
#[cfg(feature = "factory")]
use mw_graphics::Renderer;
#[cfg(feature = "factory")]
use mw_scene::scene::Cube;
#[cfg(feature = "factory")]
use mw_world::Coord;

/// 厂房外壳的缺口：整格描边，方便绕着厂房找。
#[cfg(feature = "factory")]
pub fn gap_cubes(cells: &[mw_world::BlockPos]) -> Vec<Cube> {
    let edges = |p: &mw_world::BlockPos| outline_cubes([p.x, p.y, p.z], [p.x, p.y, p.z]);
    let mut out: Vec<Cube> = cells.iter().flat_map(edges).collect();
    out.iter_mut().for_each(|c| c.color = 0xff6a3c);
    out
}

/// 把厂房外壳缺口交给漏风高亮贴图叠加层；未载入贴图时返回 `false`，由调用方回退到描边。
#[cfg(feature = "factory")]
pub fn set_breach(gpu: &mut Renderer, cells: &[mw_world::BlockPos]) -> bool {
    let coords: Vec<[Coord; 3]> = cells.iter().map(|p| [p.x, p.y, p.z]).collect();
    let has = gpu.has_breach_texture();
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_breach(&coords);
    }
    has
}
