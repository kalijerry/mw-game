//! 不祥之瓶触发式村落劫掠攻防波次状态机与村落英雄奖励规则（纯整数、确定性）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]；不读取墙钟、不自建线程。
//! 宿主负责将状态与实体生成、钟楼高亮、音效及联机同步接线。

mod types;

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

use crate::village_raid_waves::clamp_omen;
pub use crate::village_raid_waves::{
    total_waves_for_omen, wave_spec_for, RaidWaveMember, RaidWaveSpec, RaiderArchetype,
    MAX_OMEN_LEVEL, MIN_OMEN_LEVEL,
};
pub use types::*;

/// 村落劫掠攻防波次状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageRaidState {
    /// 触发本场劫掠的不祥征兆等级（`1..=5`）。
    pub omen_level: u8,
    /// 村落中心世界格坐标。
    pub village_center: [Coord; 3],
    /// 村落边界半径（世界格）。
    pub village_radius: u64,
    /// 当前 1-based 波次序号。
    pub current_wave: u8,
    /// 本场劫掠总波数。
    pub total_waves: u8,
    /// 当前攻防阶段状态。
    pub phase: RaidPhase,
    /// 本场劫掠已推进的累计游戏刻数。
    pub elapsed_ticks: u64,
    /// 总超时上限刻数。
    pub timeout_ticks: u64,
    /// 每波之间默认备战游戏刻数。
    pub prepare_ticks_per_wave: u32,
    /// 本场累计击杀的劫掠敌方数量。
    pub total_kills: u32,
}

/// 将不祥之瓶等级（1–5）转化为不祥征兆等级；越界返回 `None`。
pub const fn ominous_bottle_to_omen(bottle_level: u8) -> Option<u8> {
    if bottle_level >= MIN_OMEN_LEVEL && bottle_level <= MAX_OMEN_LEVEL {
        Some(bottle_level)
    } else {
        None
    }
}

/// 以 64 位 `Coord` 与 `i128` 差值判定坐标是否位于村落球形边界内，防溢出。
pub fn within_village_boundary(pos: [Coord; 3], center: [Coord; 3], radius: u64) -> bool {
    let r = u128::from(radius);
    let r_sq = r * r;
    let mut dist_sq: u128 = 0;
    for i in 0..3 {
        let abs_diff = (i128::from(pos[i]) - i128::from(center[i])).unsigned_abs();
        if abs_diff > r {
            return false;
        }
        let axis_sq = abs_diff * abs_diff;
        if axis_sq > r_sq - dist_sq {
            return false;
        }
        dist_sq += axis_sq;
    }
    true
}

/// 判定是否满足进入活跃村落边界并触发劫掠的条件，返回征兆等级。
pub fn can_trigger_village_raid(
    bottle_level: u8,
    player_pos: [Coord; 3],
    area: RaidTriggerArea,
) -> Option<u8> {
    if !area.active_village {
        return None;
    }
    let omen = ominous_bottle_to_omen(bottle_level)?;
    within_village_boundary(player_pos, area.center, area.radius).then_some(omen)
}

/// 按征兆等级计算村落英雄奖励（等级 1–5、持续刻数与折扣万分比）。
pub const fn village_hero_reward(omen_level: u8) -> VillageHeroReward {
    let level = clamp_omen(omen_level);
    let raw_bps = 3_000u16 + (level as u16 - 1) * 625;
    let discount_bps = if raw_bps > MAX_DISCOUNT_BPS {
        MAX_DISCOUNT_BPS
    } else {
        raw_bps
    };
    VillageHeroReward {
        level,
        duration_ticks: VILLAGE_HERO_BASE_DURATION_TICKS,
        discount_bps,
        grant_occupation_gift: true,
    }
}

/// 按万分比折扣安全计算成交价：防负价、防溢出，正原价最低保留 1。
pub fn apply_trade_discount(base_price: u64, discount_bps: u16) -> u64 {
    if base_price == 0 {
        return 0;
    }
    let clamped_bps = u128::from(discount_bps).min(u128::from(DISCOUNT_BPS_SCALE));
    let keep_bps = u128::from(DISCOUNT_BPS_SCALE) - clamped_bps;
    let discounted =
        u128::from(base_price).saturating_mul(keep_bps) / u128::from(DISCOUNT_BPS_SCALE);
    (discounted.min(u128::from(u64::MAX)) as u64).max(1)
}

