//! 六向发射器的物品世界行为接线：桶装流体与炼药锅倒取、玻璃瓶装取、骨粉催熟、
//! 引燃炸药与复燃篝火、射箭、喷溅与滞留药水、穿戴护甲、放置船/五类矿车/便携箱/雕瓜与默认吐出。
//!
//! 只复用当前底座与已启用玩法包真实存在的物品和规则，动作失败或前方受阻时不扣件。

mod actors;
mod world;
use crate::authority::block_table::reference;
use crate::authority::exec_vehicle::{afloat, on_rail};
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::dispenser::{replace_one_stage, take_one_stage};
use mw_sandbox::brewing::CAULDRON;
use mw_sandbox::bucket::{can_pour_into, filled_bucket, poured_block, EMPTY_BUCKET};
use mw_sandbox::campfire::{CAMPFIRE, CAMPFIRE_UNLIT};
use mw_sandbox::copper_golem::CARVED_PUMPKIN_BLOCK;
use mw_transport::{cart_kind_of_item, is_cart_kind, BOAT_KIND};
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
        let Some((stack, key, res_key, count)) = self.chests.containers.get(pos).and_then(|c| {
            let stack = c.slots().get(slot).copied().flatten()?;
            let key = self.chests.items().get(stack.item).key.clone();
            Some((stack, key, c.key_of(&stack), stack.count))
        }) else {
            return Ok(false);
        };
        if count == 0 {
            return Ok(false);
        }
        let front_name = self.emitter_block_name(front);
        let ctx = (at, pos, front, dir, slot);
        if front_name.as_deref() == Some(CAULDRON)
            && matches!(
                key.as_str(),
                "bucket_water" | "bucket_lava" | "powder_snow_bucket" | EMPTY_BUCKET
            )
        {
            return self.dispense_cauldron_bucket(ctx, &key);
        }
        if let Some(source) = poured_block(&key) {
            return self.dispense_pour_bucket(ctx, source);
        }
        if key == EMPTY_BUCKET {
            return self.dispense_scoop_bucket(ctx);
        }
        if key == "powder_snow_bucket" {
            return Ok(false);
        }
        if key == "glass_bottle" {
            return self.dispense_glass_bottle(ctx, front_name.as_deref());
        }
        if matches!(key.as_str(), "torch" | "rift_igniter" | "fire_starter") {
            return self.dispense_ignite(at, pos, front, slot, &key);
        }
        if key == "bone_meal" {
            return self.dispense_bone_meal(at, pos, front, slot);
        }
        if key == "boat" || cart_kind_of_item(&key).is_some() {
            return self.dispense_vehicle(at, pos, front, slot, &key);
        }
        if mw_items::storage::is_portable_box_key(&key) {
            return self.dispense_portable_box_from(pos, front, slot, stack, front_name.as_deref());
        }
        if key == "carved_pumpkin" || key == CARVED_PUMPKIN_BLOCK {
            return self.dispense_carved_pumpkin(pos, front, slot, front_name.as_deref());
        }
        if let Some(used) = actors::try_dispense_potion(self, at, pos, front, slot, stack, &key)? {
            return Ok(used);
        }
        if let Some(equipped) =
            actors::try_dispense_armor(self, at, pos, front, slot, stack, &res_key)?
        {
            return Ok(equipped);
        }
        #[cfg(feature = "combat")]
        if let Some(fired) = self.try_dispense_arrow(ctx, &key)? {
            return Ok(fired);
        }
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        self.commit_emitter_drop(at, front, dir, &res_key, 1, stage)
    }

    fn dispense_pour_bucket(
        &mut self,
        (at, pos, front, dir, slot): (u64, [Coord; 3], [Coord; 3], [i32; 3], usize),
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
        if spill
            .as_ref()
            .is_some_and(|key| self.emitter_drop_ready(key).is_none())
        {
            return Ok(false);
        }
        let block_pos = BlockPos::new(front[0], front[1], front[2]);
        if !self.land_block_edits(vec![(block_pos, source_id)]) {
            return Ok(false);
        }
        self.finish_emitter_replace(at, front, dir, stage, spill)
    }

    fn dispense_scoop_bucket(
        &mut self,
        (at, pos, front, dir, slot): (u64, [Coord; 3], [Coord; 3], [i32; 3], usize),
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
        if spill
            .as_ref()
            .is_some_and(|key| self.emitter_drop_ready(key).is_none())
        {
            return Ok(false);
        }
        let block_pos = BlockPos::new(front[0], front[1], front[2]);
        if !self.land_block_edits(vec![(block_pos, air_id)]) {
            return Ok(false);
        }
        self.finish_emitter_replace(at, front, dir, stage, spill)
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
        if front_name == CAMPFIRE_UNLIT && matches!(key, "rift_igniter" | "fire_starter") {
            let Some(lit_id) = self.emitter_block_id(CAMPFIRE) else {
                return Ok(false);
            };
            return Ok(
                self.land_block_edits(vec![(BlockPos::new(front[0], front[1], front[2]), lit_id)])
            );
        }
        if !self.unlit_charge(front, &front_name)
            || self.ignite_by_signal(&[front], mw_mod_blast::SIGNAL_FUSE_MS)? == 0
        {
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
        let kind = if key == "boat" && afloat(self, feet) {
            BOAT_KIND
        } else if let Some(cart_kind) = cart_kind_of_item(key).filter(|_| on_rail(self, feet)) {
            cart_kind
        } else {
            return Ok(false);
        };
        let Some(pos_mm) = cell_mm(front, 10) else {
            return Ok(false);
        };
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        let Some(spawned) = self.wildlife.spawn_vehicle(kind, pos_mm, 0) else {
            return Ok(false);
        };
        if is_cart_kind(kind) {
            let items = self.chests.items().clone();
            self.wildlife.carts.ensure(spawned, kind, &items);
        }
        self.commit_emitter_chest(at, stage)?;
        Ok(true)
    }

    #[cfg(feature = "combat")]
    fn try_dispense_arrow(
        &mut self,
        (at, pos, front, dir, slot): (u64, [Coord; 3], [Coord; 3], [i32; 3], usize),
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
        let (Some(origin_mm), Some((_, stage))) = (
            cell_mm(front, 500),
            take_one_stage(&self.chests.containers, pos, slot),
        ) else {
            return Ok(Some(false));
        };
        if !self.shoot_block_arrow(tier, origin_mm, dir.map(|v| i64::from(v) * 1_000)) {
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
