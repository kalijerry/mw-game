//! 冰球弹射物与弩装填烟花弹规则（确定性、带非有限值与边界防护）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]（毫米）；距离计算使用 `abs_diff` 与 `u128` 平方，
//! 避免远坐标跨界溢出；浮点输入统一做 `is_finite` 与区间钳制。

use mw_coord::Coord;

/// 冰球基础命中伤害。
pub const ICE_BALL_BASE_DAMAGE: u32 = 2;
/// 冰球命中施加霜冻状态的持续刻数（20TPS 下 4 秒）。
pub const ICE_BALL_FREEZE_TICKS: u32 = 80;
/// 冰球命中施加减速状态的持续刻数（20TPS 下 6 秒）。
pub const ICE_BALL_SLOW_TICKS: u32 = 120;
/// 冰球默认冰面生成半径（毫米，2 格）。
pub const ICE_BALL_FREEZE_RADIUS_MM: u64 = 2_000;
/// 冰球冰面生成半径上限（毫米，8 格）。
pub const ICE_BALL_MAX_RADIUS_MM: u64 = 8_000;
/// 冰球威力缩放系数上限。
pub const ICE_BALL_MAX_POWER_SCALE: f32 = 4.0;

/// 弩装填烟花弹所需最小蓄力刻数（20TPS 下 1.25 秒）。
pub const CROSSBOW_FIREWORK_MIN_CHARGE_TICKS: u32 = 25;
/// 烟花弹基础爆炸半径（毫米，3 格）。
pub const CROSSBOW_FIREWORK_BASE_RADIUS_MM: u64 = 3_000;
/// 每颗烟花星体增加的爆炸半径（毫米，0.5 格）。
pub const CROSSBOW_FIREWORK_RADIUS_PER_STAR_MM: u64 = 500;
/// 烟花弹基础爆炸伤害。
pub const CROSSBOW_FIREWORK_BASE_DAMAGE: u32 = 5;
/// 每颗烟花星体增加的爆炸伤害。
pub const CROSSBOW_FIREWORK_STAR_DAMAGE: u32 = 2;
/// 烟花星体数量上限。
pub const CROSSBOW_FIREWORK_MAX_STARS: u8 = 7;
/// 烟花弹穿透等级上限。
pub const CROSSBOW_FIREWORK_MAX_PIERCE: u8 = 4;
/// 多重射击默认散射角（毫弧度，约 10°）。
pub const CROSSBOW_FIREWORK_MULTISHOT_SPREAD_MRAD: i32 = 175;
/// 多重射击散射角上限（毫弧度，约 28.6°）。
pub const CROSSBOW_FIREWORK_MAX_SPREAD_MRAD: i32 = 500;

/// 冰球命中结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IceBallImpactOutcome {
    /// 命中造成的伤害。
    pub damage: u32,
    /// 施加霜冻状态的持续刻数。
    pub freeze_ticks: u32,
    /// 施加减速状态的持续刻数。
    pub slow_ticks: u32,
    /// 生成冰面的半径（毫米）。
    pub ice_patch_radius_mm: u64,
    /// 是否扑灭目标身上的火焰。
    pub extinguish_fire: bool,
}

/// 冰球水体冻结区域描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IceBallWaterFreeze {
    /// 是否触发水面冻结。
    pub should_freeze: bool,
    /// 冻结区域中心坐标（毫米）。
    pub center_mm: [Coord; 3],
    /// 钳制后的冻结半径（毫米）。
    pub radius_mm: u64,
}

/// 结算冰球命中效果；`power_scale` 为非有限值或 `<= 0` 时返回 `None`。
pub fn resolve_ice_ball_impact(
    hit_target: bool,
    target_on_fire: bool,
    power_scale: f32,
) -> Option<IceBallImpactOutcome> {
    if !power_scale.is_finite() || power_scale <= 0.0 {
        return None;
    }
    let scale = power_scale.min(ICE_BALL_MAX_POWER_SCALE);
    let damage = if hit_target {
        ((ICE_BALL_BASE_DAMAGE as f32) * scale).round() as u32
    } else {
        0
    };
    let freeze_ticks = if hit_target {
        ((ICE_BALL_FREEZE_TICKS as f32) * scale).round() as u32
    } else {
        0
    };
    let slow_ticks = if hit_target {
        ((ICE_BALL_SLOW_TICKS as f32) * scale).round() as u32
    } else {
        0
    };
    let raw_radius = ((ICE_BALL_FREEZE_RADIUS_MM as f32) * scale).round() as u64;
    let ice_patch_radius_mm = raw_radius.min(ICE_BALL_MAX_RADIUS_MM);
    Some(IceBallImpactOutcome {
        damage,
        freeze_ticks,
        slow_ticks,
        ice_patch_radius_mm,
        extinguish_fire: target_on_fire,
    })
}

