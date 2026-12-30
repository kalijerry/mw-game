//! 六向发射器扩展世界行为：炼药锅桶/瓶交互、水源取瓶、骨粉催熟、便携箱与雕瓜放置。
//! 仅复用底座与已合模块真实存在的物品与规则；失败或受阻时不扣件。

use crate::authority::chests::portable_storage::res_key as item_res_key;
use crate::authority::copper_golem::interact::try_summon_on_place;
use crate::authority::hand_use::cauldron::bottle_res_key;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::wildlife::physics_view::Cells;
use anyhow::Result;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::dispenser::{replace_one_res_stage, replace_one_stage, take_one_stage};
use mw_mod_containers::portable::dispenser_place_box;
use mw_mod_containers::{ContainersStage, Write, PORTABLE_FLAG};
use mw_mod_voxel_sim::apply_bone_meal;
use mw_runtime::action::ResKey;
use mw_sandbox::brewing::CAULDRON;
use mw_sandbox::cauldron::{Cauldron, CauldronContents};
use mw_sandbox::copper_golem::CARVED_PUMPKIN_BLOCK;

pub(super) type FireCtx = (u64, [Coord; 3], [Coord; 3], [i32; 3], usize);

impl AuthorityState {
    pub(super) fn finish_emitter_replace(
        &mut self,
        at: u64,
        front: [Coord; 3],
        dir: [i32; 3],
        stage: ContainersStage,
        spill: Option<ResKey>,
    ) -> Result<bool> {
        match spill {
            Some(k) => self.commit_emitter_drop(at, front, dir, &k, 1, stage),
            None => {
                self.commit_emitter_chest(at, stage)?;
                Ok(true)
            }
        }
    }

    /// 发射器对 `base:cauldron` 倒入/舀回水、熔岩与细雪桶。
    pub(super) fn dispense_cauldron_bucket(
        &mut self,
        (at, pos, front, dir, slot): FireCtx,
        key: &str,
    ) -> Result<bool> {
        let dim = self.route.cur_dim.as_str().to_owned();
        let mut cauldron = self
            .tools
            .cauldrons
            .cauldrons
            .get(&(dim.clone(), front))
            .cloned()
            .unwrap_or_default();
        let Some(out_key) = cauldron.use_bucket(key) else {
            return Ok(false);
        };
        let Some((stage, spill)) = replace_one_stage(&self.chests.containers, pos, slot, out_key)
        else {
            return Ok(false);
        };
        if spill
            .as_ref()
            .is_some_and(|k| self.emitter_drop_ready(k).is_none())
        {
            return Ok(false);
        }
        if !self.finish_emitter_replace(at, front, dir, stage, spill)? {
            return Ok(false);
        }
        store_cauldron(self, dim, front, cauldron);
        Ok(true)
    }

    /// 发射器用玻璃瓶从炼药锅装取水/药水瓶，或从 `base:water` 装取水瓶（不消耗水源）。
    pub(super) fn dispense_glass_bottle(
        &mut self,
        (at, pos, front, dir, slot): FireCtx,
        front_name: Option<&str>,
    ) -> Result<bool> {
        let (out_res, updated) = if front_name == Some(CAULDRON) {
            let dim = self.route.cur_dim.as_str().to_owned();
            let mut cauldron = self
                .tools
                .cauldrons
                .cauldrons
                .get(&(dim.clone(), front))
                .cloned()
                .unwrap_or_default();
            let Some(bottle) = cauldron.fill_bottle() else {
                return Ok(false);
            };
            (bottle_res_key(bottle), Some((dim, cauldron)))
        } else if front_name == Some("base:water") {
            (ResKey::plain("water_bottle"), None)
        } else {
            return Ok(false);
        };
        let Some((stage, spill)) =
            replace_one_res_stage(&self.chests.containers, pos, slot, &out_res)
        else {
            return Ok(false);
        };
        if spill
            .as_ref()
            .is_some_and(|k| self.emitter_drop_ready(k).is_none())
        {
            return Ok(false);
        }
        if !self.finish_emitter_replace(at, front, dir, stage, spill)? {
            return Ok(false);
        }
        if let Some((dim, cauldron)) = updated {
            store_cauldron(self, dim, front, cauldron);
        }
        Ok(true)
    }

    /// 发射器对前方方块施用骨粉催熟，地形与容器差量经同一事务原子提交。
    pub(super) fn dispense_bone_meal(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        slot: usize,
    ) -> Result<bool> {
        let blocks = self.physics_blocks()?;
        let seed = self.dim.wildlife.seed();
        let edits = {
            let Some((_, snap)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
                return Ok(false);
            };
            let view = Cells {
                terrain: snap,
                blocks: &blocks,
            };
            apply_bone_meal(&view, front, seed, at)
        };
        let Some(edits) = edits else {
            return Ok(false);
        };
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        self.land_bulk_with(&group(&edits), stage)
    }

    /// 发射器将便携折叠储物箱（含完整 27 格载荷）原子放置到前方空气格。
    pub(super) fn dispense_portable_box_from(
        &mut self,
        pos: [Coord; 3],
        front: [Coord; 3],
        slot: usize,
        stack: ItemStack,
        front_name: Option<&str>,
    ) -> Result<bool> {
        if front_name != Some("base:air") || self.chests.containers.get(front).is_some() {
            return Ok(false);
        }
        let items = self.chests.items().clone();
        let Ok(Some((block_name, slots))) = dispenser_place_box(&items, stack, true) else {
            return Ok(false);
        };
        let Some(block_id) = self.emitter_block_id(&block_name) else {
            return Ok(false);
        };
        let Some((_, mut stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        let keyed = slots
            .into_iter()
            .map(|cell| cell.map(|s| (item_res_key(&items, s), s.count)))
            .collect();
        stage.put(front, Write::Drawer(PORTABLE_FLAG, keyed));
        self.land_bulk_with(&group(&[(front, block_id)]), stage)
    }

    /// 发射器放置雕瓜；若下方为铜块则继续原子召唤铜傀儡。
    pub(super) fn dispense_carved_pumpkin(
        &mut self,
        pos: [Coord; 3],
        front: [Coord; 3],
        slot: usize,
        front_name: Option<&str>,
    ) -> Result<bool> {
        if front_name != Some("base:air") || self.chests.containers.get(front).is_some() {
            return Ok(false);
        }
        let Some(block_id) = self.emitter_block_id(CARVED_PUMPKIN_BLOCK) else {
            return Ok(false);
        };
        let Some((_, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        if !self.land_bulk_with(&group(&[(front, block_id)]), stage)? {
            return Ok(false);
        }
        let _ = try_summon_on_place(self, front, CARVED_PUMPKIN_BLOCK)?;
        Ok(true)
    }
}

fn store_cauldron(st: &mut AuthorityState, dim: String, pos: [Coord; 3], cauldron: Cauldron) {
    if cauldron.contents == CauldronContents::Empty && cauldron.drip_acc_ms == 0 {
        st.tools.cauldrons.cauldrons.remove(&(dim, pos));
    } else {
        st.tools.cauldrons.cauldrons.insert((dim, pos), cauldron);
    }
}
