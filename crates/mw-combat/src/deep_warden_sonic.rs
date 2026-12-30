//! 深暗盲守的震动事件、警告等级追踪与穿墙音爆计算（纯整数、确定性）。
//!
//! 所有世界坐标均使用 64 位 [`Coord`]；距离与平方和统一在 `i128` 内完成，
//! 先按轴截断再求平方，杜绝极值坐标下的溢出风险。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 警告等级上限（达到此等级唤醒深暗盲守破土而出）。
pub const DEEP_WARDEN_MAX_WARNING_LEVEL: u8 = 4;
/// 警告等级衰减默认间隔（游戏刻，默认 10 分钟 @ 20 TPS）。
pub const DEEP_WARDEN_WARNING_DECAY_TICKS: u64 = 12_000;
/// 音爆冲击波默认最大射程（世界格）。
pub const DEEP_WARDEN_SONIC_RANGE: u32 = 20;
/// 音爆冲击波默认伤害。
pub const DEEP_WARDEN_SONIC_DAMAGE: u32 = 10;
/// 音爆默认水平击退向量长度（万分比，25_000 = 2.5 格/击退基数）。
pub const DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS: u32 = 25_000;
/// 音爆默认垂直击退分量（万分比，5_000 = 0.5 格/击退基数）。
pub const DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS: u32 = 5_000;

/// 震动事件类型及其默认愤怒增量。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeepWardenVibrationKind {
    /// 脚步或轻度移动。
    Step,
    /// 方块放置、破坏或交互。
    BlockAction,
    /// 弹体落地或撞击。
    Projectile,
    /// 深暗尖啸器触发。
    ShriekTrigger,
}

impl DeepWardenVibrationKind {
    /// 该震动类型触发时增加的愤怒值。
    pub const fn anger_gain(self) -> u16 {
        match self {
            Self::Step => 15,
            Self::BlockAction => 25,
            Self::Projectile => 35,
            Self::ShriekTrigger => 40,
        }
    }
}

/// 宿主上报的单次震动事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VibrationEvent {
    /// 震动来源编号。
    pub source_id: u64,
    /// 震动发生的世界格坐标。
    pub pos: [Coord; 3],
    /// 震动类别。
    pub kind: DeepWardenVibrationKind,
    /// 若被隔音/阻尼材料遮挡，震动会被吸收而无法被盲守监听到。
    pub occluded: bool,
}

/// 警告等级追踪器（0..=4 级，纯游戏刻冷却衰减）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningTracker {
    /// 当前警告等级（`0..=4`）。
    pub level: u8,
    /// 当前级衰减剩余游戏刻。
    pub decay_remaining_ticks: u64,
    /// 每降一级所需的冷却游戏刻。
    pub decay_interval_ticks: u64,
}

impl Default for WarningTracker {
    fn default() -> Self {
        Self::new(DEEP_WARDEN_WARNING_DECAY_TICKS)
    }
}

impl WarningTracker {
    /// 创建初始警告等级为 0 的追踪器。
    pub const fn new(decay_interval_ticks: u64) -> Self {
        Self {
            level: 0,
            decay_remaining_ticks: 0,
            decay_interval_ticks: if decay_interval_ticks == 0 {
                1
            } else {
                decay_interval_ticks
            },
        }
    }

    /// 触发一次警告升级（最高 4 级），重置冷却衰减计时。
    /// 返回是否恰好达到召唤阈值（4 级）。
    pub fn record_shriek(&mut self) -> bool {
        self.level = self
            .level
            .saturating_add(1)
            .min(DEEP_WARDEN_MAX_WARNING_LEVEL);
        self.decay_remaining_ticks = self.decay_interval_ticks;
        self.level >= DEEP_WARDEN_MAX_WARNING_LEVEL
    }

    /// 按游戏刻推进警告衰减；每经过一个冷却周期降低 1 级。
    pub fn advance_ticks(&mut self, delta_ticks: u64) {
        if self.level == 0 || delta_ticks == 0 {
            return;
        }
        let mut remaining = delta_ticks;
        while self.level > 0 && remaining >= self.decay_remaining_ticks {
            remaining -= self.decay_remaining_ticks;
            self.level -= 1;
            self.decay_remaining_ticks = if self.level > 0 {
                self.decay_interval_ticks
            } else {
                0
            };
        }
        if self.level > 0 {
            self.decay_remaining_ticks -= remaining;
        }
    }
}

/// 穿墙音爆命中结果（忽略一切实体方块阻挡）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SonicBlastHit {
    /// 音爆发射起点坐标。
    pub origin: [Coord; 3],
    /// 音爆命中目标坐标。
    pub target: [Coord; 3],
    /// 起点到目标的平方距离。
    pub distance_sq: i128,
    /// 音爆造成的伤害。
    pub damage: u32,
    /// 万分比缩放后的击退向量 `[kx, ky, kz]`。
    pub knockback_bps: [i64; 3],
    /// 明确标记音爆穿墙无视方块阻挡。
    pub ignores_walls: bool,
}

/// 使用 `i128` 检查两处 64 位坐标是否位于球形半径 `radius` 内，返回距离平方。
pub fn spherical_distance_sq(a: [Coord; 3], b: [Coord; 3], radius: u32) -> Option<i128> {
    let r = i128::from(radius);
    let mut sum: i128 = 0;
    for (ca, cb) in a.into_iter().zip(b) {
        let d = i128::from(cb) - i128::from(ca);
        if d.abs() > r {
            return None;
        }
        sum += d * d;
    }
    (sum <= r * r).then_some(sum)
}

/// 纯整数平方根（用于无浮点依赖的确定性归一化）。
fn isqrt_u128(n: u128) -> u128 {
    if n <= 1 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// 计算穿墙音爆冲击波对目标的伤害与击退向量。
///
/// 不执行视线或方块遮挡检测：音爆可穿透墙体命中射程内目标。
pub fn compute_sonic_blast(
    origin: [Coord; 3],
    target: [Coord; 3],
    max_range: u32,
    base_damage: u32,
    horizontal_knockback_bps: u32,
    vertical_knockback_bps: u32,
) -> Option<SonicBlastHit> {
    let distance_sq = spherical_distance_sq(origin, target, max_range)?;
    let dx = i128::from(target[0]) - i128::from(origin[0]);
    let dy = i128::from(target[1]) - i128::from(origin[1]);
    let dz = i128::from(target[2]) - i128::from(origin[2]);
    let dist = isqrt_u128(distance_sq as u128) as i128;
    let knockback_bps = if dist == 0 {
        [0, i64::from(vertical_knockback_bps), 0]
    } else {
        let h = i128::from(horizontal_knockback_bps);
        let kx = ((dx * h) / dist) as i64;
        let kz = ((dz * h) / dist) as i64;
        let ky = ((dy * h) / dist) as i64 + i64::from(vertical_knockback_bps);
        [kx, ky, kz]
    };
    Some(SonicBlastHit {
        origin,
        target,
        distance_sq,
        damage: base_damage,
        knockback_bps,
        ignores_walls: true,
    })
}
