//! 按显存挑材质精度。

use mw_graphics::voxel::{layers, textures::TileSet};
use mw_graphics::VoxelBuilder;

/// 按选的精度建贴图；显存放不下就一档一档往下退，最低 64。
pub(super) fn fitting_tiles(
    gpu: &VoxelBuilder,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
) -> (TileSet, Vec<String>) {
    let mut size = crate::voxel_pack::chosen_size();
    loop {
        let (set, mut log) = crate::voxel_pack::tiles_at(size, blocks, named);
        let count = layers::distinct(&set);
        let mib = mw_graphics::room::tile_bytes(set.size, count) >> 20;
        log.push(format!(
            "方块贴图 {} 层，边长 {}，三份约 {mib} MB",
            count, set.size
        ));
        let lower = size.filter(|_| set.size > 64);
        let Some(chosen) = lower else {
            return (set, log);
        };
        let Err(why) = gpu.room_for_tiles(set.size, count) else {
            return (set, log);
        };
        eprintln!("材质精度 {chosen} 放不下，退一档：{why}");
        size = Some(chosen / 2);
    }
}