/// 校验某个 64 位 [`Coord`] 位置是否位于冰球冻结半径内且属于水体。
pub fn ice_ball_water_freeze_check(
    center_mm: [Coord; 3],
    target_mm: [Coord; 3],
    is_water: bool,
    radius_mm: u64,
) -> bool {
    if !is_water || radius_mm == 0 {
        return false;
    }
    let r = radius_mm.min(ICE_BALL_MAX_RADIUS_MM);
    let mut dist_sq: u128 = 0;
    for i in 0..3 {
        let abs = u128::from(target_mm[i].abs_diff(center_mm[i]));
        if abs > u128::from(r) {
            return false;
        }
        dist_sq = dist_sq.saturating_add(abs.saturating_mul(abs));
    }
    dist_sq <= u128::from(r).saturating_mul(u128::from(r))
}

/// 生成冰球水体冻结区域摘要（自动钳制半径上限）。
pub fn ice_ball_freeze_zone(
    center_mm: [Coord; 3],
    hit_water: bool,
    radius_mm: u64,
) -> IceBallWaterFreeze {
    let clamped = radius_mm.min(ICE_BALL_MAX_RADIUS_MM);
    IceBallWaterFreeze {
        should_freeze: hit_water && clamped > 0,
        center_mm,
        radius_mm: if hit_water { clamped } else { 0 },
    }
}

/// 弩装填烟花弹的蓄力状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossbowChargeState {
    /// 未装填。
    Unloaded,
    /// 正在蓄力上弦。
    Charging {
        /// 已蓄力的游戏刻数。
        ticks: u32,
    },
    /// 已装填烟花弹。
    LoadedFirework {
        /// 烟花星体数量。
        star_count: u8,
        /// 穿透词条等级。
        pierce_level: u8,
        /// 是否启用多重射击。
        multishot: bool,
    },
}

/// 烟花弹爆炸与穿透结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireworkBlastOutcome {
    /// 爆炸半径（毫米）。
    pub radius_mm: u64,
    /// 目标处经距离衰减后的爆炸伤害。
    pub damage: u32,
    /// 钳制后的烟花星体数量。
    pub star_count: u8,
    /// 命中后剩余的穿透次数。
    pub remaining_pierce: u8,
}

/// 推进弩装填烟花弹的蓄力状态；仅当副手持有烟花且达到最小蓄力刻数时完成装填。
pub fn advance_crossbow_charge(
    state: CrossbowChargeState,
    ticks_delta: u32,
    has_firework_offhand: bool,
    star_count: u8,
    pierce_level: u8,
    multishot: bool,
) -> CrossbowChargeState {
    if !has_firework_offhand {
        return match state {
            CrossbowChargeState::LoadedFirework { .. } => state,
            _ => CrossbowChargeState::Unloaded,
        };
    }
    let next_ticks = match state {
        CrossbowChargeState::Unloaded => ticks_delta,
        CrossbowChargeState::Charging { ticks } => ticks.saturating_add(ticks_delta),
        loaded @ CrossbowChargeState::LoadedFirework { .. } => return loaded,
    };
    if next_ticks >= CROSSBOW_FIREWORK_MIN_CHARGE_TICKS {
        CrossbowChargeState::LoadedFirework {
            star_count: star_count.min(CROSSBOW_FIREWORK_MAX_STARS),
            pierce_level: pierce_level.min(CROSSBOW_FIREWORK_MAX_PIERCE),
            multishot,
        }
    } else {
        CrossbowChargeState::Charging { ticks: next_ticks }
    }
}

