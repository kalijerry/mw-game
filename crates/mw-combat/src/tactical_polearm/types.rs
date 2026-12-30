//! 三叉戟与长矛冲锋突刺的共享常量、状态机枚举与输入输出结构体。

use mw_coord::Coord;

/// 三叉戟投掷所需的最小蓄力刻数。
pub const TRIDENT_MIN_CHARGE_TICKS: u32 = 10;
/// 三叉戟投掷基础伤害。
pub const TRIDENT_BASE_THROWN_DAMAGE: u32 = 8;
/// 三叉戟水下伤害保留比例（千分比，80%）。
pub const TRIDENT_WATER_ATTEN_PERMILLE: u16 = 800;
/// 穿刺词条每级对水生目标增加的伤害。
pub const TRIDENT_IMPALING_BONUS_PER_LEVEL: u32 = 2;
/// 忠诚词条每级每刻推进的返还进度（千分比）。
pub const TRIDENT_LOYALTY_STEP_PERMILLE_PER_LEVEL: u16 = 50;
/// 忠诚词条最大有效等级。
pub const TRIDENT_LOYALTY_MAX_LEVEL: u8 = 5;
/// 穿刺词条最大有效等级。
pub const TRIDENT_IMPALING_MAX_LEVEL: u8 = 5;
/// 千分比满分基准值。
pub const FULL_PERMILLE: u16 = 1_000;

/// 触发长矛冲锋突刺的最小移动速度（毫米每秒）。
pub const SPEAR_CHARGE_MIN_SPEED_MM_S: u64 = 4_000;
/// 长矛冲锋速度加成的封顶速度（毫米每秒）。
pub const SPEAR_CHARGE_MAX_SPEED_MM_S: u64 = 24_000;
/// 长矛冲锋突刺冷却刻数。
pub const SPEAR_CHARGE_COOLDOWN_TICKS: u32 = 16;
/// 长矛快速刺击消耗的耐久值。
pub const SPEAR_QUICK_DURABILITY_COST: u32 = 1;
/// 长矛冲锋突刺消耗的耐久值。
pub const SPEAR_CHARGE_DURABILITY_COST: u32 = 2;
/// 长矛冲锋基础击退强度。
pub const SPEAR_CHARGE_BASE_KNOCKBACK: u16 = 32;
/// 突进词条每级增加的伤害倍率（千分比）。
pub const SPEAR_LUNGE_BONUS_PERMILLE_PER_LEVEL: u16 = 150;
/// 突进词条每级增加的击退强度。
pub const SPEAR_LUNGE_KNOCKBACK_PER_LEVEL: u16 = 6;
/// 突进词条最大有效等级。
pub const SPEAR_LUNGE_MAX_LEVEL: u8 = 3;

/// 三叉戟投掷生命周期状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TridentState {
    /// 空闲待投掷。
    Idle,
    /// 正在蓄力。
    Charging {
        /// 已蓄力的游戏刻数。
        ticks: u32,
    },
    /// 投掷飞行中。
    InFlight {
        /// 是否处于水下飞行。
        underwater: bool,
        /// 已飞行的游戏刻数。
        elapsed_ticks: u32,
        /// 累计飞行距离（毫米）。
        distance_mm: u64,
    },
    /// 已插在方块或目标处。
    Landed {
        /// 嵌入位置坐标（毫米）。
        embedded_at_mm: [Coord; 3],
    },
    /// 正按忠诚词条返还持握者。
    Returning {
        /// 生效的忠诚等级。
        loyalty_level: u8,
        /// 当前返还进度（千分比 `0..=1000`）。
        progress_permille: u16,
    },
}

/// 三叉戟词条与基础伤害配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TridentThrowConfig {
    /// 投掷基础伤害。
    pub base_damage: u32,
    /// 忠诚词条等级。
    pub loyalty_level: u8,
    /// 穿刺词条等级。
    pub impaling_level: u8,
    /// 是否带有雷暴引雷词条。
    pub channeling: bool,
    /// 激流突进词条等级。
    pub riptide_level: u8,
}

impl Default for TridentThrowConfig {
    fn default() -> Self {
        Self {
            base_damage: TRIDENT_BASE_THROWN_DAMAGE,
            loyalty_level: 0,
            impaling_level: 0,
            channeling: false,
            riptide_level: 0,
        }
    }
}

/// 三叉戟投掷命中的输入上下文（不含世界读取，由宿主提供）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TridentImpactInput {
    /// 三叉戟配置与词条等级。
    pub config: TridentThrowConfig,
    /// 投掷前蓄力刻数。
    pub charge_ticks: u32,
    /// 是否在水中投掷或飞行。
    pub in_water: bool,
    /// 目标是否为水生生物。
    pub target_aquatic: bool,
    /// 当前是否为雷暴天气。
    pub is_thunderstorm: bool,
    /// 目标上方是否露天无遮挡。
    pub target_open_sky: bool,
}

/// 三叉戟投掷命中的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TridentImpactOutcome {
    /// 最终命中伤害。
    pub damage: u32,
    /// 是否应用了水下衰减。
    pub underwater_attenuated: bool,
    /// 是否触发引雷。
    pub triggers_lightning: bool,
    /// 忠诚返还所需的总游戏刻数（0 表示不返还）。
    pub loyalty_return_ticks: u32,
}

/// 长矛冲锋突刺输入参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpearChargeInput {
    /// 武器基础伤害。
    pub base_damage: u32,
    /// 出手时的移动速度（毫米每秒）。
    pub speed_mm_s: u64,
    /// 当前剩余冲锋冷却刻数。
    pub cooldown_remaining_ticks: u32,
    /// 突进词条等级。
    pub lunge_level: u8,
    /// 是否命中目标。
    pub hit_target: bool,
}

/// 长矛冲锋突刺结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpearChargeOutcome {
    /// 是否判定为冲锋突刺。
    pub charged: bool,
    /// 出手时是否仍处于冷却中。
    pub on_cooldown: bool,
    /// 结算伤害。
    pub damage: u32,
    /// 结算击退强度。
    pub knockback_force: u16,
    /// 消耗的耐久值。
    pub durability_cost: u32,
    /// 出手后剩余的冷却刻数。
    pub next_cooldown_ticks: u32,
}
