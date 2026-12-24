//! 撞碎、撞断以后的收拾：掉落物、撞坏的地形和停稳的残骸。
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_fleet::Outcome;
use mw_world::{can_stand, BlockRegistry, AIR};

impl VoxelGame {
    /// 撞碎的变成掉落物，撞坏的地形拆掉。
    pub(in crate::spaces) fn settle_outcome(
        &mut self,
        out: Outcome,
        survival: Option<&mut Survival<'_>>,
    ) {
        self.settle_cargo(&out, survival);
        let registry = self.registry.clone();
        for at in out.ground {
            let world = self.dim.streamer.world_mut();
            let block = world.block_or_air(at);
            // 装着东西的方块不撞坏，免得里面的东西没了。
            if registry.def(block).is_some_and(|d| d.usable) {
                continue;
            }
            world.set_block_with(at, AIR, &*registry);
            let above = at.offset([0, 1, 0]);
            let top = world.block_or_air(above);
            if top != AIR && !can_stand(&*world, &*registry, above, top) {
                world.set_block_with(above, AIR, &*registry);
            }
        }
        self.tidy_bodies(&out.lost, &out.split);
    }
}
