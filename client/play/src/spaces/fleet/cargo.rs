//! 载具和大环上的箱子、熔炉和工作台：出发时内容跟着走，车上能打开，停车放回原样，撞碎了掉出来。
//!
//! 内容仍归底座的箱子表和熔炉表，只是换到口袋坐标，见 `crate::pockets`。
use crate::container_edits::transfer;
use crate::game::VoxelGame;
use crate::pockets::{self, pocket};
use crate::survival::Survival;
use mw_fleet::{Outcome, PINNED};
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeSet;
mod settle_cargo;

/// 哪些方块能带着内容上车。
pub(super) struct Cargo {
    pub chests: Vec<BlockId>,
    pub furnace: Option<BlockId>,
    pub bench: Option<BlockId>,
}

impl Cargo {
    pub fn read(registry: &dyn BlockRegistry) -> Self {
        let fixed = PINNED.map(|n| registry.lookup(n));
        Self {
            chests: crate::chests_kinds::resolve(registry)
                .into_iter()
                .map(|k| k.0)
                .filter(|b| !fixed.contains(&Some(*b)))
                .collect(),
            furnace: registry.lookup(crate::furnaces::FURNACE_BLOCK),
            bench: registry.lookup("base:workbench"),
        }
    }

    pub fn takes(&self, block: BlockId) -> bool {
        self.holds(block) || self.bench == Some(block)
    }

    fn holds(&self, block: BlockId) -> bool {
        self.chests.contains(&block) || self.furnace == Some(block)
    }
}

/// 断开时哪辆分成哪辆；从 `key` 往回找，直到最初那辆。
fn elders(split: &[(SpaceKey, SpaceKey)], key: SpaceKey) -> impl Iterator<Item = SpaceKey> + '_ {
    std::iter::successors(Some(key), |k| {
        split.iter().find(|(_, new)| new == k).map(|(old, _)| *old)
    })
}

impl VoxelGame {
    /// 出发时提示哪些设备先停工；保不住流体、存电或设置的点名说清。
    pub(super) fn note_idle(&mut self, idle: &[(BlockPos, BlockId)]) {
        if idle.is_empty() {
            return;
        }
        let losing: BTreeSet<_> = idle.iter().map(|(_, b)| *b).collect();
        let losing = losing.into_iter().filter(|b| self.loses_aboard(*b));
        let names: BTreeSet<String> = losing
            .filter_map(|b| self.bindings.drop_of(b))
            .map(|i| crate::i18n::item_def_name(self.items().get(i)))
            .collect();
        let mut note = crate::i18n::tr("play.vehicle.asleep");
        if !names.is_empty() {
            let names = names.into_iter().collect::<Vec<_>>().join(", ");
            let lost = crate::i18n::tr("play.vehicle.loses").replace("{names}", &names);
            note = format!("{note} {lost}");
        }
        self.life.pending_notices.push(note);
    }

    pub(super) fn holds(&self, block: BlockId) -> bool {
        let yard = self.dim.spaces.yard.as_ref();
        yard.is_some_and(|y| y.cargo.holds(block))
    }

    /// 这一格的口袋。大环上同一格有许多种写法，先归到一圈以内。
    pub(super) fn pouch(&self, key: SpaceKey, cell: BlockPos) -> BlockPos {
        let space = self.dim.spaces.spaces.get(key);
        pocket(key, space.map_or(cell, |s| s.normalize(cell)))
    }

    /// 能不能挖载具上的这一格：箱子里带附加数据的东西装不进背包时不许挖。
    pub(in crate::spaces) fn can_unpack(
        &self,
        key: SpaceKey,
        cell: BlockPos,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let base = &self.dim.simulation.state().base;
        let mut tagged = pockets::peek(&base.chests, &base.furnaces, self.pouch(key, cell));
        tagged.retain(|s| s.data.is_some());
        if tagged.is_empty() {
            return true;
        }
        let Some(s) = survival else { return false };
        let mut bag = s.inv.clone();
        tagged.into_iter().all(|stack| {
            transfer(stack, &base.items, s.items)
                .is_some_and(|stack| bag.give(s.items, stack).is_none())
        })
    }

    /// 取走载具一格里装的全部东西。
    pub(in crate::spaces) fn unpack(&mut self, key: SpaceKey, cell: BlockPos) -> Vec<ItemStack> {
        self.take_pocket(self.pouch(key, cell))
    }

    fn take_pocket(&mut self, at: BlockPos) -> Vec<ItemStack> {
        self.take_spilled(at)
    }

    /// 取出来的东西给人：带附加数据的先进背包，`bag` 为真时其余的也先进背包。
    /// 背包放不下的不再落到地上：掉落物已删除。
    pub(in crate::spaces) fn hand_out(
        &mut self,
        mut stacks: Vec<ItemStack>,
        bag: bool,
        survival: Option<&mut Survival<'_>>,
    ) {
        let Some(s) = survival else {
            return;
        };
        let items = self.dim.simulation.state().base.items.clone();
        stacks.sort_by_key(|s| s.data.is_none());
        for stack in stacks {
            if bag || stack.data.is_some() {
                if let Some(theirs) = transfer(stack, &items, s.items) {
                    let _ = s.inv.give(s.items, theirs);
                }
            }
        }
    }
}
