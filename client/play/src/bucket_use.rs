//! 手持桶右键：空桶舀起水或熔岩的源方块，满桶把源方块放在面前。
//!
//! 只做水和熔岩这两种世界里的流体（有源方块的）；气体桶和油桶装的是机器里的流体，不放进世界。
//! 放下的源方块交给流体模拟继续流动，舀走源之后流动的部分按模拟规则退去。

mod casting;

use crate::game::VoxelGame;
use mw_items::ItemId;
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 流体格对应的满桶物品；不是水或熔岩（或这份物品表里没有满桶）返回 `None`。
pub(crate) fn bucket_for(
    game: &VoxelGame,
    items: &mw_items::ItemRegistry,
    pos: BlockPos,
) -> Option<ItemId> {
    let id = game.block(pos)?;
    let def = game.registry().def(id)?;
    let key = FILLED_BUCKETS.iter().find(|(_, b)| *b == def.name)?.0;
    items.id(key)
}

pub use mw_sandbox::bucket::FILLED_BUCKETS;

/// 取桶够得着的距离，格。
const REACH: f32 = 5.0;
/// 沿视线找流体的步长，格。
const STEP: f32 = 0.05;

/// 视线上第一个流体格或实心格。返回（格，是流体源）；先碰到实心格或没碰到返回 `None`。
pub(crate) fn first_fluid(
    game: &VoxelGame,
    eye: [f64; 3],
    dir: [f32; 3],
) -> Option<(BlockPos, bool)> {
    first_fluid_within(game, eye, dir, REACH)
}

/// 同 [`first_fluid`]，只找 `reach` 格以内的。
pub(crate) fn first_fluid_within(
    game: &VoxelGame,
    eye: [f64; 3],
    dir: [f32; 3],
    reach: f32,
) -> Option<(BlockPos, bool)> {
    march(game, eye, dir, reach, false)
}

/// 空桶舀的那一格：视线穿过流动的部分，找第一个源方块。
pub(crate) fn first_source(game: &VoxelGame, eye: [f64; 3], dir: [f32; 3]) -> Option<BlockPos> {
    march(game, eye, dir, REACH, true).map(|(pos, _)| pos)
}

fn march(
    game: &VoxelGame,
    eye: [f64; 3],
    dir: [f32; 3],
    reach: f32,
    sources_only: bool,
) -> Option<(BlockPos, bool)> {
    let reg = game.registry();
    let hulls = game.dry_hulls();
    let mut last = None;
    let mut t = 0.0;
    while t <= reach {
        let at = glam::DVec3::from(eye) + glam::Vec3::from(dir).as_dvec3() * f64::from(t);
        let [x, y, z] = at.floor().to_array().map(|v| v as Coord);
        let p = BlockPos::new(x, y, z);
        // 船舱里的水方块其实是船外的水，同一格可能一半在舱里、一半在舱外。
        if last != Some(p) && !hulls.iter().any(|h| h.contains(at)) {
            last = Some(p);
            let id = game.block(p)?;
            // 水草挡住桶：舀水会把它一起舀没。
            if reg.submerged_in(id).is_some() {
                return None;
            }
            if let Some(info) = reg.fluid(id) {
                if info.is_source() || !sources_only {
                    return Some((p, info.is_source()));
                }
            }
            if reg.is_solid(id) {
                return None;
            }
        }
        t += STEP;
    }
    None
}
