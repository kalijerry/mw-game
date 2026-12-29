//! 熔炉暂存历练值的可选存档域（`furnace_xp`）以及燃/熄外观状态同步。

use super::{ChestHost, FurnaceKind, FurnaceSim};
use crate::authority::hand_use::campfire::{block_at, terrain};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use anyhow::Result;
use mw_actions::enchant::furnace_pickup_xp;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_world::BlockId;
use std::collections::BTreeMap;

/// 熔炉暂存历练值的可选存档域名。每条记录为 3×Coord LE + u64 LE。
pub(in crate::authority) const XP_STATE: &str = "furnace_xp";

impl FurnaceSim {
    pub(super) fn record_produced(
        &mut self,
        pos: [Coord; 3],
        items: &mw_items::ItemRegistry,
        made: &[ItemStack],
    ) {
        if made.is_empty() {
            return;
        }
        let mut gained = 0u64;
        for stack in made {
            let key = &items.get(stack.item).key;
            gained = gained.saturating_add(furnace_pickup_xp(key, stack.count));
        }
        if gained > 0 {
            let slot = self.xp.entry(pos).or_insert(0);
            *slot = slot.saturating_add(gained);
            self.dirty = true;
        }
    }

    pub(super) fn xp_map(&self) -> &BTreeMap<[Coord; 3], u64> {
        &self.xp
    }

    pub(super) fn xp_map_mut(&mut self) -> &mut BTreeMap<[Coord; 3], u64> {
        &mut self.xp
    }
}

impl ChestHost {
    /// 读回熔炉暂存历练存档域（缺失视为空）。
    pub(in crate::authority) fn load_furnace_xp(
        &mut self,
        bytes: &[u8],
    ) -> Result<(), &'static str> {
        const WORD: usize = std::mem::size_of::<Coord>();
        let rows = bytes.chunks_exact(3 * WORD + 8);
        if !rows.remainder().is_empty() {
            return Err("长度不对");
        }
        for row in rows {
            let mut pos: [Coord; 3] = [0; 3];
            for (axis, at) in pos.iter_mut().zip(row[..3 * WORD].chunks_exact(WORD)) {
                *axis = Coord::from_le_bytes(at.try_into().map_err(|_| "长度不对")?);
            }
            let xp = u64::from_le_bytes(row[3 * WORD..].try_into().map_err(|_| "长度不对")?);
            if xp > 0 {
                self.sim.xp_map_mut().insert(pos, xp);
            }
        }
        Ok(())
    }

    /// 编码熔炉暂存历练值。
    pub(in crate::authority) fn encode_furnace_xp(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (pos, &xp) in self.sim.xp_map() {
            if xp == 0 {
                continue;
            }
            out.extend(pos.iter().flat_map(|c| c.to_le_bytes()));
            out.extend(xp.to_le_bytes());
        }
        out
    }

    /// 取出成品后按比例结算暂存历练；`remaining_after == 0` 时清空全部剩余暂存值。
    pub(in crate::authority) fn take_furnace_output_xp(
        &mut self,
        pos: [Coord; 3],
        removed: u32,
        remaining_after: u32,
    ) -> u64 {
        let Some(&stored) = self.sim.xp_map().get(&pos) else {
            return 0;
        };
        if stored == 0 || removed == 0 {
            return 0;
        }
        let award = if remaining_after == 0 {
            stored
        } else {
            let total = u128::from(removed) + u128::from(remaining_after);
            ((u128::from(stored) * u128::from(removed)) / total) as u64
        };
        let left = stored.saturating_sub(award);
        if left == 0 {
            self.sim.xp_map_mut().remove(&pos);
        } else {
            self.sim.xp_map_mut().insert(pos, left);
        }
        self.sim.dirty = true;
        award
    }

    /// 拆毁熔炉时结算并清空该处全部暂存历练。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn take_furnace_xp(&mut self, pos: [Coord; 3]) -> u64 {
        let xp = self.sim.xp_map_mut().remove(&pos).unwrap_or(0);
        if xp > 0 {
            self.sim.dirty = true;
        }
        xp
    }

    /// 当前坐标熔炉是否处于燃烧态。
    pub(in crate::authority) fn furnace_is_lit(&self, pos: [Coord; 3]) -> bool {
        self.containers
            .get(pos)
            .and_then(|c| c.burn())
            .is_some_and(|b| b.fuel_left_ms > 0)
    }

    /// 查询某坐标熔炉的当前暂存历练值（供拆毁结算、测试与诊断）。
    pub(in crate::authority) fn stored_furnace_xp(&self, pos: [Coord; 3]) -> u64 {
        self.sim.xp_map().get(&pos).copied().unwrap_or(0)
    }
}

