//! 载具和大环上的机器和电网：出发时内容跟着走，车上照常运转，停车放回原样，撞碎了掉出来。
//!
//! 它们和地面的机器归同一座工厂，位置是口袋坐标，见 `mw_fleet::pocket` 和
//! `mw_factory_host` 的 `aboard`。工厂不看空间里的方块，这里把载具和大环的变化报给它。
//! 大环首尾相接，格子先归到一圈以内；电缆不跨过接缝相连。
use crate::game::VoxelGame;
use crate::host::Host;
use mw_factory_host::FactoryState;
use mw_fleet::pocketed;
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, AIR};
use std::collections::BTreeSet;

mod known;
pub(in crate::spaces) use known::Works;

/// 地上的哪些机器能上车。
pub(super) struct Boarding<'a>(Option<&'a FactoryState>, &'a dyn BlockRegistry);

impl Boarding<'_> {
    pub fn takes(&self, at: BlockPos, block: BlockId) -> bool {
        self.0.is_some_and(|f| f.can_board(self.1, at, block))
    }
}

pub(super) fn boarding<'a>(simulation: &'a Host, blocks: &'a dyn BlockRegistry) -> Boarding<'a> {
    Boarding(simulation.state().factory.as_ref(), blocks)
}

impl VoxelGame {
    /// 这辆载具的方块可能变了。
    pub(in crate::spaces) fn touch_works(&mut self, key: SpaceKey) {
        self.dim.spaces.works.touch(key);
    }

    /// 大环上能不能放这种机器或电力设备。
    pub(in crate::spaces) fn works_on_ring(&self, block: BlockId) -> bool {
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.is_some_and(|f| f.rides(&*self.registry, block) && !f.looks_around(block))
    }

    /// 把载具和大环上的方块变化报给工厂。本机没有工厂线，变化只清空待办。
    pub(in crate::spaces) fn sync_works(&mut self) {
        if self.remote_life.is_some() {
            return;
        }
        self.dim.spaces.works.dirty.clear();
    }

    /// 取走一处机器里掉出来的东西；停工的机器停放在那里的内容也倒出来。
    pub(super) fn take_spilled(&mut self, at: BlockPos) -> Vec<ItemStack> {
        self.sync_works();
        self.dim
            .spaces
            .works
            .spilled
            .remove(&at)
            .unwrap_or_default()
    }

    /// 有机器或电力设备的口袋，停工的也算。
    pub(super) fn works_pockets(&self) -> Vec<BlockPos> {
        let factory = self.dim.simulation.state().factory.as_ref();
        let stowed = factory.into_iter().flat_map(|f| f.stowed());
        let all: BTreeSet<_> = stowed.filter(|at| pocketed(*at).is_some()).collect();
        all.into_iter().collect()
    }

    /// 停工的机器已经不在车上了，例如连车一起消失：停放的内容算掉出来的。
    pub(super) fn drop_stowed(&mut self) {
        let gone = |at: &BlockPos| self.window_block(*at).is_none_or(|b| b == AIR);
        let gone: Vec<_> = self.works_pockets().into_iter().filter(gone).collect();
        for at in gone {
            let held = self.take_spilled(at);
            if !held.is_empty() {
                let spilled = &mut self.dim.spaces.works.spilled;
                spilled.entry(at).or_default().extend(held);
            }
        }
    }

    /// 这种方块上车后，流体、存电或设置会不会清空。
    pub(super) fn loses_aboard(&self, block: BlockId) -> bool {
        let factory = self.dim.simulation.state().factory.as_ref();
        let filler = matches!(self.registry.body(block), Some(Body::Fill(_)));
        !filler && factory.is_some_and(|f| f.loses(&*self.registry, block))
    }

    /// 没人来取的掉出物：连同载具或大环一起消失的机器里的东西，落在玩家脚边。
    pub(in crate::spaces) fn drop_spilled(&mut self) {
        self.dim.spaces.works.spilled.clear();
    }
}
