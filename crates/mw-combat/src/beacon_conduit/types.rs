//! 信标与潮涌核心的共享常量、颜色、增益组合与状态结果类型。

use serde::{Deserialize, Serialize};

/// 信标金字塔最大有效层数。
pub const BEACON_MAX_PYRAMID_LAYERS: u8 = 4;
/// 一层金字塔信标的基础覆盖半径（世界格）。
pub const BEACON_BASE_RANGE: u64 = 20;
/// 金字塔每增加一层额外提升的覆盖半径（世界格）。
pub const BEACON_RANGE_PER_LAYER: u64 = 10;
/// 信标常驻增益的基础持续刻数（20 TPS）。
pub const BEACON_BUFF_BASE_DURATION_TICKS: u32 = 180;
/// 金字塔每增加一层额外延长的增益持续刻数（20 TPS）。
pub const BEACON_BUFF_PER_LAYER_TICKS: u32 = 40;

/// 潮涌核心激活框所需的最小方块数。
pub const CONDUIT_MIN_FRAME_BLOCKS: u8 = 16;
/// 潮涌核心激活框允许计入的最大方块数。
pub const CONDUIT_MAX_FRAME_BLOCKS: u8 = 42;
/// 激活框每满 7 块增加的覆盖半径（世界格）。
pub const CONDUIT_RADIUS_STEP_PER_7_BLOCKS: u64 = 16;
/// 满级潮涌核心主动电击敌对生物的射程（世界格）。
pub const CONDUIT_ATTACK_RANGE: u64 = 8;
/// 满级潮涌核心单次主动电击伤害。
pub const CONDUIT_ATTACK_DAMAGE: u32 = 4;
/// 满级潮涌核心主动电击间隔（游戏刻）。
pub const CONDUIT_ATTACK_INTERVAL_TICKS: u32 = 40;

/// 纯整数 RGB 颜色（用于信标光柱混色）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    /// 红色分量（`0..=255`）。
    pub r: u8,
    /// 绿色分量（`0..=255`）。
    pub g: u8,
    /// 蓝色分量（`0..=255`）。
    pub b: u8,
}

impl RgbColor {
    /// 纯白色（无染色玻璃穿透时的默认光柱颜色）。
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    /// 由三通道分量构造 RGB 颜色。
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// 信标可选增益类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeaconPower {
    /// 移速提升（1 层解锁）。
    Speed,
    /// 挖掘急迫（1 层解锁）。
    Haste,
    /// 伤害抗性（2 层解锁）。
    Resistance,
    /// 跳跃提升（2 层解锁）。
    JumpBoost,
    /// 攻击强化（3 层解锁）。
    Strength,
    /// 生命再生（4 层副增益解锁）。
    Regeneration,
}

impl BeaconPower {
    /// 返回解锁该增益所需的最低金字塔层数。
    pub const fn required_layers(self) -> u8 {
        match self {
            Self::Speed | Self::Haste => 1,
            Self::Resistance | Self::JumpBoost => 2,
            Self::Strength => 3,
            Self::Regeneration => 4,
        }
    }

    /// 返回该增益是否可被选作主增益（再生仅作副增益）。
    pub const fn can_be_primary(self) -> bool {
        !matches!(self, Self::Regeneration)
    }
}

/// 玩家在信标面板选择的增益组合。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconSelection {
    /// 主增益类别。
    pub primary: BeaconPower,
    /// 可选副增益类别（仅满 4 层时生效）。
    pub secondary: Option<BeaconPower>,
}

/// 信标实际发放的单项增益描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconActiveBuff {
    /// 增益类别。
    pub power: BeaconPower,
    /// 增益等级（1 或 2）。
    pub level: u8,
    /// 单次刷新持续的游戏刻数。
    pub duration_ticks: u32,
}

/// 潮涌核心激活评估结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConduitStatus {
    /// 是否满足浸水与最少激活框条件而处于激活态。
    pub active: bool,
    /// 钳制后的有效激活框方块数（`0..=42`）。
    pub frame_blocks: u8,
    /// 当前增益覆盖球体半径（世界格）。
    pub radius: u64,
    /// 是否赋予水下呼吸效果。
    pub grants_water_breathing: bool,
    /// 是否赋予夜视效果。
    pub grants_night_vision: bool,
    /// 是否赋予急迫效果。
    pub grants_haste: bool,
    /// 是否达到满框并可主动电击敌对生物。
    pub can_attack_hostiles: bool,
    /// 主动电击射程（世界格）。
    pub attack_range: u64,
    /// 主动电击单次伤害。
    pub attack_damage: u32,
}