impl AuthorityState {
    /// 推进当前维度内活跃熔炉并同步燃/熄外观状态方块（`base:*` <-> `base:*_lit`）。
    pub(in crate::authority) fn step_furnaces(&mut self) -> Result<()> {
        let now_ms = self.world.now_ms();
        let active: Vec<[Coord; 3]> = self
            .chests
            .containers
            .iter()
            .filter(|(_, c)| c.is_furnace())
            .map(|(p, _)| *p)
            .collect();
        if active.is_empty() {
            return Ok(());
        }
        for &pos in &active {
            if self.chests.furnace_is_lit(pos) {
                self.chests.catch_up(pos, now_ms);
            }
        }
        let mut swaps: Vec<([Coord; 3], BlockId)> = Vec::new();
        let snap = terrain(self)?;
        for pos in active {
            let Some(cur_name) =
                block_at(snap, pos).and_then(|b| self.catalog.block_names.get(b.0 as usize))
            else {
                continue;
            };
            let Some(kind) = FurnaceKind::from_block_name(cur_name) else {
                continue;
            };
            let want_lit = self.chests.furnace_is_lit(pos);
            let want_name = kind.block_for_lit(want_lit);
            if cur_name == want_name {
                continue;
            }
            if let Some(idx) = self.catalog.block_names.iter().position(|n| n == want_name) {
                if let Ok(id) = u32::try_from(idx) {
                    swaps.push((pos, BlockId(id)));
                }
            }
        }
        if !swaps.is_empty() {
            let _ = self.land_bulk(&group(&swaps))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemStack;
    use mw_mod_containers::{Burn, Chest, FURNACE_OUTPUT_SLOT};

    #[test]
    fn furnace_double_fuel_rate_and_xp_save_settle_on_pickup_and_break() {
        let (items, recipes) = mw_sandbox::builtin().unwrap();
        let (items, recipes) = (std::sync::Arc::new(items), std::sync::Arc::new(recipes));
        let mut h = ChestHost::new(items.clone()).with_sim(recipes, 0);
        let p: [Coord; 3] = [3, 4, 5];
        let inp = Some(ItemStack::new(items.id("iron_ore").unwrap(), 2));
        let fuel = Some(ItemStack::new(items.id("coal").unwrap(), 1));
        h.containers.insert(
            p,
            Chest::furnace(vec![inp, None, fuel, None], Burn::default(), items),
        );
        h.register_furnace_block(p, "base:blast_furnace");

        // 炼矿炉 2 秒完成第一份铁矿，燃料同步耗掉 4 秒（煤 32 秒余 28 秒），并暂存 2 点历练。
        h.catch_up(p, 2_000);
        assert_eq!(
            h.containers.get(p).unwrap().slots()[FURNACE_OUTPUT_SLOT as usize].map(|s| s.count),
            Some(1)
        );
        assert_eq!(
            h.containers.get(p).unwrap().burn().unwrap().fuel_left_ms,
            28_000
        );
        assert!(h.furnace_is_lit(p));
        assert_eq!(h.stored_furnace_xp(p), 2);

        // 再过 2 秒完成第二份，历练累计 4 点，存档编解码无损。
        h.catch_up(p, 4_000);
        assert_eq!(h.stored_furnace_xp(p), 4);
        let encoded = h.encode_furnace_xp();
        let mut restored = ChestHost::new(h.items().clone());
        restored.load_furnace_xp(&encoded).unwrap();
        assert_eq!(restored.stored_furnace_xp(p), 4);

        // 取出一份结算 2 点，拆毁时结算剩余 2 点并清零。
        assert_eq!(restored.take_furnace_output_xp(p, 1, 1), 2);
        assert_eq!(restored.stored_furnace_xp(p), 2);
        assert_eq!(restored.take_furnace_xp(p), 2);
        assert_eq!(restored.stored_furnace_xp(p), 0);
    }
}
