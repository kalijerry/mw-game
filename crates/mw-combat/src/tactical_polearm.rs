//! 三叉戟投掷状态机与长矛冲锋突刺规则（纯整数、确定性，单机与独立服务端共用）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]（毫米）；不读取墙钟、不自建线程。

use mw_coord::Coord;

use crate::knockback::blast_impulse;

// 三叉戟常量：蓄力刻数门槛、基础伤害、水下衰减(‰)、穿刺每级增伤、忠诚推进与上限。
pub const TRIDENT_MIN_CHARGE_TICKS: u32 = 10;
pub const TRIDENT_BASE_THROWN_DAMAGE: u32 = 8;
pub const TRIDENT_WATER_ATTEN_PERMILLE: u16 = 800;
pub const TRIDENT_IMPALING_BONUS_PER_LEVEL: u32 = 2;
pub const TRIDENT_LOYALTY_STEP_PERMILLE_PER_LEVEL: u16 = 50;
pub const TRIDENT_LOYALTY_MAX_LEVEL: u8 = 5;
pub const TRIDENT_IMPALING_MAX_LEVEL: u8 = 5;
pub const FULL_PERMILLE: u16 = 1_000;

// 长矛冲锋常量：速度阈值与封顶(mm/s)、冷却刻数、耐久消耗、击退强度与突进词条上限。
pub const SPEAR_CHARGE_MIN_SPEED_MM_S: u64 = 4_000;
pub const SPEAR_CHARGE_MAX_SPEED_MM_S: u64 = 24_000;
pub const SPEAR_CHARGE_COOLDOWN_TICKS: u32 = 16;
pub const SPEAR_QUICK_DURABILITY_COST: u32 = 1;
pub const SPEAR_CHARGE_DURABILITY_COST: u32 = 2;
pub const SPEAR_CHARGE_BASE_KNOCKBACK: u16 = 32;
pub const SPEAR_LUNGE_BONUS_PERMILLE_PER_LEVEL: u16 = 150;
pub const SPEAR_LUNGE_KNOCKBACK_PER_LEVEL: u16 = 6;
pub const SPEAR_LUNGE_MAX_LEVEL: u8 = 3;

/// 三叉戟投掷生命周期状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TridentState {
    Idle,
    Charging {
        ticks: u32,
    },
    InFlight {
        underwater: bool,
        elapsed_ticks: u32,
        distance_mm: u64,
    },
    Landed {
        embedded_at_mm: [Coord; 3],
    },
    Returning {
        loyalty_level: u8,
        progress_permille: u16,
    },
}

/// 三叉戟词条与基础伤害配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TridentThrowConfig {
    pub base_damage: u32,
    pub loyalty_level: u8,
    pub impaling_level: u8,
    pub channeling: bool,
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
    pub config: TridentThrowConfig,
    pub charge_ticks: u32,
    pub in_water: bool,
    pub target_aquatic: bool,
    pub is_thunderstorm: bool,
    pub target_open_sky: bool,
}

/// 三叉戟投掷命中的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TridentImpactOutcome {
    pub damage: u32,
    pub underwater_attenuated: bool,
    pub triggers_lightning: bool,
    pub loyalty_return_ticks: u32,
}

/// 判定三叉戟当前蓄力刻数是否达到投掷门槛。
pub fn trident_can_release(charge_ticks: u32) -> bool {
    charge_ticks >= TRIDENT_MIN_CHARGE_TICKS
}

/// 按当前状态与蓄力推进三叉戟蓄力阶段。
pub fn trident_step_charge(state: TridentState, ticks_delta: u32) -> TridentState {
    match state {
        TridentState::Idle => TridentState::Charging { ticks: ticks_delta },
        TridentState::Charging { ticks } => TridentState::Charging {
            ticks: ticks.saturating_add(ticks_delta),
        },
        other => other,
    }
}

