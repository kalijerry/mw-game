//! 深暗盲守首领确定性状态机（纯整数、无墙钟、无线程）。
//!
//! 覆盖：震动监听、警告等级 0..=4 冷却衰减、按目标愤怒值累积（0..=150，>=80 狂怒追击）、
//! 嗅探/调查与闲置钻地、黑暗压迫光环半径判断以及蓄力穿墙音爆冲击波释放。

use std::collections::BTreeMap;

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

pub use crate::deep_warden_sonic::{
    compute_sonic_blast, spherical_distance_sq, DeepWardenVibrationKind, SonicBlastHit,
    VibrationEvent, WarningTracker, DEEP_WARDEN_MAX_WARNING_LEVEL, DEEP_WARDEN_SONIC_DAMAGE,
    DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS, DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS, DEEP_WARDEN_SONIC_RANGE,
    DEEP_WARDEN_WARNING_DECAY_TICKS,
};

/// 深暗盲守默认最大生命值。
pub const DEEP_WARDEN_MAX_HEALTH: u32 = 500;
/// 震动监听默认半径（世界格）。
pub const DEEP_WARDEN_LISTEN_RADIUS: u32 = 16;
/// 嗅探默认半径（世界格）。
pub const DEEP_WARDEN_SNIFF_RADIUS: u32 = 24;
/// 嗅探触发一次的默认愤怒增量。
pub const DEEP_WARDEN_SNIFF_ANGER: u16 = 35;
/// 愤怒值上限。
pub const DEEP_WARDEN_MAX_ANGER: u16 = 150;
/// 进入狂怒追击状态的愤怒值阈值。
pub const DEEP_WARDEN_ENRAGED_THRESHOLD: u16 = 80;
/// 愤怒值每下降 1 点所需的游戏刻数（默认 1 秒 @ 20 TPS）。
pub const DEEP_WARDEN_ANGER_DECAY_INTERVAL_TICKS: u64 = 20;
/// 直接受击时对攻击者增加的愤怒值。
pub const DEEP_WARDEN_HURT_ANGER: u16 = 100;
/// 破土而出动画默认持续刻数。
pub const DEEP_WARDEN_EMERGE_TICKS: u32 = 134;
/// 钻地消失默认持续刻数。
pub const DEEP_WARDEN_BURROW_TICKS: u32 = 100;
/// 无目标时保持调查状态的最大闲置刻数（之后开始钻地）。
pub const DEEP_WARDEN_IDLE_BURROW_TICKS: u32 = 1_200;
/// 音爆蓄力默认刻数。
pub const DEEP_WARDEN_SONIC_CHARGE_TICKS: u32 = 34;
/// 音爆释放后的默认冷却刻数。
pub const DEEP_WARDEN_SONIC_COOLDOWN_TICKS: u32 = 100;
/// 黑暗压迫光环半径（世界格）。
pub const DEEP_WARDEN_DARKNESS_RADIUS: u32 = 20;

/// 深暗盲守状态机阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeepWardenPhase {
    /// 蛰伏地底，等待尖啸警告达到阈值唤醒。
    Dormant,
    /// 正在破土而出。
    Emerging {
        /// 破土剩余游戏刻。
        remaining_ticks: u32,
    },
    /// 向最后已知震动位置调查，闲置超时后钻地返回蛰伏。
    Investigating {
        /// 当前调查目标坐标。
        target_pos: [Coord; 3],
        /// 距开始钻地的剩余闲置刻数。
        idle_remaining_ticks: u32,
    },
    /// 狂怒追击指定目标。
    Chasing {
        /// 当前追击目标编号。
        target_id: u64,
    },
    /// 正在蓄力释放穿墙音爆。
    SonicCharging {
        /// 音爆锁定目标编号。
        target_id: u64,
        /// 蓄力剩余游戏刻。
        charge_remaining_ticks: u32,
    },
    /// 正在钻地退场。
    Burrowing {
        /// 钻地剩余游戏刻。
        remaining_ticks: u32,
    },
    /// 已被击败。
    Defeated,
}

/// 推进状态机或接收外部输入后上报给宿主的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeepWardenEvent {
    /// 开始破土而出。
    StartedEmerging,
    /// 完成破土并进入活动状态。
    FinishedEmerging,
    /// 锁定新目标并进入追击阶段。
    EnteredChasing {
        /// 目标编号。
        target_id: u64,
    },
    /// 开始对目标蓄力音爆。
    StartedSonicCharge {
        /// 目标编号。
        target_id: u64,
    },
    /// 释放了一次穿墙音爆冲击波。
    SonicBlastFired(SonicBlastHit),
    /// 闲置超时开始钻地退场。
    StartedBurrowing,
    /// 完成钻地并返回蛰伏状态。
    ReturnedDormant,
    /// 生命归零被击败。
    Defeated,
}

/// 深暗盲守确定性运行时状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeepWardenState {
    /// 当前世界格坐标。
    pub pos: [Coord; 3],
    /// 当前生命值。
    pub health: u32,
    /// 最大生命值。
    pub max_health: u32,
    /// 当前状态机阶段。
    pub phase: DeepWardenPhase,
    /// 尖啸警告等级与衰减计时器。
    pub warning: WarningTracker,
    /// 各目标当前积累的愤怒值（`0..=150`）。
    pub anger_by_target: BTreeMap<u64, u16>,
    /// 愤怒自然衰减累计刻数余数。
    pub anger_decay_accum_ticks: u64,
    /// 音爆剩余冷却刻数。
    pub sonic_cooldown_ticks: u32,
    /// 累计推进游戏刻数。
    pub elapsed_ticks: u64,
    /// 最近一次已知的目标位置（用于蓄力/音爆释放计算）。
    pub last_known_positions: BTreeMap<u64, [Coord; 3]>,
}

