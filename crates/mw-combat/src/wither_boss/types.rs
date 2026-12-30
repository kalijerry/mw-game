//! 凋蚀首领状态机的常量、阶段、弹体、伤害分类与事件类型。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 凋蚀首领默认最大生命值。
pub const WITHER_MAX_HEALTH: u32 = 300;
/// 进入半血防箭冲锋阶段的生命阈值。
pub const WITHER_ARMORED_THRESHOLD: u32 = WITHER_MAX_HEALTH / 2;
/// 召唤后无敌蓄力默认刻数（11 秒 @ 20 TPS）。
pub const WITHER_SPAWN_CHARGE_TICKS: u32 = 220;
/// 蓄力结束触发大爆炸的半径（世界格）。
pub const WITHER_SPAWN_EXPLOSION_RADIUS: u32 = 7;
/// 蓄力结束触发大爆炸的强度（整数缩放）。
pub const WITHER_SPAWN_EXPLOSION_POWER: u32 = 70;
/// 浮空阶段主头颅发射默认冷却（刻）。
pub const WITHER_PRIMARY_COOLDOWN_TICKS: u32 = 25;
/// 浮空阶段侧头颅发射默认冷却（刻）。
pub const WITHER_SIDE_COOLDOWN_TICKS: u32 = 40;
/// 冲锋阶段发射冷却缩放比例（万分比，75%）。
pub const WITHER_ARMORED_COOLDOWN_BPS: u32 = 7_500;
/// 每隔多少次主发射升级为一发破坏强化弹。
pub const WITHER_CHARGED_SHOT_PERIOD: u8 = 4;
/// 弹体施加的凋蚀效果等级。
pub const WITHER_DECAY_EFFECT_LEVEL: u8 = 2;
/// 弹体施加的凋蚀效果持续刻数。
pub const WITHER_DECAY_DURATION_TICKS: u32 = 200;
/// 强化破坏弹爆炸半径（世界格）。
pub const WITHER_CHARGED_EXPLOSION_RADIUS: u32 = 3;
/// 击败后掉落星辰核心数量。
pub const WITHER_STAR_CORE_DROP_COUNT: u8 = 1;

/// 凋蚀首领阶段状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WitherPhase {
    /// 召唤后的无敌蓄力阶段。
    SpawningCharge {
        /// 蓄力剩余游戏刻数。
        charge_remaining_ticks: u32,
    },
    /// 浮空远程攻击阶段。
    Airborne,
    /// 半血防箭冲锋阶段。
    ArmoredCharge,
    /// 已被击败终态。
    Defeated,
}

/// 凋蚀首领发射的弹体类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WitherProjectileKind {
    /// 常规凋蚀弹。
    DecayBolt {
        /// 施加的凋蚀等级。
        decay_level: u8,
        /// 凋蚀持续游戏刻数。
        duration_ticks: u32,
    },
    /// 强化破坏弹（命中后引发小范围爆炸）。
    ChargedDestructive {
        /// 施加的凋蚀等级。
        decay_level: u8,
        /// 凋蚀持续游戏刻数。
        duration_ticks: u32,
        /// 爆炸破坏半径（世界格）。
        explosion_radius: u32,
    },
}

/// 施加到首领上的伤害来源分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WitherDamageKind {
    /// 近战攻击。
    Melee,
    /// 箭矢投射物（在防箭冲锋阶段被免疫）。
    Arrow,
    /// 爆炸伤害。
    Explosion,
    /// 其他伤害来源。
    Other,
}

/// 推进或受击后向宿主报告的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WitherStepEvent {
    /// 无阶段变化或发射事件。
    None,
    /// 无敌蓄力结束并触发大爆炸。
    SpawnExplosionTriggered {
        /// 爆炸中心世界格坐标。
        center: [Coord; 3],
        /// 爆炸半径（世界格）。
        radius: u32,
        /// 爆炸强度（整数缩放）。
        power: u32,
    },
    /// 发射了一枚头颅弹体。
    FiredProjectile {
        /// 弹体类别与参数。
        kind: WitherProjectileKind,
    },
    /// 生命降至半血及以下并进入防箭冲锋阶段。
    EnteredArmoredCharge,
    /// 首领被击败并结算星辰核心掉落。
    Defeated {
        /// 本次应掉落的星辰核心数量。
        star_core_drops: u8,
    },
}
