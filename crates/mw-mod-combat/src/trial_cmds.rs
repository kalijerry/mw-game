//! 自愿触发的防线试炼/首领讨伐命令接线、事件落地与奖励账本幂等领取。

use super::*;
use crate::commands::num;
use mw_combat::trial::{FailReason, SpawnOrder, TrialEvent, TrialReward};

/// 试炼推进期间通过运行期上下文发出的状态通知。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialNotice {
    /// 对应的试炼事件。
    pub event: TrialEvent,
}

impl CombatSnapshot {
    pub(super) fn damage(&mut self, table: &MobTable, id: u64, n: u32, regen: bool) -> (u32, bool) {
        let is_boss = self.trial.boss_id() == Some(id);
        let target = self.enemies.get_mut(&id).expect("索敌结果仍存活");
        let loss = n.min(target.fighter.hp);
        target.fighter.hp -= loss;
        let killed = target.fighter.hp == 0;
        if regen && !killed {
            let f = &mut target.fighter;
            f.hp = f.hp.saturating_add(f.regen_per_s).min(f.max_hp);
        }
        if killed {
            if let Some(e) = self.enemies.remove(&id) {
                // 首领奖励统一登记在试炼奖励账本中，避免与普通掉落重复发奖。
                if !is_boss {
                    self.later.drop_loot(table, id, &e.kind, e.pos);
                }
            }
            self.kills = self.kills.saturating_add(1);
        }
        (loss, killed)
    }
    pub(super) fn has_periodic_work(&self) -> bool {
        self.needs_regen()
            || self.later.firing(!self.enemies.is_empty())
            || self
                .towers
                .values()
                .any(|t| t.status() == TurretStatus::Firing)
    }
    /// 应用一批试炼事件：刷出波次/首领敌人，或在失败/撤退/通关时安全移除剩余试炼实体（不掉落、不计击倒）。
    pub(super) fn apply_trial_events(&mut self, events: Vec<TrialEvent>) -> Vec<TrialEvent> {
        for ev in &events {
            match ev {
                TrialEvent::SpawnRequested(order) => self.spawn_trial_order(order),
                TrialEvent::Failed { cleanup_ids, .. }
                | TrialEvent::Cleared { cleanup_ids, .. } => {
                    for id in cleanup_ids {
                        self.enemies.remove(id);
                    }
                }
                TrialEvent::WaveStarted { .. } | TrialEvent::BossPhaseChanged { .. } => {}
            }
        }
        events
    }

    fn spawn_trial_order(&mut self, order: &SpawnOrder) {
        if self.enemies.contains_key(&order.entity_id) {
            return;
        }
        let elite = if order.affixes.is_empty() {
            None
        } else {
            Some(Elite {
                affixes: order.affixes.clone(),
            })
        };
        let max_hp = elite
            .as_ref()
            .map_or(order.base_hp, |e| e.max_hp(order.base_hp));
        let regen_per_s = elite.as_ref().map_or(0, Elite::regen_per_s);
        self.enemies.insert(
            order.entity_id,
            Hostile {
                kind: order.kind.clone(),
                pos: order.pos,
                elite,
                fighter: Fighter {
                    hp: max_hp,
                    max_hp,
                    regen_per_s,
                },
                last_attack_ms: 0,
                trait_: None,
                biome: None,
            },
        );
    }

    /// 敌人受击或被击倒后同步试炼状态（波次提前清空、首领阶段切换或通关结算）。
    pub(super) fn sync_trial_after_hit(
        &mut self,
        seed: u64,
        id: u64,
        killed: bool,
        now_ms: u64,
    ) -> Vec<TrialEvent> {
        let events = if killed {
            self.trial.on_entity_removed(seed, id, now_ms)
        } else if self.trial.boss_id() == Some(id) {
            match self.enemies.get(&id) {
                Some(e) => self
                    .trial
                    .on_boss_hp(seed, id, e.fighter.hp, e.fighter.max_hp, now_ms),
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        self.apply_trial_events(events)
    }

    /// 将下一次试炼事件时刻合并进系统唤醒时刻。
    pub(super) fn merge_trial_wake(&mut self) {
        if let Some(at) = self.trial.next_wake_ms() {
            self.due_ms = Some(self.due_ms.map_or(at, |cur| cur.min(at)));
        }
    }
}

impl CombatSystem {
    /// 幂等领取指定场次的试炼奖励；已领取或不存在时返回 `None`。
    pub fn claim_trial_reward(&mut self, run_id: u64) -> Option<TrialReward> {
        self.state.trial.claim_reward(run_id)
    }

    /// 将试炼推进到 `now_ms`，并返回本次落地的所有事件。
    pub fn advance_trial(&mut self, now_ms: u64) -> Vec<TrialEvent> {
        let events = self.state.trial.advance(self.seed, now_ms);
        let applied = self.state.apply_trial_events(events);
        self.state.merge_trial_wake();
        applied
    }

    /// 解析并执行试炼相关文本命令。
    pub(super) fn apply_trial(&mut self, words: &[&str]) -> Result<u32, String> {
        match words {
            ["trial_start", x, y, z, now_ms] => {
                let pos = [num::<Coord>(x)?, num::<Coord>(y)?, num::<Coord>(z)?];
                let run_id = self.state.trial.start(pos, num::<u64>(now_ms)?)?;
                self.state.merge_trial_wake();
                Ok(run_id as u32)
            }
            ["trial_presence", count, now_ms] => {
                self.state
                    .trial
                    .set_presence(num::<u32>(count)?, num::<u64>(now_ms)?);
                self.state.merge_trial_wake();
                Ok(self.state.trial.participants())
            }
            ["trial_retreat", now_ms] => {
                let ev = self
                    .state
                    .trial
                    .fail(FailReason::Retreated, num::<u64>(now_ms)?)
                    .ok_or("当前没有进行中的试炼")?;
                let removed = match &ev {
                    TrialEvent::Failed { cleanup_ids, .. } => cleanup_ids.len() as u32,
                    _ => 0,
                };
                self.state.apply_trial_events(vec![ev]);
                Ok(removed)
            }
            ["trial_defeat", now_ms] => {
                let ev = self
                    .state
                    .trial
                    .fail(FailReason::Defeated, num::<u64>(now_ms)?)
                    .ok_or("当前没有进行中的试炼")?;
                let removed = match &ev {
                    TrialEvent::Failed { cleanup_ids, .. } => cleanup_ids.len() as u32,
                    _ => 0,
                };
                self.state.apply_trial_events(vec![ev]);
                Ok(removed)
            }
            ["trial_advance", now_ms] => {
                let events = self.advance_trial(num::<u64>(now_ms)?);
                Ok(events.len() as u32)
            }
            ["trial_claim", run_id] => {
                let run_id = num::<u64>(run_id)?;
                let count = self
                    .state
                    .trial
                    .claim_reward(run_id)
                    .map_or(0, |r| r.items.len() as u32);
                Ok(count)
            }
            _ => self.apply_later(words),
        }
    }
}
