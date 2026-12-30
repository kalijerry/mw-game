//! 可召唤多首凋蚀首领状态机（纯整数、确定性）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]；不读取墙钟、不自建线程。
//! 宿主负责将召唤结构采样、爆炸破坏、弹体实体、音效与联机同步接线。

mod types;

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

pub use crate::wither_boss_summon::{
    validate_wither_summon, wither_summon_offsets, SummonMaterial, SummonOrientation,
    WitherSummonOffsets, WitherSummonPattern,
};
pub use types::*;

/// 凋蚀首领确定性运行时状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WitherBossState {
    /// 当前世界格坐标。
    pub pos: [Coord; 3],
    /// 当前生命值。
    pub health: u32,
    /// 最大生命值。
    pub max_health: u32,
    /// 当前状态机阶段。
    pub phase: WitherPhase,
    /// 累计推进游戏刻数。
    pub elapsed_ticks: u64,
    /// 主头颅发射剩余冷却刻数。
    pub primary_cooldown_ticks: u32,
    /// 侧头颅发射剩余冷却刻数。
    pub side_cooldown_ticks: u32,
    /// 主发射累计计数（用于每周期升级为强化破坏弹）。
    pub shot_counter: u8,
    /// 是否已掉落过星辰核心（防止重复结算）。
    pub star_core_dropped: bool,
}

impl WitherBossState {
    /// 校验召唤结构并创建处于无敌蓄力阶段的首领实例。
    pub fn try_summon(pattern: WitherSummonPattern) -> Option<Self> {
        let pos = validate_wither_summon(pattern)?;
        Some(Self {
            pos,
            health: WITHER_MAX_HEALTH,
            max_health: WITHER_MAX_HEALTH,
            phase: WitherPhase::SpawningCharge {
                charge_remaining_ticks: WITHER_SPAWN_CHARGE_TICKS,
            },
            elapsed_ticks: 0,
            primary_cooldown_ticks: WITHER_PRIMARY_COOLDOWN_TICKS,
            side_cooldown_ticks: WITHER_SIDE_COOLDOWN_TICKS,
            shot_counter: 0,
            star_core_dropped: false,
        })
    }

    /// 覆盖无敌蓄力刻数，便于测试或宿主精确驱动。
    pub fn with_charge_ticks(mut self, charge_ticks: u32) -> Self {
        if matches!(self.phase, WitherPhase::SpawningCharge { .. }) {
            self.phase = WitherPhase::SpawningCharge {
                charge_remaining_ticks: charge_ticks,
            };
        }
        self
    }

    /// 是否处于召唤蓄力无敌阶段。
    pub const fn is_invulnerable(&self) -> bool {
        matches!(self.phase, WitherPhase::SpawningCharge { .. })
    }

    /// 是否处于半血防箭冲锋阶段。
    pub const fn is_arrow_shielded(&self) -> bool {
        matches!(self.phase, WitherPhase::ArmoredCharge)
    }

    /// 是否已被击败。
    pub const fn is_defeated(&self) -> bool {
        matches!(self.phase, WitherPhase::Defeated)
    }

    /// 返回当前阶段施加的凋蚀效果等级（未激活/已击败为 0）。
    pub const fn decay_effect_level(&self) -> u8 {
        match self.phase {
            WitherPhase::Airborne | WitherPhase::ArmoredCharge => WITHER_DECAY_EFFECT_LEVEL,
            WitherPhase::SpawningCharge { .. } | WitherPhase::Defeated => 0,
        }
    }

    /// 返回当前生命值千分比（用于顶部首领血条）。
    pub fn health_permille(&self) -> u16 {
        if self.max_health == 0 {
            return 0;
        }
        ((u64::from(self.health) * 1_000) / u64::from(self.max_health)).min(1_000) as u16
    }

    fn decay_bolt() -> WitherProjectileKind {
        WitherProjectileKind::DecayBolt {
            decay_level: WITHER_DECAY_EFFECT_LEVEL,
            duration_ticks: WITHER_DECAY_DURATION_TICKS,
        }
    }

