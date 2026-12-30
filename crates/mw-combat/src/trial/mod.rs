//! 自愿触发的防线试炼 / 首领讨伐纯规则状态机（仅依赖整数游戏毫秒、`Coord` 与确定性骰序）。
//!
//! 未显式调用 [`Trial::start`] 时不刷怪、不破坏任何离线基地；
//! 所有推进按精确事件时间戳执行，确保单次跳步与任意分步推进状态完全一致。

mod save;
mod spawn;
mod step;
mod types;

use crate::within;
use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet};

pub use types::*;

/// 试炼持久状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    pub(crate) phase: TrialPhase,
    pub(crate) anchor: [Coord; 3],
    pub(crate) run_counter: u64,
    pub(crate) next_entity_id: u64,
    pub(crate) participants: u32,
    pub(crate) absent_since_ms: Option<u64>,
    pub(crate) entities: BTreeSet<u64>,
    pub(crate) first_clear_done: bool,
    pub(crate) first_clear_run_id: Option<u64>,
    pub(crate) rewards: BTreeMap<u64, TrialReward>,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            phase: TrialPhase::Idle,
            anchor: [0; 3],
            run_counter: 0,
            next_entity_id: TRIAL_ENTITY_BASE_ID,
            participants: 0,
            absent_since_ms: None,
            entities: BTreeSet::new(),
            first_clear_done: false,
            first_clear_run_id: None,
            rewards: BTreeMap::new(),
        }
    }
}

impl Trial {
    /// 返回当前试炼阶段。
    pub fn phase(&self) -> &TrialPhase {
        &self.phase
    }
    /// 返回试炼场锚点坐标。
    pub fn anchor(&self) -> [Coord; 3] {
        self.anchor
    }
    /// 判断试炼当前是否处于准备、波次或首领活跃阶段。
    pub fn is_active(&self) -> bool {
        matches!(
            self.phase,
            TrialPhase::Prep { .. } | TrialPhase::Wave { .. } | TrialPhase::Boss { .. }
        )
    }
    /// 返回当前存活的试炼实体编号集合。
    pub fn entities(&self) -> &BTreeSet<u64> {
        &self.entities
    }
    /// 判断给定实体编号是否属于当前试炼。
    pub fn is_trial_entity(&self, id: u64) -> bool {
        self.entities.contains(&id)
    }
    /// 若当前处于首领战阶段，返回首领实体编号。
    pub fn boss_id(&self) -> Option<u64> {
        match self.phase {
            TrialPhase::Boss { boss_id, .. } => Some(boss_id),
            _ => None,
        }
    }
    /// 返回当前记录的场内参战人数。
    pub fn participants(&self) -> u32 {
        self.participants
    }
    /// 返回全员离场开始计时的时刻（毫秒）；有人在场时为 `None`。
    pub fn absent_since_ms(&self) -> Option<u64> {
        self.absent_since_ms
    }
    /// 是否已完成全档首次通关。
    pub fn first_clear_done(&self) -> bool {
        self.first_clear_done
    }
    /// 返回达成首次通关的场次编号。
    pub fn first_clear_run_id(&self) -> Option<u64> {
        self.first_clear_run_id
    }
    /// 返回全部历史试炼奖励账本。
    pub fn rewards(&self) -> &BTreeMap<u64, TrialReward> {
        &self.rewards
    }
    /// 按场次编号查询奖励记录。
    pub fn reward(&self, run_id: u64) -> Option<&TrialReward> {
        self.rewards.get(&run_id)
    }
    /// 判定给定坐标是否位于试炼场半径内。
    pub fn in_arena(&self, pos: [Coord; 3]) -> bool {
        within(self.anchor, pos, TRIAL_ARENA_RADIUS).is_some()
    }
    /// 在指定锚点开启新一轮试炼并进入准备倒计时。
    pub fn start(&mut self, anchor: [Coord; 3], now_ms: u64) -> Result<u64, String> {
        if self.is_active() {
            return Err("试炼已在进行中".into());
        }
        self.run_counter = self.run_counter.checked_add(1).ok_or("试炼场次溢出")?;
        let run_id = self.run_counter;
        self.anchor = anchor;
        self.participants = 1;
        self.absent_since_ms = None;
        self.entities.clear();
        self.phase = TrialPhase::Prep {
            run_id,
            next_at_ms: now_ms.saturating_add(TRIAL_PREP_MS),
        };
        Ok(run_id)
    }
    /// 更新场内参战人数，在活跃期间无人时启动撤离宽限计时。
    pub fn set_presence(&mut self, count: u32, now_ms: u64) {
        self.participants = count;
        if !self.is_active() {
            self.absent_since_ms = None;
            return;
        }
        if count == 0 {
            self.absent_since_ms.get_or_insert(now_ms);
        } else {
            self.absent_since_ms = None;
        }
    }
    /// 返回下一次需要唤醒状态机推进的游戏时刻（毫秒）。
    pub fn next_wake_ms(&self) -> Option<u64> {
        let phase_wake = match self.phase {
            TrialPhase::Prep { next_at_ms, .. } | TrialPhase::Wave { next_at_ms, .. } => {
                Some(next_at_ms)
            }
            TrialPhase::Boss { enrage_at_ms, .. } => Some(enrage_at_ms),
            TrialPhase::Idle | TrialPhase::Victory { .. } | TrialPhase::Failed { .. } => None,
        }?;
        match self.absent_since_ms {
            Some(since) => Some(phase_wake.min(since.saturating_add(TRIAL_LEAVE_GRACE_MS))),
            None => Some(phase_wake),
        }
    }
    /// 幂等领取指定场次的通关奖励；已领取或不存在时返回 `None`。
    pub fn claim_reward(&mut self, run_id: u64) -> Option<TrialReward> {
        let entry = self.rewards.get_mut(&run_id)?;
        if entry.claimed {
            return None;
        }
        entry.claimed = true;
        Some(entry.clone())
    }
}