/// 从蓄力状态释放三叉戟进入飞行状态；未达蓄力门槛时返回 `None`。
pub fn trident_release(state: TridentState, in_water: bool) -> Option<TridentState> {
    let TridentState::Charging { ticks } = state else {
        return None;
    };
    trident_can_release(ticks).then_some(TridentState::InFlight {
        underwater: in_water,
        elapsed_ticks: 0,
        distance_mm: 0,
    })
}

/// 计算忠诚词条每刻返还进度（千分比；0 级返回 0）。
pub fn trident_loyalty_step_permille(loyalty_level: u8) -> u16 {
    u16::from(loyalty_level.min(TRIDENT_LOYALTY_MAX_LEVEL))
        .saturating_mul(TRIDENT_LOYALTY_STEP_PERMILLE_PER_LEVEL)
}

/// 计算从落点开始返还持握者所需的总游戏刻数（0 级返回 0）。
pub fn trident_loyalty_return_ticks(loyalty_level: u8) -> u32 {
    let step = u32::from(trident_loyalty_step_permille(loyalty_level));
    if step == 0 {
        0
    } else {
        u32::from(FULL_PERMILLE).div_ceil(step)
    }
}

/// 推进忠诚返还状态机；达到 1000‰ 时回到 `TridentState::Idle`。
pub fn trident_advance_return(state: TridentState, loyalty_level: u8) -> TridentState {
    let step = trident_loyalty_step_permille(loyalty_level);
    if step == 0 {
        return state;
    }
    let next = match state {
        TridentState::Landed { .. } | TridentState::InFlight { .. } => step,
        TridentState::Returning {
            progress_permille, ..
        } => progress_permille.saturating_add(step),
        other => return other,
    };
    if next >= FULL_PERMILLE {
        TridentState::Idle
    } else {
        TridentState::Returning {
            loyalty_level: loyalty_level.min(TRIDENT_LOYALTY_MAX_LEVEL),
            progress_permille: next,
        }
    }
}

/// 判定三叉戟命中时是否触发雷暴引雷。
pub fn trident_triggers_lightning(
    channeling: bool,
    is_thunderstorm: bool,
    target_open_sky: bool,
) -> bool {
    channeling && is_thunderstorm && target_open_sky
}

/// 判定激流突进当前环境是否允许触发。
pub fn trident_riptide_allowed(riptide_level: u8, in_water: bool, is_raining: bool) -> bool {
    riptide_level > 0 && (in_water || is_raining)
}

/// 计算三叉戟单次投掷命中伤害（含水下衰减与穿刺水生增伤）。
pub fn trident_damage(input: TridentImpactInput) -> u32 {
    let impaling = u32::from(input.config.impaling_level.min(TRIDENT_IMPALING_MAX_LEVEL));
    let bonus = if input.target_aquatic {
        impaling.saturating_mul(TRIDENT_IMPALING_BONUS_PER_LEVEL)
    } else {
        0
    };
    let raw = u64::from(input.config.base_damage.saturating_add(bonus));
    if input.in_water {
        (raw * u64::from(TRIDENT_WATER_ATTEN_PERMILLE) / u64::from(FULL_PERMILLE)) as u32
    } else {
        raw.min(u64::from(u32::MAX)) as u32
    }
}

/// 结算三叉戟投掷命中；未达蓄力门槛返回 `None`。
pub fn resolve_trident_impact(input: TridentImpactInput) -> Option<TridentImpactOutcome> {
    trident_can_release(input.charge_ticks).then(|| TridentImpactOutcome {
        damage: trident_damage(input),
        underwater_attenuated: input.in_water,
        triggers_lightning: trident_triggers_lightning(
            input.config.channeling,
            input.is_thunderstorm,
            input.target_open_sky,
        ),
        loyalty_return_ticks: trident_loyalty_return_ticks(input.config.loyalty_level),
    })
}

/// 长矛冲锋突刺输入参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpearChargeInput {
    pub base_damage: u32,
    pub speed_mm_s: u64,
    pub cooldown_remaining_ticks: u32,
    pub lunge_level: u8,
    pub hit_target: bool,
}

