//! 六向发射器的物品世界行为接线：桶装流体倒取、点炸药、射箭、放置船/矿车与默认吐出。
//!
//! 只复用当前底座与已启用玩法包真实存在的物品和规则，动作失败或前方受阻时不扣件。

use crate::authority::block_table::reference;
use crate::authority::exec_vehicle::{afloat, on_rail};
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::dispenser::{replace_one_stage, take_one_stage};
use mw_sandbox::bucket::{can_pour_into, filled_bucket, poured_block, EMPTY_BUCKET};
use mw_transport::{BOAT_KIND, CART_KIND};
use mw_world::{BlockPos, BlockRegistry};

impl AuthorityState {
    /// 执行发射器选中槽位物品的世界行为；返回是否实际完成动作并推进轮询游标。
    pub(super) fn fire_dispenser(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        dir: [i32; 3],
        slot: usize,
    ) -> Result<bool> {
        let Some((key, res_key, count)) = self.chests.containers.get(pos).and_then(|c| {
            let stack = c.slots().get(slot).copied().flatten()?;
            let key = self.chests.items().get(stack.item).key.clone();
            let res_key = c.key_of(&stack);
            Some((key, res_key, stack.count))
        }) else {
            return Ok(false);
        };
        if count == 0 {
            return Ok(false);
        }
        if let Some(source) = poured_block(&key) {
            return self.dispense_pour_bucket(at, pos, front, dir, slot, source);
        }
        if key == EMPTY_BUCKET {
            return self.dispense_scoop_bucket(at, pos, front, dir, slot);
        }
        if matches!(key.as_str(), "torch" | "rift_igniter") {
            return self.dispense_ignite(at, pos, front, slot, &key);
        }
        if matches!(key.as_str(), "boat" | "cart") {
            return self.dispense_vehicle(at, pos, front, slot, &key);
        }
        #[cfg(feature = "combat")]
        if let Some(fired) = self.try_dispense_arrow(at, pos, front, dir, slot, &key)? {
            return Ok(fired);
        }
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        self.commit_emitter_drop(at, front, dir, &res_key, 1, stage)
    }

    fn dispense_pour_bucket(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        dir: [i32; 3],
        slot: usize,
        source: &str,
    ) -> Result<bool> {
        let Some(front_name) = self.emitter_block_name(front) else {
            return Ok(false);
        };
        let blocks = reference()?;
        let can_pour = blocks
            .lookup(&front_name)
            .is_some_and(|id| can_pour_into(blocks, id, source));
        let Some(source_id) = self.emitter_block_id(source).filter(|_| can_pour) else {
            return Ok(false);
        };
        let Some((stage, spill)) =
            replace_one_stage(&self.chests.containers, pos, slot, EMPTY_BUCKET)
        else {
            return Ok(false);
        };
        if let Some(ref key) = spill {
            if self.emitter_drop_ready(key).is_none() {
                return Ok(false);
            }
        }
        let block_pos = BlockPos::new(front[0], front[1], front[2]);
        if !self.land_block_edits(vec![(block_pos, source_id)]) {
            return Ok(false);
        }
        match spill {
            Some(key) => {
                self.commit_emitter_drop(at, front, dir, &key, 1, stage)?;
            }
            None => self.commit_emitter_chest(at, stage)?,
        }
        Ok(true)
    }

    fn dispense_scoop_bucket(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        dir: [i32; 3],
        slot: usize,
    ) -> Result<bool> {
        let Some(filled) = self
            .emitter_block_name(front)
            .and_then(|n| filled_bucket(&n))
        else {
            return Ok(false);
        };
        let Some(air_id) = self.emitter_block_id("base:air") else {
            return Ok(false);
        };
        let Some((stage, spill)) = replace_one_stage(&self.chests.containers, pos, slot, filled)
        else {
            return Ok(false);
        };
        if let Some(ref key) = spill {
            if self.emitter_drop_ready(key).is_none() {
                return Ok(false);
            }
        }
        let block_pos = BlockPos::new(front[0], front[1], front[2]);
        if !self.land_block_edits(vec![(block_pos, air_id)]) {
            return Ok(false);
        }
        match spill {
            Some(key) => {
                self.commit_emitter_drop(at, front, dir, &key, 1, stage)?;
            }
            None => self.commit_emitter_chest(at, stage)?,
        }
        Ok(true)
    }

    fn dispense_ignite(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        slot: usize,
        key: &str,
    ) -> Result<bool> {
        let Some(front_name) = self.emitter_block_name(front) else {
            return Ok(false);
        };
        if !self.unlit_charge(front, &front_name) {
            return Ok(false);
        }
        let ignited = self.ignite_by_signal(&[front], mw_mod_blast::SIGNAL_FUSE_MS)?;
        if ignited == 0 {
            return Ok(false);
        }
        if key == "torch" {
            if let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) {
                self.commit_emitter_chest(at, stage)?;
            }
        }
        Ok(true)
    }

    fn dispense_vehicle(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        slot: usize,
        key: &str,
    ) -> Result<bool> {
        if !self.emitter_front_open(front) {
            return Ok(false);
        }
        let feet = [
            front[0] as f64 + 0.5,
            front[1] as f64,
            front[2] as f64 + 0.5,
        ];
        let kind = match key {
            "boat" if afloat(self, feet) => BOAT_KIND,
            "cart" if on_rail(self, feet) => CART_KIND,
            _ => return Ok(false),
        };
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        let Some(pos_mm) = cell_mm(front, 10) else {
            return Ok(false);
        };
        if self.wildlife.spawn_vehicle(kind, pos_mm, 0).is_none() {
            return Ok(false);
        }
        self.commit_emitter_chest(at, stage)?;
        Ok(true)
    }

    #[cfg(feature = "combat")]
    fn try_dispense_arrow(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        dir: [i32; 3],
        slot: usize,
        key: &str,
    ) -> Result<Option<bool>> {
        use mw_mod_combat::host::ARROW_ITEMS;
        let Some(&(_, tier)) = ARROW_ITEMS.iter().find(|(name, _)| *name == key) else {
            return Ok(None);
        };
        if self.combat.is_none() {
            return Ok(None);
        }
        if !self.emitter_front_open(front) {
            return Ok(Some(false));
        }
        let Some(origin_mm) = cell_mm(front, 500) else {
            return Ok(Some(false));
        };
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(Some(false));
        };
        let dir_vec = dir.map(|v| i64::from(v) * 1_000);
        if !self.shoot_block_arrow(tier, origin_mm, dir_vec) {
            return Ok(Some(false));
        }
        self.commit_emitter_chest(at, stage)?;
        Ok(Some(true))
    }
}

fn cell_mm(cell: [Coord; 3], y_offset_mm: Coord) -> Option<[Coord; 3]> {
    Some([
        cell[0].checked_mul(1_000)?.checked_add(500)?,
        cell[1].checked_mul(1_000)?.checked_add(y_offset_mm)?,
        cell[2].checked_mul(1_000)?.checked_add(500)?,
    ])
}