/// 按烟花星体数量计算爆炸半径（毫米）。
pub fn firework_blast_radius_mm(star_count: u8) -> u64 {
    let stars = u64::from(star_count.min(CROSSBOW_FIREWORK_MAX_STARS));
    CROSSBOW_FIREWORK_BASE_RADIUS_MM.saturating_add(stars * CROSSBOW_FIREWORK_RADIUS_PER_STAR_MM)
}

/// 计算烟花弹满额中心伤害。
pub fn firework_center_damage(star_count: u8) -> u32 {
    let stars = u32::from(star_count.min(CROSSBOW_FIREWORK_MAX_STARS));
    CROSSBOW_FIREWORK_BASE_DAMAGE
        .saturating_add(stars.saturating_mul(CROSSBOW_FIREWORK_STAR_DAMAGE))
}

/// 基于 64 位 [`Coord`] 计算烟花弹在目标处的距离衰减爆炸伤害。
pub fn firework_blast_damage(center_mm: [Coord; 3], target_mm: [Coord; 3], star_count: u8) -> u32 {
    let radius_mm = firework_blast_radius_mm(star_count);
    let mut dist_sq: u128 = 0;
    for i in 0..3 {
        let abs = u128::from(target_mm[i].abs_diff(center_mm[i]));
        if abs > u128::from(radius_mm) {
            return 0;
        }
        dist_sq = dist_sq.saturating_add(abs.saturating_mul(abs));
    }
    let r_sq = u128::from(radius_mm).saturating_mul(u128::from(radius_mm));
    if dist_sq > r_sq {
        return 0;
    }
    let dist_mm = dist_sq.isqrt() as u64;
    let atten_permille = (radius_mm - dist_mm) * 1_000 / radius_mm;
    let center = u64::from(firework_center_damage(star_count));
    (center * atten_permille / 1_000) as u32
}

/// 基于浮点距离（米）计算烟花弹伤害，非有限值或负距离返回 `None`。
pub fn firework_blast_damage_at_distance(distance_m: f32, star_count: u8) -> Option<u32> {
    if !distance_m.is_finite() || distance_m < 0.0 {
        return None;
    }
    let radius_m = (firework_blast_radius_mm(star_count) as f32) / 1_000.0;
    if distance_m >= radius_m {
        return Some(0);
    }
    let ratio = (radius_m - distance_m) / radius_m;
    let damage = ((firework_center_damage(star_count) as f32) * ratio).floor() as u32;
    Some(damage)
}

/// 计算弩多重射击的确定性偏航散射角（毫弧度）。
pub fn crossbow_multishot_angles_mrad(multishot: bool, spread_mrad: i32) -> [Option<i32>; 3] {
    if !multishot {
        return [Some(0), None, None];
    }
    let s = spread_mrad.abs().min(CROSSBOW_FIREWORK_MAX_SPREAD_MRAD);
    [Some(-s), Some(0), Some(s)]
}

/// 结算烟花弹命中后的穿透递减，返回 `(是否继续飞行, 剩余穿透次数)`。
pub fn firework_step_pierce(remaining_pierce: u8, hit_solid: bool) -> (bool, u8) {
    if hit_solid || remaining_pierce == 0 {
        (false, 0)
    } else {
        (true, remaining_pierce - 1)
    }
}

/// 结算已装填烟花弹的命中爆炸与穿透结果；未装填返回 `None`。
pub fn resolve_firework_impact(
    state: CrossbowChargeState,
    center_mm: [Coord; 3],
    target_mm: [Coord; 3],
    hit_solid: bool,
) -> Option<FireworkBlastOutcome> {
    let CrossbowChargeState::LoadedFirework {
        star_count,
        pierce_level,
        ..
    } = state
    else {
        return None;
    };
    let (_, remaining_pierce) = firework_step_pierce(pierce_level, hit_solid);
    Some(FireworkBlastOutcome {
        radius_mm: firework_blast_radius_mm(star_count),
        damage: firework_blast_damage(center_mm, target_mm, star_count),
        star_count: star_count.min(CROSSBOW_FIREWORK_MAX_STARS),
        remaining_pierce,
    })
}
