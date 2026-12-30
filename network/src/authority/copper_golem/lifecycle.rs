//! 铜箱自然氧化、雕像清理、铜傀儡彻底氧化凝固与手持物掉落事务；自 `step.rs` 拆出。

use super::journal::{build_drop_payload, commit_world_and_golem, next_host, terrain_payload};
use super::rules::cell_of_mm;
use super::{GolemRecord, CHEST_OXIDATION_STEP_MS};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::TERRAIN_ID;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_drops::DROPS_ID;
use mw_sandbox::copper_golem::{copper_chest_name, copper_chest_state, copper_statue_name};
use mw_world::BlockId;

impl AuthorityState {
    /// 推进已加载未涂蜡铜箱的自然氧化（原地替换方块，容器内容与锁保持不变）。
    pub(super) fn step_copper_chests(&mut self, now: u64) -> Result<()> {
        let last = self
            .copper_golems
            .last_chest_tick_ms
            .replace(now)
            .unwrap_or(now);
        let dt = now.saturating_sub(last);
        if dt == 0 {
            return Ok(());
        }
        let Ok(names) = self.block_names_near() else {
            return Ok(());
        };
        let mut updates: Vec<([Coord; 3], u8)> = Vec::new();
        for (&pos, _) in self.chests.containers.iter() {
            let Some((stage, false)) = names(pos).and_then(copper_chest_state) else {
                continue;
            };
            if stage < 3 {
                updates.push((pos, stage));
            }
        }
        drop(names);
        let mut swaps: Vec<([Coord; 3], BlockId)> = Vec::new();
        let live: std::collections::BTreeSet<_> = updates.iter().map(|&(p, _)| p).collect();
        self.copper_golems.chest_ox.retain(|p, _| live.contains(p));
        for (pos, stage) in updates {
            let acc = self.copper_golems.chest_ox.entry(pos).or_insert(0);
            *acc = acc.saturating_add(dt);
            if *acc >= CHEST_OXIDATION_STEP_MS {
                *acc = 0;
                let next_name = copper_chest_name(stage + 1, false);
                if let Some(id) = self.catalog.block_table.id(next_name) {
                    swaps.push((pos, id));
                }
            }
        }
        if !swaps.is_empty() {
            self.land_bulk(&group(&swaps))?;
        }
        Ok(())
    }

    /// 清理已被拆除或替换的雕像姿势记录。
    pub(super) fn prune_broken_statues(&mut self) {
        if self.copper_golems.statues.is_empty() {
            return;
        }
        let Ok(names) = self.block_names_near() else {
            return;
        };
        let keep: Vec<_> = self
            .copper_golems
            .statues
            .keys()
            .copied()
            .filter(|&p| {
                names(p)
                    .and_then(mw_sandbox::copper_golem::copper_statue_state)
                    .is_some()
            })
            .collect();
        drop(names);
        self.copper_golems.statues.retain(|p, _| keep.contains(p));
    }

    /// 彻底氧化的未涂蜡铜傀儡凝固为雕像（姿势 0）；与手持物掉落及傀儡移除同组原子提交，绝不丢物或重复。
    pub(super) fn freeze_golem(&mut self, rec: &GolemRecord, now: u64) -> Result<bool> {
        let cell = cell_of_mm(rec.pos_mm);
        let Some(pos) = self.find_air_for_statue(cell)? else {
            return Ok(false);
        };
        let statue_name = copper_statue_name(3, false);
        anyhow::ensure!(
            self.catalog.block_table.id(statue_name).is_some(),
            "missing {statue_name}"
        );
        let mut world_writes = vec![(TERRAIN_ID, terrain_payload(&[(pos, statue_name)]))];
        if let Some(held) = &rec.held {
            world_writes.push((DROPS_ID, build_drop_payload(self, rec.pos_mm, held)?));
        }
        let mut next = next_host(self)?;
        next.statues.insert(pos, 0);
        next.golems.remove(&rec.id);
        commit_world_and_golem(self, now, world_writes, next, &[pos])?;
        Ok(true)
    }

    fn find_air_for_statue(&self, cell: [Coord; 3]) -> Result<Option<[Coord; 3]>> {
        let names = self.block_names_near()?;
        for offset in [
            [0, 0, 0],
            [0, 1, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let p = [
                cell[0].saturating_add(offset[0]),
                cell[1].saturating_add(offset[1]),
                cell[2].saturating_add(offset[2]),
            ];
            if names(p) == Some("base:air") {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }
}
