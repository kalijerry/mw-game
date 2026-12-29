//! 比较器读数、发射器放置便携箱、个人绑定箱跨维存取与收纳袋权威操作。

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::portable::{comparator_level, dispenser_place_box, transfer_bound_chest};
use mw_mod_containers::{ContainersStage, Write, PORTABLE_FLAG};
use mw_mod_player::Op;
use mw_session::PlayerId;
use mw_world::BlockPos;

use super::{block_name_at, keyed_slots, res_key};
use crate::authority::state::AuthorityState;

impl AuthorityState {
    /// 读取 `pos` 处容器的比较器信号强度（0..=15），供后续信号比较器接线复用。
    #[allow(dead_code)]
    pub(in crate::authority) fn comparator_level(&self, pos: [Coord; 3]) -> u8 {
        let Some(chest) = self.chests.containers.get(pos) else {
            return 0;
        };
        comparator_level(chest.slots(), self.players.registry())
    }

    /// 发射器在空目标格直接放置便携折叠储物箱并保留内部载荷，供后续执行器接线复用。
    #[allow(dead_code)]
    pub(in crate::authority) fn dispense_portable_box(
        &mut self,
        target: [Coord; 3],
        box_stack: ItemStack,
    ) -> Result<bool> {
        let target_air = block_name_at(self, target).is_some_and(|n| n == "base:air");
        let reg = self.players.reg.clone();
        let Some((block_name, slots)) = dispenser_place_box(&reg, box_stack, target_air)
            .map_err(|e| anyhow!("invalid dispenser box: {e}"))?
        else {
            return Ok(false);
        };
        let Some(block_id) = self.catalog.block_table.id(&block_name) else {
            return Ok(false);
        };
        let mut stage = ContainersStage::default();
        stage.put(
            target,
            Write::Drawer(PORTABLE_FLAG, keyed_slots(&reg, &slots)),
        );
        self.land_block_edits(vec![(
            BlockPos::new(target[0], target[1], target[2]),
            block_id,
        )]);
        self.dim.chests.commit(stage, self.dim.world.now_ms());
        Ok(true)
    }

    /// 在玩家本人背包与全局跨维个人绑定储物箱之间原子转移物品（任意维度同步）。
    #[allow(dead_code)]
    pub(in crate::authority) fn bound_chest_transfer(
        &mut self,
        player: PlayerId,
        inv_slot: usize,
        bound_slot: usize,
        count: u32,
        to_player: bool,
    ) -> Result<u32> {
        let reg = self.players.reg.clone();
        let mut next_bound = self
            .players
            .bound_chest(player)
            .cloned()
            .ok_or_else(|| anyhow!("player missing"))?;
        let mut next_inv = self
            .players
            .core(player)
            .ok_or_else(|| anyhow!("player missing"))?
            .active()
            .inv
            .clone();
        let moved_stack = if to_player {
            next_bound.inventory().get(bound_slot)
        } else {
            next_inv.get(inv_slot)
        };
        let src = moved_stack.ok_or_else(|| anyhow!("empty source slot"))?;
        let moved = transfer_bound_chest(
            &reg,
            &mut next_bound,
            &mut next_inv,
            (inv_slot, bound_slot),
            count,
            to_player,
        )
        .map_err(|r| anyhow!("bound chest transfer rejected: {r:?}"))?;
        let key = res_key(&reg, src);
        let op = if to_player {
            Op::Give { key, count: moved }
        } else {
            Op::Take { key, count: moved }
        };
        let stage = self.players.plan(player, op, None)?;
        self.players
            .commit_player(player, stage, self.world.now_ms());
        self.players.set_bound_chest(player, next_bound);
        Ok(moved)
    }

    /// 权威执行收纳袋装入并保持物品守恒。
    #[allow(dead_code)]
    pub(in crate::authority) fn bundle_insert_slot(
        &mut self,
        player: PlayerId,
        bundle_slot: usize,
        item: ItemStack,
    ) -> Result<Option<ItemStack>> {
        let reg = self.players.reg.clone();
        let bundle = self
            .players
            .core(player)
            .and_then(|c| c.active().inv.get(bundle_slot))
            .ok_or_else(|| anyhow!("bundle slot empty"))?;
        let (updated, rest) = reg
            .bundle_insert(bundle, item)
            .map_err(|e| anyhow!("bundle insert rejected: {e}"))?;
        let ops = vec![
            Op::Take {
                key: res_key(&reg, bundle),
                count: 1,
            },
            Op::Give {
                key: res_key(&reg, updated),
                count: 1,
            },
        ];
        let stage = self.players.plan_all(player, ops)?;
        self.players
            .commit_player(player, stage, self.world.now_ms());
        Ok(rest)
    }
}
