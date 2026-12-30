//! 特色兵器协同状态机的冷却常量、槽位标识与受击结算类型。

use crate::tactical_totem::TotemOutcome;

/// 风弹默认冷却刻数（20 TPS）。
pub const WIND_CHARGE_COOLDOWN_TICKS: u32 = 10;
/// 重锤坠击默认冷却刻数（20 TPS）。
pub const MACE_SMASH_COOLDOWN_TICKS: u32 = 16;
/// 三叉戟投掷默认冷却刻数（20 TPS）。
pub const TRIDENT_THROW_COOLDOWN_TICKS: u32 = 12;
/// 冰球默认冷却刻数（20 TPS）。
pub const ICE_BALL_COOLDOWN_TICKS: u32 = 8;
/// 弩装填烟花弹默认冷却刻数（20 TPS）。
pub const CROSSBOW_FIREWORK_COOLDOWN_TICKS: u32 = 10;
/// 风弹升空后可衔接重锤坠击的窗口刻数（20 TPS）。
pub const WIND_LAUNCH_WINDOW_TICKS: u32 = 40;
/// 风弹升空链路额外折算的坠落高度（毫米，1 格）。
pub const WIND_MACE_SYNERGY_BONUS_MM: u64 = 1_000;
/// 目标处于冰球减速/霜冻状态时，长矛冲锋的协同增伤（千分比，25%）。
pub const ICE_SPEAR_SYNERGY_BONUS_PERMILLE: u16 = 250;

/// 特色兵器与战术道具槽位标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TacticalSlot {
    /// 重锤槽位。
    Mace,
    /// 风弹槽位。
    WindCharge,
    /// 三叉戟槽位。
    Trident,
    /// 长矛槽位。
    Spear,
    /// 冰球槽位。
    IceBall,
    /// 烟花弩槽位。
    FireworkCrossbow,
    /// 不死图腾槽位。
    Totem,
}

impl TacticalSlot {
    /// 全部七个特色兵器槽位的固定顺序数组。
    pub const ALL: [Self; 7] = [
        Self::Mace,
        Self::WindCharge,
        Self::Trident,
        Self::Spear,
        Self::IceBall,
        Self::FireworkCrossbow,
        Self::Totem,
    ];

    /// 返回槽位在冷却数组中的下标。
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// 各兵器独立的冷却表（单位：游戏刻）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TacticalCooldowns {
    remaining_ticks: [u32; 7],
}

impl TacticalCooldowns {
    /// 创建全部就绪的空冷却表。
    pub const fn new() -> Self {
        Self {
            remaining_ticks: [0; 7],
        }
    }
    /// 查询指定槽位的剩余冷却刻数。
    pub const fn remaining(&self, slot: TacticalSlot) -> u32 {
        self.remaining_ticks[slot.index()]
    }
    /// 判断指定槽位是否已冷却完毕。
    pub const fn is_ready(&self, slot: TacticalSlot) -> bool {
        self.remaining(slot) == 0
    }
    /// 设置指定槽位的剩余冷却刻数。
    pub fn set(&mut self, slot: TacticalSlot, ticks: u32) {
        self.remaining_ticks[slot.index()] = ticks;
    }
    /// 将所有槽位冷却统一推进 `ticks_delta` 刻。
    pub fn advance_ticks(&mut self, ticks_delta: u32) {
        for cd in &mut self.remaining_ticks {
            *cd = cd.saturating_sub(ticks_delta);
        }
    }
}

/// 一次受击结算输入（用于优先级判定）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncomingHit {
    /// 受击前的当前生命值。
    pub current_hp: u32,
    /// 本次即将承受的伤害值。
    pub incoming_damage: u32,
    /// 主手是否持有不死图腾。
    pub main_hand_has_totem: bool,
    /// 副手是否持有不死图腾。
    pub off_hand_has_totem: bool,
    /// 当前伤害来源是否允许触发图腾免死。
    pub allow_totem: bool,
    /// 本次坠伤是否已被重锤砸击免除。
    pub fall_negated_by_smash: bool,
}

/// 一次受击结算结果（按优先级互斥）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefenseOutcome {
    /// 本次坠伤已被重锤砸击完全抵消。
    NegatedBySmash,
    /// 致命伤被不死图腾挽救。
    SavedByTotem(TotemOutcome),
    /// 常规扣血结算结果。
    Damaged {
        /// 扣血后的剩余生命值。
        remaining_hp: u32,
        /// 是否致死。
        fatal: bool,
    },
}
