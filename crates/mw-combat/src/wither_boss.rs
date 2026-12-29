//! 可召唤多首凋蚀首领状态机（纯整数、确定性）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]；不读取墙钟、不自建线程。
//! 宿主负责将召唤结构采样、爆炸破坏、弹体实体、音效与联机同步接线。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

pub use crate::wither_boss_summon::{
    validate_wither_summon, wither_summon_offsets, SummonMaterial, SummonOrientation,
    WitherSummonOffsets, WitherSummonPattern,
};

/// 凋蚀首领默认最大生命值。
pub const WITHER_MAX_HEALTH: u32 = 300;
/// 进入半血防箭冲锋阶段的生命阈值。
pub const WITHER_ARMORED_THRESHOLD: u32 = WITHER_MAX_HEALTH / 2;
/// 召唤后无敌蓄力默认刻数（11 秒 @ 20 TPS）。
pub const WITHER_SPAWN_CHARGE_TICKS: u32 = 220;
/// 蓄力结束触发大爆炸的半径（世界格）与强度（整数缩放）。
pub const WITHER_SPAWN_EXPLOSION_RADIUS: u32 = 7;
pub const WITHER_SPAWN_EXPLOSION_POWER: u32 = 70;
/// 浮空阶段主/侧头颅发射默认冷却（刻）及冲锋阶段冷却比例（万分比）。
pub const WITHER_PRIMARY_COOLDOWN_TICKS: u32 = 25;
pub const WITHER_SIDE_COOLDOWN_TICKS: u32 = 40;
pub const WITHER_ARMORED_COOLDOWN_BPS: u32 = 7_500;
/// 每隔多少次主发射升级为一发破坏强化弹。
pub const WITHER_CHARGED_SHOT_PERIOD: u8 = 4;
/// 弹体施加的凋蚀效果等级、持续刻数及强化破坏弹爆炸半径。
pub const WITHER_DECAY_EFFECT_LEVEL: u8 = 2;
pub const WITHER_DECAY_DURATION_TICKS: u32 = 200;
pub const WITHER_CHARGED_EXPLOSION_RADIUS: u32 = 3;
/// 击败后掉落星辰核心数量。
pub const WITHER_STAR_CORE_DROP_COUNT: u8 = 1;

/// 凋蚀首领阶段状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WitherPhase {
    SpawningCharge { charge_remaining_ticks: u32 },
    Airborne,
    ArmoredCharge,
    Defeated,
}

/// 凋蚀首领发射的弹体类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WitherProjectileKind {
    DecayBolt {
        decay_level: u8,
        duration_ticks: u32,
    },
    ChargedDestructive {
        decay_level: u8,
        duration_ticks: u32,
        explosion_radius: u32,
    },
}

/// 施加到首领上的伤害来源分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WitherDamageKind {
    Melee,
    Arrow,
    Explosion,
    Other,
}

/// 推进或受击后向宿主报告的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WitherStepEvent {
    None,
    SpawnExplosionTriggered {
        center: [Coord; 3],
        radius: u32,
        power: u32,
    },
    FiredProjectile {
        kind: WitherProjectileKind,
    },
    EnteredArmoredCharge,
    Defeated {
        star_core_drops: u8,
    },
}

/// 凋蚀首领确定性运行时状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WitherBossState {
    pub pos: [Coord; 3],
    pub health: u32,
    pub max_health: u32,
    pub phase: WitherPhase,
    pub elapsed_ticks: u64,
    pub primary_cooldown_ticks: u32,
    pub side_cooldown_ticks: u32,
    pub shot_counter: u8,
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

    pub const fn is_invulnerable(&self) -> bool {
        matches!(self.phase, WitherPhase::SpawningCharge { .. })
    }

    pub const fn is_arrow_shielded(&self) -> bool {
        matches!(self.phase, WitherPhase::ArmoredCharge)
    }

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
