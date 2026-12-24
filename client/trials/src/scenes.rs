//! 超平坦地面上的场景。坐标以出生点为原点，`-z` 是北，也就是进场时面朝的方向。

mod catalyst;
mod datacenter;
mod highbay;
mod plants;
mod vehicles;
mod voyage;
pub(crate) use catalyst::catalyst;
pub(crate) use datacenter::datacenter;
pub(crate) use highbay::highbay;
pub(crate) use plants::*;
pub(crate) use vehicles::vehicles;
pub(crate) use voyage::voyage;

use glam::Vec3;
use mw_play::VoxelGame;
use mw_showcase::ctx::{goto, settle};
use mw_world::{coord, BlockPos};
use mw_worldgen::FLAT_SURFACE;

/// 地面最上面一层实心方块的 y。
const GROUND: i32 = FLAT_SURFACE as i32;

pub(crate) fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(GROUND + y), coord(z))
}

/// 把玩家放到地面上的 `(x, z)`。
pub(crate) fn stand(game: &mut VoxelGame, x: i32, z: i32) -> Result<(), String> {
    goto(game, at(x, 1, z))?;
    game.teleport(Vec3::from_array(standing_feet(x, z)));
    settle(game, 10);
    Ok(())
}

/// 站在超平坦地面 `(x, z)` 这一格上时脚的位置。
pub(crate) fn standing_feet(x: i32, z: i32) -> [f32; 3] {
    [x as f32 + 0.5, GROUND as f32 + 1.05, z as f32 + 0.5]
}

/// 双塔天桥进场站位：南面空地。
pub(crate) const SKY_TOWERS_STAND: [i32; 2] = [-52, 120];

/// 双塔天桥。进场站在南面空地上抬头看，往前走进左边的塔就是升降台。
pub(crate) fn sky_towers(game: &mut VoxelGame) -> Result<(), String> {
    mw_showcase::sky_towers::build(game)?;
    let [x, z] = SKY_TOWERS_STAND;
    stand(game, x, z)
}
