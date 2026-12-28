//! 物理步里自然枯萎的树叶与失去支撑的方块：清门、床的另一半，结算掉落。自 `physics.rs` 拆分以控制单文件规模。

use crate::authority::act_terrain::LocalTerrain;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_voxel_sim::Pos;
use mw_world::{BlockId, AIR};
use std::collections::BTreeSet;

impl AuthorityState {
    /// 失去支撑的门和床把另一半并进同一批改动 `sets`。两半都在 `broke` 里时只留一半，免得掉两份。
    pub(super) fn clear_partners(
        &self,
        broke: &mut Vec<(Pos, BlockId)>,
        sets: &mut Vec<(Pos, BlockId)>,
    ) -> Result<()> {
        if broke.is_empty() {
            return Ok(());
        }
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let mut taken = BTreeSet::new();
        let mut kept = Vec::with_capacity(broke.len());
        for &(p, block) in broke.iter() {
            if taken.contains(&p) {
                continue;
            }
            let near = LocalTerrain::gather(
                terrain,
                &self.catalog.block_table,
                &self.chunk_revs,
                p.map(|v| v.saturating_sub(1)),
                p.map(|v| v.saturating_add(1)),
            );
            let others = mw_mod_terrain::partner_clears(&near, p, block)
                .map_err(|r| anyhow::anyhow!("partner of a fallen block: {r:?}"))?;
            for (other, _) in others {
                taken.insert(other);
                sets.push((other, AIR));
            }
            kept.push((p, block));
        }
        *broke = kept;
        Ok(())
    }

    /// 自然枯萎的树叶按坐标只结算一次树苗概率掉落；失去支撑的方块掉出自己（剪刀专属植物只给常规与概率产物）。
    /// 经 `writers::LEAVES` 与 `land_spoil_as` 入交接日志并核对容量，避免与 `player: 0` 冲突。
    pub(super) fn spawn_leaf_decay_drops(
        &mut self,
        decayed: &[(Pos, BlockId)],
        broke: &[(Pos, BlockId)],
    ) -> Result<()> {
        if decayed.is_empty() && broke.is_empty() {
            return Ok(());
        }
        if self.world.revision(mw_mod_drops::DROPS_ID).is_none() {
            return Ok(());
        }
        let mut to_spawn: Vec<(Pos, String)> = Vec::new();
        {
            let items = self.players.registry();
            let floor = self.catalog.block_table.sapling_floor;
            for &(p, block) in decayed {
                if let Some(name) = self.catalog.block_names.get(block.0 as usize) {
                    for bonus in mw_sandbox::mapping::leaf_bonus(items, name, p, floor) {
                        to_spawn.push((p, bonus.to_owned()));
                    }
                }
            }
            for &(p, block) in broke {
                if let Some(name) = self.catalog.block_names.get(block.0 as usize) {
                    if mw_sandbox::mapping::is_shears_harvest(name) {
                        if let Some(base) = mw_sandbox::mapping::clear_drop(items, name) {
                            to_spawn.push((p, base.to_owned()));
                        }
                        for bonus in mw_sandbox::mapping::leaf_bonus(items, name, p, floor) {
                            to_spawn.push((p, bonus.to_owned()));
                        }
                    } else if !mw_sandbox::mapping::is_no_drop(name) {
                        if let Some(own) = mw_sandbox::mapping::item_for_block(items, name) {
                            to_spawn.push((p, own));
                        }
                    }
                }
            }
        }
        for (p, key) in to_spawn {
            let Some(item) = crate::authority::death_scatter::table_index(
                self,
                &mw_runtime::action::ResKey::plain(key.clone()),
            ) else {
                continue;
            };
            self.land_spoil_as(crate::authority::writers::LEAVES, p, (item, 1))?;
        }
        Ok(())
    }
}
