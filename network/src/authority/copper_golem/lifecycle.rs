//! 铜箱自然氧化、雕像清理、铜傀儡彻底氧化凝固与手持物掉落事务；自 `step.rs` 拆出。

use super::rules::{cell_of_mm, stack_from_key};
use super::{GolemRecord, HeldItem, CHEST_OXIDATION_STEP_MS};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_mod_drops::DROPS_ID;
use mw_runtime::RawCmd;
use mw_sandbox::copper_golem::{copper_chest_name, copper_chest_state, copper_statue_name};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockId;

const WRITER: u64 = crate::authority::writers::COPPER_GOLEM;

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

    /// 彻底氧化的未涂蜡铜傀儡凝固为雕像（姿势 0）；先放置雕像再落手持物，绝不丢物或重复。
    pub(super) fn freeze_golem(&mut self, rec: &GolemRecord, now: u64) -> Result<bool> {
        let cell = cell_of_mm(rec.pos_mm);
        let statue_pos = self.find_air_for_statue(cell)?;
        let Some(pos) = statue_pos else {
            return Ok(false);
        };
        let statue_name = copper_statue_name(3, false);
        let statue_id = self
            .catalog
            .block_table
            .id(statue_name)
            .ok_or_else(|| anyhow!("missing {statue_name}"))?;
        if !self.land_bulk(&group(&[(pos, statue_id)]))? {
            return Ok(false);
        }
        self.copper_golems.statues.insert(pos, 0);
        self.copper_golems.golems.remove(&rec.id);
        if let Some(held) = &rec.held {
            self.spawn_golem_drop(rec.pos_mm, held, now)?;
        }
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
                cell[0] + offset[0],
                cell[1] + offset[1],
                cell[2] + offset[2],
            ];
            if names(p) == Some("base:air") {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    /// 将铜傀儡手持物原子生成到世界掉落物域（走服务端统一物品序号 `spawn` 载荷）。
    pub(in crate::authority) fn spawn_golem_drop(
        &mut self,
        pos_mm: [Coord; 3],
        held: &HeldItem,
        now: u64,
    ) -> Result<()> {
        let items = self.chests.items().clone();
        let key = held.res_key();
        if stack_from_key(&items, &key, held.count).is_none() {
            return Ok(());
        }
        let Some(item_idx) = self
            .catalog
            .items
            .names()
            .iter()
            .position(|n| n == &key.item)
            .and_then(|i| u32::try_from(i).ok())
        else {
            return Ok(());
        };
        let max_stack = items
            .id(&key.item)
            .map_or(1, |id| items.max_stack(id))
            .max(1);
        let pos = [
            pos_mm[0] as f64 / 1000.0,
            pos_mm[1] as f64 / 1000.0 + 0.5,
            pos_mm[2] as f64 / 1000.0,
        ];
        let mut lines = Vec::new();
        let mut left = held.count;
        while left > 0 {
            let take = left.min(max_stack);
            lines.push(crate::authority::exec_throw::spawn_line(
                self,
                None,
                (pos, [0.0; 3]),
                (item_idx, take, 0),
            ));
            left -= take;
        }
        if lines.is_empty() {
            return Ok(());
        }
        let payload = lines.join("\n").into_bytes();
        let drops_rev = self.world.revision(DROPS_ID).unwrap_or(0);
        let floor = self.chests.rev().max(drops_rev);
        let op = self.copper_golems.alloc_op(floor);
        let who = (PlayerId(WRITER), OpId(op), now, Digest(0));
        let part = self.world_part(DROPS_ID, (WRITER, op), &payload);
        let logged = self.log_parts(
            Ledger::Server,
            who,
            mw_journal::Handoff::None,
            vec![part],
            &[],
        )?;
        if let Err(error) = self.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: WRITER,
            op,
            expected_revision: drops_rev,
            payload,
        }) {
            self.void_logged(logged, who.0, who.1, now);
            return Err(anyhow!("golem drop commit: {error:?}"));
        }
        Ok(())
    }
}
