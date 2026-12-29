//! 铜质自动分拣傀儡每拍推进（取物、巡检投箱与闲置重试）；氧化与凝固见 `lifecycle`。

use super::journal::{golem_part, next_host, WRITER};
use super::rules::{
    cell_base_mm, cell_of_mm, deposit_into_chest, dist_key, in_search_box, is_empty_chest,
    matches_with_space, pick_target_chest, take_from_chest,
};
use super::{GolemRecord, HeldItem, IDLE_MS, MAX_CARRY, MAX_VISITS, OXIDATION_STEP_MS, STEP_MS};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::{ContainersStage, Write};
use mw_sandbox::copper_golem::{is_copper_chest, is_sort_target_chest};
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 同步容器满度、合成器占/禁槽位数与铜傀儡雕像姿势的只读比较器强度。
    pub(in crate::authority) fn sync_circuit_meters(&mut self) {
        let items = self.chests.items();
        let names = self.block_names_near().ok();
        let mut readings: Vec<([Coord; 3], u8)> = Vec::new();
        for (&pos, chest) in self.chests.containers.iter() {
            let is_crafter = chest.slots().len() == mw_mod_containers::crafter::CRAFTER_SLOTS
                && names
                    .as_ref()
                    .is_some_and(|n| n(pos) == Some(mw_mod_containers::crafter::CRAFTER_BLOCK));
            let level = if is_crafter {
                mw_mod_containers::crafter_signal(chest.slots(), chest.memory())
            } else {
                mw_mod_containers::fullness_signal(chest.slots(), items)
            };
            if level > 0 {
                readings.push((pos, level));
            }
        }
        for &pos in self.copper_golems.statues.keys() {
            readings.push((pos, self.copper_golems.statue_signal(pos)));
        }
        drop(names);
        self.circuit.sync_meters(&readings);
    }

    /// 推进当前维度的未涂蜡铜箱氧化及全部活跃铜傀儡。
    pub(in crate::authority) fn step_copper_golems(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        self.step_copper_chests(now)?;
        self.prune_broken_statues();
        let ids: Vec<u64> = self.copper_golems.golems.keys().copied().collect();
        if ids.is_empty() {
            return Ok(());
        }
        for id in ids {
            let Some(rec) = self.copper_golems.golems.get(&id).cloned() else {
                continue;
            };
            if now < rec.last_step_ms.saturating_add(STEP_MS) {
                continue;
            }
            let dt = now.saturating_sub(rec.last_step_ms);
            self.step_one_golem(rec, dt, now)?;
        }
        Ok(())
    }

    fn step_one_golem(&mut self, mut rec: GolemRecord, dt: u64, now: u64) -> Result<()> {
        rec.last_step_ms = now;
        if !rec.waxed {
            rec.ox_timer_ms = rec.ox_timer_ms.saturating_add(dt);
            if rec.ox_timer_ms >= OXIDATION_STEP_MS {
                rec.ox_timer_ms = 0;
                if rec.oxidation < 3 {
                    rec.oxidation += 1;
                } else if self.freeze_golem(&rec, now)? {
                    return Ok(());
                }
            }
        }
        if now >= rec.idle_until_ms {
            let committed = if rec.held.is_none() {
                self.golem_try_take(&mut rec, now)?
            } else {
                self.golem_try_deposit(&mut rec, now)?
            };
            if committed {
                return Ok(());
            }
        }
        self.copper_golems.golems.insert(rec.id, rec);
        Ok(())
    }

    /// 从巡检范围内最近的非空铜箱取出至多 16 件同种物品（与铜傀儡状态同日志原子提交）。
    fn golem_try_take(&mut self, rec: &mut GolemRecord, now: u64) -> Result<bool> {
        let center = cell_of_mm(rec.pos_mm);
        let picked = {
            let Ok(names) = self.block_names_near() else {
                rec.idle_until_ms = now.saturating_add(IDLE_MS);
                return Ok(false);
            };
            self.chests
                .containers
                .iter()
                .filter(|&(pos, chest)| {
                    in_search_box(center, *pos)
                        && names(*pos).is_some_and(is_copper_chest)
                        && self.chests.containers.locks.allows(*pos, 0)
                        && chest.slots().iter().any(Option::is_some)
                })
                .min_by_key(|&(pos, _)| dist_key(center, *pos))
                .and_then(|(&pos, chest)| {
                    let (image, key, taken) = take_from_chest(chest, MAX_CARRY)?;
                    Some((pos, image, key, taken))
                })
        };
        let Some((pos, image, key, taken)) = picked else {
            rec.idle_until_ms = now.saturating_add(IDLE_MS);
            return Ok(false);
        };
        rec.held = Some(HeldItem::from_key(&key, taken));
        rec.visited.clear();
        rec.pos_mm = cell_base_mm(pos);
        let mut stage = ContainersStage::default();
        stage.put(pos, Write::Image(image));
        let mut next = next_host(self)?;
        next.golems.insert(rec.id, rec.clone());
        self.commit_golem_container(stage, next, now)?;
        Ok(true)
    }

    /// 向至多 10 只普通/陷阱箱投递手持物（优先同类有空位，其次空箱）；未投完则进入 7 秒闲置冷却。
    fn golem_try_deposit(&mut self, rec: &mut GolemRecord, now: u64) -> Result<bool> {
        let Some(held) = rec.held.clone() else {
            return Ok(false);
        };
        if rec.visited.len() >= MAX_VISITS {
            rec.visited.clear();
            rec.idle_until_ms = now.saturating_add(IDLE_MS);
            return Ok(false);
        }
        let center = cell_of_mm(rec.pos_mm);
        let key = held.res_key();
        let items = self.chests.items().clone();
        let next_target = {
            let Ok(names) = self.block_names_near() else {
                rec.idle_until_ms = now.saturating_add(IDLE_MS);
                return Ok(false);
            };
            let candidates: Vec<([Coord; 3], u8)> = self
                .chests
                .containers
                .iter()
                .filter(|&(pos, chest)| {
                    !chest.is_furnace()
                        && !rec.visited.contains(pos)
                        && in_search_box(center, *pos)
                        && names(*pos).is_some_and(is_sort_target_chest)
                        && self.chests.containers.locks.allows(*pos, 0)
                })
                .map(|(&pos, chest)| {
                    let tier = if matches_with_space(chest, &key, &items) {
                        0
                    } else if is_empty_chest(chest) {
                        1
                    } else {
                        2
                    };
                    (pos, tier)
                })
                .collect();
            pick_target_chest(center, &candidates)
        };
        let Some((target, tier)) = next_target else {
            rec.visited.clear();
            rec.idle_until_ms = now.saturating_add(IDLE_MS);
            return Ok(false);
        };
        rec.visited.push(target);
        rec.pos_mm = cell_base_mm(target);
        let deposited = if tier <= 1 {
            self.chests
                .containers
                .get(target)
                .and_then(|chest| deposit_into_chest(chest, &key, held.count, &items))
        } else {
            None
        };
        if let Some((image, placed)) = deposited {
            if placed >= held.count {
                rec.held = None;
                rec.visited.clear();
            } else {
                rec.held = Some(HeldItem::from_key(&key, held.count - placed));
                if rec.visited.len() >= MAX_VISITS {
                    rec.visited.clear();
                    rec.idle_until_ms = now.saturating_add(IDLE_MS);
                }
            }
            let mut stage = ContainersStage::default();
            stage.put(target, Write::Image(image));
            let mut next = next_host(self)?;
            next.golems.insert(rec.id, rec.clone());
            self.commit_golem_container(stage, next, now)?;
            return Ok(true);
        }
        if rec.visited.len() >= MAX_VISITS {
            rec.visited.clear();
            rec.idle_until_ms = now.saturating_add(IDLE_MS);
        }
        Ok(false)
    }

    /// 经交接日志原子提交铜傀儡的容器改动与最新傀儡状态。
    fn commit_golem_container(
        &mut self,
        stage: ContainersStage,
        mut next: super::CopperGolemHost,
        now: u64,
    ) -> Result<()> {
        let Some(chest_part) = self.chest_part(&stage) else {
            return Ok(());
        };
        let op = next.alloc_op(self.chests.rev());
        let who = (PlayerId(WRITER), OpId(op), now, Digest(0));
        let golem = golem_part(self, &next)?;
        self.log_parts(
            Ledger::Server,
            who,
            mw_journal::Handoff::None,
            vec![chest_part, golem],
            &[],
        )?;
        self.chests.commit(stage, now);
        self.copper_golems = next;
        Ok(())
    }
}