    fn reset_cooldown(&self, base_ticks: u32) -> u32 {
        if self.is_arrow_shielded() {
            ((u64::from(base_ticks) * u64::from(WITHER_ARMORED_COOLDOWN_BPS)) / 10_000).max(1)
                as u32
        } else {
            base_ticks
        }
    }

    /// 施加伤害并处理阶段切换与星辰核心掉落。
    pub fn apply_damage(&mut self, amount: u32, kind: WitherDamageKind) -> WitherStepEvent {
        let blocked = amount == 0
            || self.is_invulnerable()
            || self.is_defeated()
            || (kind == WitherDamageKind::Arrow && self.is_arrow_shielded());
        if blocked {
            return WitherStepEvent::None;
        }
        self.health = self.health.saturating_sub(amount);
        if self.health == 0 {
            self.phase = WitherPhase::Defeated;
            let drops = if self.star_core_dropped {
                0
            } else {
                WITHER_STAR_CORE_DROP_COUNT
            };
            self.star_core_dropped = true;
            return WitherStepEvent::Defeated {
                star_core_drops: drops,
            };
        }
        if self.phase == WitherPhase::Airborne && self.health <= WITHER_ARMORED_THRESHOLD {
            self.phase = WitherPhase::ArmoredCharge;
            return WitherStepEvent::EnteredArmoredCharge;
        }
        WitherStepEvent::None
    }

    /// 按游戏刻确定性推进蓄力爆炸与弹体冷却。
    pub fn advance_ticks(&mut self, delta_ticks: u64, has_target: bool) -> Vec<WitherStepEvent> {
        let mut events = Vec::new();
        if self.is_defeated() || delta_ticks == 0 {
            return events;
        }
        self.elapsed_ticks = self.elapsed_ticks.saturating_add(delta_ticks);
        let dec = delta_ticks.min(u64::from(u32::MAX)) as u32;
        if let WitherPhase::SpawningCharge {
            charge_remaining_ticks,
        } = self.phase
        {
            let next_rem = charge_remaining_ticks.saturating_sub(dec);
            if next_rem == 0 {
                self.phase = WitherPhase::Airborne;
                events.push(WitherStepEvent::SpawnExplosionTriggered {
                    center: self.pos,
                    radius: WITHER_SPAWN_EXPLOSION_RADIUS,
                    power: WITHER_SPAWN_EXPLOSION_POWER,
                });
            } else {
                self.phase = WitherPhase::SpawningCharge {
                    charge_remaining_ticks: next_rem,
                };
            }
            return events;
        }
        self.primary_cooldown_ticks = self.primary_cooldown_ticks.saturating_sub(dec);
        self.side_cooldown_ticks = self.side_cooldown_ticks.saturating_sub(dec);
        if !has_target {
            return events;
        }
        if self.primary_cooldown_ticks == 0 {
            self.shot_counter = self.shot_counter.wrapping_add(1);
            let kind = if self.shot_counter % WITHER_CHARGED_SHOT_PERIOD == 0 {
                WitherProjectileKind::ChargedDestructive {
                    decay_level: WITHER_DECAY_EFFECT_LEVEL,
                    duration_ticks: WITHER_DECAY_DURATION_TICKS,
                    explosion_radius: WITHER_CHARGED_EXPLOSION_RADIUS,
                }
            } else {
                Self::decay_bolt()
            };
            self.primary_cooldown_ticks = self.reset_cooldown(WITHER_PRIMARY_COOLDOWN_TICKS);
            events.push(WitherStepEvent::FiredProjectile { kind });
        }
        if self.side_cooldown_ticks == 0 {
            self.side_cooldown_ticks = self.reset_cooldown(WITHER_SIDE_COOLDOWN_TICKS);
            events.push(WitherStepEvent::FiredProjectile {
                kind: Self::decay_bolt(),
            });
        }
        events
    }
}