impl VillageRaidState {
    /// 当满足触发条件时创建第 1 波备战状态的劫掠实例。
    pub fn try_start(
        bottle_level: u8,
        player_pos: [Coord; 3],
        area: RaidTriggerArea,
    ) -> Option<Self> {
        let omen_level = can_trigger_village_raid(bottle_level, player_pos, area)?;
        Some(Self {
            omen_level,
            village_center: area.center,
            village_radius: area.radius,
            current_wave: 1,
            total_waves: total_waves_for_omen(omen_level),
            phase: RaidPhase::Preparing {
                prepare_remaining_ticks: DEFAULT_RAID_PREPARE_TICKS,
            },
            elapsed_ticks: 0,
            timeout_ticks: DEFAULT_RAID_TIMEOUT_TICKS,
            prepare_ticks_per_wave: DEFAULT_RAID_PREPARE_TICKS,
            total_kills: 0,
        })
    }

    /// 覆盖备战刻数与总超时刻数，便于宿主机或测试精确驱动。
    pub fn with_timings(mut self, prepare_ticks_per_wave: u32, timeout_ticks: u64) -> Self {
        self.prepare_ticks_per_wave = prepare_ticks_per_wave;
        self.timeout_ticks = timeout_ticks;
        if let RaidPhase::Preparing { .. } = self.phase {
            self.phase = RaidPhase::Preparing {
                prepare_remaining_ticks: prepare_ticks_per_wave,
            };
        }
        self
    }

    /// 状态机是否已进入终态。
    pub const fn is_finished(&self) -> bool {
        matches!(
            self.phase,
            RaidPhase::Victory | RaidPhase::Defeat | RaidPhase::Expired
        )
    }

    /// 按确定性游戏刻推进备战、超时与村落存活判定。
    pub fn advance_ticks(&mut self, delta_ticks: u64, village_alive: bool) -> RaidStepEvent {
        if self.is_finished() {
            return RaidStepEvent::None;
        }
        self.elapsed_ticks = self.elapsed_ticks.saturating_add(delta_ticks);
        if !village_alive {
            self.phase = RaidPhase::Defeat;
            return RaidStepEvent::Defeat;
        }
        if self.elapsed_ticks >= self.timeout_ticks {
            self.phase = RaidPhase::Expired;
            return RaidStepEvent::Expired;
        }
        if let RaidPhase::Preparing {
            prepare_remaining_ticks,
        } = self.phase
        {
            let dec = delta_ticks.min(u64::from(u32::MAX)) as u32;
            let next_rem = prepare_remaining_ticks.saturating_sub(dec);
            if next_rem == 0 {
                let total_enemies = wave_spec_for(self.omen_level, self.current_wave)
                    .map(|s| s.total_enemies())
                    .unwrap_or(0);
                self.phase = RaidPhase::Active {
                    wave_total_enemies: total_enemies,
                    enemies_remaining: total_enemies,
                };
                return RaidStepEvent::WaveStarted {
                    wave: self.current_wave,
                    total_enemies,
                };
            }
            self.phase = RaidPhase::Preparing {
                prepare_remaining_ticks: next_rem,
            };
        }
        RaidStepEvent::None
    }

    /// 记录本波击杀数；清零后进入下一波备战或结算胜利。
    pub fn record_kills(&mut self, kills: u32, village_alive: bool) -> RaidStepEvent {
        if self.is_finished() {
            return RaidStepEvent::None;
        }
        if !village_alive {
            self.phase = RaidPhase::Defeat;
            return RaidStepEvent::Defeat;
        }
        let RaidPhase::Active {
            wave_total_enemies,
            enemies_remaining,
        } = self.phase
        else {
            return RaidStepEvent::None;
        };
        let actual = kills.min(enemies_remaining);
        self.total_kills = self.total_kills.saturating_add(actual);
        let remaining = enemies_remaining - actual;
        if remaining > 0 {
            self.phase = RaidPhase::Active {
                wave_total_enemies,
                enemies_remaining: remaining,
            };
            return RaidStepEvent::None;
        }
        if self.current_wave >= self.total_waves {
            self.phase = RaidPhase::Victory;
            return RaidStepEvent::Victory(village_hero_reward(self.omen_level));
        }
        let cleared_wave = self.current_wave;
        self.current_wave += 1;
        self.phase = RaidPhase::Preparing {
            prepare_remaining_ticks: self.prepare_ticks_per_wave,
        };
        RaidStepEvent::WaveCleared {
            cleared_wave,
            next_wave: self.current_wave,
        }
    }

    /// 返回当前波次剩余敌人千分比（用于顶部进度条）。
    pub fn progress_permille(&self) -> u16 {
        match self.phase {
            RaidPhase::Active {
                wave_total_enemies,
                enemies_remaining,
            } if wave_total_enemies > 0 => {
                ((u64::from(enemies_remaining) * 1_000) / u64::from(wave_total_enemies)) as u16
            }
            RaidPhase::Preparing { .. } => 1_000,
            _ => 0,
        }
    }
}
