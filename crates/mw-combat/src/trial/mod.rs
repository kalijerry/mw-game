//! 自愿触发的防线试炼 / 首领讨伐纯规则状态机（仅依赖整数游戏毫秒、`Coord` 与确定性骰序）。
//!
//! 未显式调用 [`Trial::start`] 时不刷怪、不破坏任何离线基地；
//! 所有推进按精确事件时间戳执行，确保单次跳步与任意分步推进状态完全一致。

mod save;
mod spawn;
mod step;

use crate::{within, Affix};
use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 试炼实体编号保留起始值，避免与宿主分配的低位实体编号冲突。
pub const TRIAL_ENTITY_BASE_ID: u64 = 1 << 40;
/// 默认准备倒计时（游戏毫秒）。
pub const TRIAL_PREP_MS: u64 = 3_000;
/// 默认单波间隔时长（游戏毫秒）。
pub const TRIAL_WAVE_MS: u64 = 20_000;
/// 默认全员离场撤退宽限（游戏毫秒）。
pub const TRIAL_LEAVE_GRACE_MS: u64 = 10_000;
/// 默认首领狂暴超时（游戏毫秒）。
pub const TRIAL_BOSS_ENRAGE_MS: u64 = 90_000;
/// 默认试炼场半径（格）。
pub const TRIAL_ARENA_RADIUS: u32 = 32;
/// 默认首领基础生命。
pub const TRIAL_BOSS_BASE_HP: u32 = 60;
/// 默认首领生物种类（须已登记在 `mobs.json`）。
pub const TRIAL_BOSS_KIND: &str = "base:mob_glider";
/// 每次通关基础奖励。
pub const CLEAR_REWARD: &[(&str, u32)] = &[("base:bone", 6), ("base:chitin", 3)];
/// 首次通关额外奖励（全档仅发放一次）。
pub const FIRST_CLEAR_BONUS: &[(&str, u32)] = &[("base:membrane", 4), ("base:chitin", 4)];

/// 单波刷怪配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveSpec {
    pub budget: u32,
    pub duration_ms: u64,
    pub base_hp: u32,
    pub mob_pool: &'static [&'static str],
}

/// 默认三波配置（完成后召唤首领）。
pub const DEFAULT_WAVES: &[WaveSpec] = &[
    WaveSpec {
        budget: 3,
        duration_ms: TRIAL_WAVE_MS,
        base_hp: 10,
        mob_pool: &["base:mob_wanderer", "base:mob_slinger"],
    },
    WaveSpec {
        budget: 5,
        duration_ms: TRIAL_WAVE_MS,
        base_hp: 14,
        mob_pool: &["base:mob_slinger", "base:mob_crawler"],
    },
    WaveSpec {
        budget: 7,
        duration_ms: TRIAL_WAVE_MS,
        base_hp: 18,
        mob_pool: &["base:mob_crawler", "base:mob_lurker", "base:mob_burrower"],
    },
];

/// 试炼失败或中止原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailReason {
    Defeated,
    Retreated,
    TimedOut,
}

/// 试炼当前阶段。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TrialPhase {
    #[default]
    Idle,
    Prep {
        run_id: u64,
        next_at_ms: u64,
    },
    Wave {
        run_id: u64,
        index: u32,
        total: u32,
        next_at_ms: u64,
    },
    Boss {
        run_id: u64,
        boss_id: u64,
        phase: u8,
        affixes: Vec<Affix>,
        enrage_at_ms: u64,
    },
    Victory {
        run_id: u64,
        at_ms: u64,
        first_clear: bool,
    },
    Failed {
        run_id: u64,
        at_ms: u64,
        reason: FailReason,
    },
}

/// 试炼发出的确定性刷怪指令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnOrder {
    pub entity_id: u64,
    pub wave: u32,
    pub kind: String,
    pub pos: [Coord; 3],
    pub base_hp: u32,
    pub is_boss: bool,
    pub affixes: Vec<Affix>,
}

/// 试炼结算奖励账本条目（按 `run_id` 幂等登记与领取）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialReward {
    pub run_id: u64,
    pub first_clear: bool,
    pub items: Vec<(String, u32)>,
    pub claimed: bool,
}

/// 推进过程中产生的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrialEvent {
    WaveStarted {
        run_id: u64,
        wave: u32,
        total: u32,
        at_ms: u64,
    },
    SpawnRequested(SpawnOrder),
    BossPhaseChanged {
        run_id: u64,
        boss_id: u64,
        phase: u8,
        at_ms: u64,
    },
    Cleared {
        run_id: u64,
        first_clear: bool,
        at_ms: u64,
        cleanup_ids: Vec<u64>,
    },
    Failed {
        run_id: u64,
        reason: FailReason,
        at_ms: u64,
        cleanup_ids: Vec<u64>,
    },
}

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
    pub fn phase(&self) -> &TrialPhase {
        &self.phase
    }
    pub fn anchor(&self) -> [Coord; 3] {
        self.anchor
    }
    pub fn is_active(&self) -> bool {
        matches!(
            self.phase,
            TrialPhase::Prep { .. } | TrialPhase::Wave { .. } | TrialPhase::Boss { .. }
        )
    }
    pub fn entities(&self) -> &BTreeSet<u64> {
        &self.entities
    }
    pub fn is_trial_entity(&self, id: u64) -> bool {
        self.entities.contains(&id)
    }
    pub fn boss_id(&self) -> Option<u64> {
        match self.phase {
            TrialPhase::Boss { boss_id, .. } => Some(boss_id),
            _ => None,
        }
    }
    pub fn participants(&self) -> u32 {
        self.participants
    }
    pub fn absent_since_ms(&self) -> Option<u64> {
        self.absent_since_ms
    }
    pub fn first_clear_done(&self) -> bool {
        self.first_clear_done
    }
    pub fn first_clear_run_id(&self) -> Option<u64> {
        self.first_clear_run_id
    }
    pub fn rewards(&self) -> &BTreeMap<u64, TrialReward> {
        &self.rewards
    }
    pub fn reward(&self, run_id: u64) -> Option<&TrialReward> {
        self.rewards.get(&run_id)
    }
    pub fn in_arena(&self, pos: [Coord; 3]) -> bool {
        within(self.anchor, pos, TRIAL_ARENA_RADIUS).is_some()
    }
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
    pub fn claim_reward(&mut self, run_id: u64) -> Option<TrialReward> {
        let entry = self.rewards.get_mut(&run_id)?;
        if entry.claimed {
            return None;
        }
        entry.claimed = true;
        Some(entry.clone())
    }
}