/// 长矛冲锋突刺结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpearChargeOutcome {
    pub charged: bool,
    pub on_cooldown: bool,
    pub damage: u32,
    pub knockback_force: u16,
    pub durability_cost: u32,
    pub next_cooldown_ticks: u32,
}

/// 根据移动速度计算长矛冲锋伤害倍率（千分比；低于阈值固定 1000‰）。
pub fn spear_charge_speed_multiplier_permille(speed_mm_s: u64) -> u16 {
    if speed_mm_s < SPEAR_CHARGE_MIN_SPEED_MM_S {
        return FULL_PERMILLE;
    }
    let delta = speed_mm_s.min(SPEAR_CHARGE_MAX_SPEED_MM_S) - SPEAR_CHARGE_MIN_SPEED_MM_S;
    let span = SPEAR_CHARGE_MAX_SPEED_MM_S - SPEAR_CHARGE_MIN_SPEED_MM_S;
    FULL_PERMILLE.saturating_add((delta * u64::from(FULL_PERMILLE) / span) as u16)
}

/// 结算一次长矛出手（快刺或冲锋突刺）。
pub fn resolve_spear_charge(input: SpearChargeInput) -> SpearChargeOutcome {
    let on_cooldown = input.cooldown_remaining_ticks > 0;
    let can_charge = !on_cooldown && input.speed_mm_s >= SPEAR_CHARGE_MIN_SPEED_MM_S;
    let next_cd = if can_charge {
        SPEAR_CHARGE_COOLDOWN_TICKS
    } else {
        input.cooldown_remaining_ticks
    };
    if !input.hit_target {
        return SpearChargeOutcome {
            charged: can_charge,
            on_cooldown,
            damage: 0,
            knockback_force: 0,
            durability_cost: 0,
            next_cooldown_ticks: next_cd,
        };
    }
    if !can_charge {
        return SpearChargeOutcome {
            charged: false,
            on_cooldown,
            damage: input.base_damage,
            knockback_force: 0,
            durability_cost: SPEAR_QUICK_DURABILITY_COST,
            next_cooldown_ticks: input.cooldown_remaining_ticks,
        };
    }
    let lunge = input.lunge_level.min(SPEAR_LUNGE_MAX_LEVEL);
    let mult = spear_charge_speed_multiplier_permille(input.speed_mm_s)
        .saturating_add(u16::from(lunge).saturating_mul(SPEAR_LUNGE_BONUS_PERMILLE_PER_LEVEL));
    let damage = (u64::from(input.base_damage) * u64::from(mult) / u64::from(FULL_PERMILLE))
        .min(u64::from(u32::MAX)) as u32;
    let knockback_force = SPEAR_CHARGE_BASE_KNOCKBACK
        .saturating_add(u16::from(lunge).saturating_mul(SPEAR_LUNGE_KNOCKBACK_PER_LEVEL));
    SpearChargeOutcome {
        charged: true,
        on_cooldown: false,
        damage,
        knockback_force,
        durability_cost: SPEAR_CHARGE_DURABILITY_COST,
        next_cooldown_ticks: SPEAR_CHARGE_COOLDOWN_TICKS,
    }
}

/// 计算长矛冲锋命中后的击退向量（毫米每秒），坐标使用 64 位 [`Coord`]。
pub fn spear_charge_knockback(
    attacker_mm: [Coord; 3],
    target_mm: [Coord; 3],
    force: u16,
    resistance_permille: u16,
) -> [i32; 3] {
    if force == 0 {
        return [0, 0, 0];
    }
    let delta = [0, 1, 2].map(|i| i128::from(target_mm[i]) - i128::from(attacker_mm[i]));
    let max_comp = delta.iter().map(|d| d.unsigned_abs()).max().unwrap_or(0);
    let push = if max_comp == 0 {
        [0, 1_000, 0]
    } else {
        delta.map(|d| (d * 1_000 / max_comp as i128) as i32)
    };
    blast_impulse(push, force, resistance_permille)
}
