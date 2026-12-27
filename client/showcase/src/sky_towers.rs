//! 双塔天桥：两座钢架塔架起四层台面的空中工厂与住处，塔内是升降台。
//!
//! 蓝图在 [`mw_play::sky_towers`]，格式同 [`crate::campus`] 的样板厂区。

use crate::campus;
use anyhow::{anyhow, Result};
use mw_network::authority::Scene;
use mw_play::sky_towers::DATA;
use mw_play::VoxelGame;
use mw_world::{coord, BlockPos};
use mw_worldgen::FLAT_SURFACE;

/// 塔身总高超出平时的竖直加载范围，进这个场景要把它放大到这么多区块，才能从地面看到塔顶。
pub const VIEW_CHUNKS: i32 = 21;

/// 把整座塔摆进超平坦世界，塔心在原点两侧。返回放下的方块数。
pub fn build(game: &mut VoxelGame) -> Result<usize, String> {
    let count = campus::place(game, &campus::parse(DATA)?)?;
    game.found_sky_towers(BlockPos::new(0, FLAT_SURFACE as _, 0));
    Ok(count)
}

/// 经本地服务器把整座塔摆进超平坦世界，并记下建造原点。返回放下的方块数。
pub fn stage(scene: &mut Scene<'_>) -> Result<usize> {
    stage_at(scene, [0, 0])
}

/// 同 [`stage`]，塔心挪到 `by`（`x`、`z`，区块边长的整数倍）。
pub fn stage_at(scene: &mut Scene<'_>, by: [i32; 2]) -> Result<usize> {
    let mut plan = campus::parse(DATA).map_err(|e| anyhow!(e))?;
    plan.shift(by)?;
    let count = campus::put_blocks(scene, &plan)?;
    scene.found_sky_towers([coord(by[0]), FLAT_SURFACE as _, coord(by[1])])?;
    Ok(count)
}