impl DeepWardenState {
    /// 创建处于蛰伏状态的深暗盲守实例。
    pub fn new(pos: [Coord; 3]) -> Self {
        Self {
            pos,
            health: DEEP_WARDEN_MAX_HEALTH,
            max_health: DEEP_WARDEN_MAX_HEALTH,
            phase: DeepWardenPhase::Dormant,
            warning: WarningTracker::default(),
            anger_by_target: BTreeMap::new(),
            anger_decay_accum_ticks: 0,
            sonic_cooldown_ticks: 0,
            elapsed_ticks: 0,
            last_known_positions: BTreeMap::new(),
        }
    }

    /// 是否已被击败。
    pub const fn is_defeated(&self) -> bool {
        matches!(self.phase, DeepWardenPhase::Defeated)
    }

    pub(crate) const fn is_active(&self) -> bool {
        !matches!(
            self.phase,
            DeepWardenPhase::Dormant
                | DeepWardenPhase::Burrowing { .. }
                | DeepWardenPhase::Defeated
        )
    }

    /// 检查给定 64 位坐标是否处于黑暗压迫光环半径内（仅活跃期生效）。
    pub fn is_in_darkness_aura(&self, target_pos: [Coord; 3]) -> bool {
        self.is_active()
            && spherical_distance_sq(self.pos, target_pos, DEEP_WARDEN_DARKNESS_RADIUS).is_some()
    }

    /// 查询某目标当前的愤怒值（0..=150）。
    pub fn anger_for(&self, target_id: u64) -> u16 {
        self.anger_by_target.get(&target_id).copied().unwrap_or(0)
    }

    /// 返回愤怒值最高的目标（平手时选 `target_id` 较小者，保证确定性）。
    pub fn primary_enraged_target(&self) -> Option<(u64, u16)> {
        let mut best: Option<(u64, u16)> = None;
        for (&id, &anger) in &self.anger_by_target {
            if anger < DEEP_WARDEN_ENRAGED_THRESHOLD {
                continue;
            }
            if best.is_none_or(|(_, best_anger)| anger > best_anger) {
                best = Some((id, anger));
            }
        }
        best
    }

    pub(crate) fn add_anger(&mut self, target_id: u64, amount: u16, pos: [Coord; 3]) {
        if amount == 0 || self.is_defeated() {
            return;
        }
        let entry = self.anger_by_target.entry(target_id).or_insert(0);
        *entry = entry.saturating_add(amount).min(DEEP_WARDEN_MAX_ANGER);
        self.last_known_positions.insert(target_id, pos);
    }

    /// 施加伤害；生命归零时进入 `Defeated`，否则增加攻击者愤怒值。
    pub fn apply_damage(
        &mut self,
        amount: u32,
        attacker: Option<(u64, [Coord; 3])>,
    ) -> Vec<DeepWardenEvent> {
        let mut out = Vec::new();
        if amount == 0 || self.is_defeated() {
            return out;
        }
        self.health = self.health.saturating_sub(amount);
        if self.health == 0 {
            self.phase = DeepWardenPhase::Defeated;
            out.push(DeepWardenEvent::Defeated);
            return out;
        }
        if let Some((id, pos)) = attacker {
            self.add_anger(id, DEEP_WARDEN_HURT_ANGER, pos);
            if self.is_active() {
                self.sync_target_phase(pos, &mut out);
            }
        }
        out
    }

    /// 主动发起穿墙音爆蓄力（需处于狂怒追击且冷却归零、目标在音爆射程内）。
    pub fn try_start_sonic_charge(&mut self, target_pos: [Coord; 3]) -> Option<DeepWardenEvent> {
        let DeepWardenPhase::Chasing { target_id } = self.phase else {
            return None;
        };
        if self.sonic_cooldown_ticks > 0
            || spherical_distance_sq(self.pos, target_pos, DEEP_WARDEN_SONIC_RANGE).is_none()
        {
            return None;
        }
        self.last_known_positions.insert(target_id, target_pos);
        self.phase = DeepWardenPhase::SonicCharging {
            target_id,
            charge_remaining_ticks: DEEP_WARDEN_SONIC_CHARGE_TICKS,
        };
        Some(DeepWardenEvent::StartedSonicCharge { target_id })
    }

    pub(crate) fn sync_target_phase(
        &mut self,
        fallback_pos: [Coord; 3],
        out: &mut Vec<DeepWardenEvent>,
    ) {
        if matches!(
            self.phase,
            DeepWardenPhase::Emerging { .. } | DeepWardenPhase::SonicCharging { .. }
        ) {
            return;
        }
        if let Some((target_id, _)) = self.primary_enraged_target() {
            let changed = !matches!(
                self.phase,
                DeepWardenPhase::Chasing { target_id: cur } if cur == target_id
            );
            self.phase = DeepWardenPhase::Chasing { target_id };
            if changed {
                out.push(DeepWardenEvent::EnteredChasing { target_id });
            }
        } else {
            self.phase = DeepWardenPhase::Investigating {
                target_pos: fallback_pos,
                idle_remaining_ticks: DEEP_WARDEN_IDLE_BURROW_TICKS,
            };
        }
    }
}
