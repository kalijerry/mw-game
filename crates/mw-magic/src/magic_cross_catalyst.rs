//! 双线互促可选催化规则表：纯查询与整数计算。
//!
//! 全部规则均为可选增强（`optional = true`），不改动主线纯工业底线配方：
//! * 魔法催化工业（[`CatalystDirection::MagicBoostsTech`]）：以谐质缩短高难精炼/提纯耗时并可选降低能耗。
//! * 电力/机械加速魔法（[`CatalystDirection::TechBoostsMagic`]）：以科技组件加速溶解、注谐或炼金周期。
//!
//! 催化剂不足时 [`effective_duration_ms`] 与 [`effective_power_pct`] 无缝回退到基础值，
//! 确保不走魔法线的纯工业玩家与不扩建重工业线的魔法玩家都能独立走通。

/// 双线互促方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CatalystDirection {
    /// 魔法催化工业：用谐质缩短精炼/提纯耗时或降耗。
    MagicBoostsTech,
    /// 科技加速魔法：用电力/机械模块提升魔法工序吞吐。
    TechBoostsMagic,
}

/// 一条可选的双线互促催化规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalystRule {
    /// 规则唯一键。
    pub id: &'static str,
    /// 互促方向。
    pub direction: CatalystDirection,
    /// 目标工序或产物键。
    pub target_key: &'static str,
    /// 消耗或挂载的催化剂键。
    pub catalyst_key: &'static str,
    /// 触发一次加速所需催化剂数量。
    pub catalyst_cost: u32,
    /// 未催化时的基础耗时（游戏毫秒）。
    pub base_ms: u64,
    /// 催化生效后的耗时（游戏毫秒）。
    pub boosted_ms: u64,
    /// 催化生效时的能耗折扣百分比（0..=100）。
    pub power_discount_pct: u8,
    /// 是否为可选增强；本项目约定必须始终为 `true`。
    pub optional: bool,
    /// 简短中文说明。
    pub note: &'static str,
}

/// 内置双线互促可选催化规则表。
pub const CROSS_CATALYST_RULES: &[CatalystRule] = &[
    CatalystRule {
        id: "steel_heat_catalyst",
        direction: CatalystDirection::MagicBoostsTech,
        target_key: "ingot_steel",
        catalyst_key: "essence_heat",
        catalyst_cost: 4,
        base_ms: 8_000,
        boosted_ms: 5_000,
        power_discount_pct: 15,
        optional: true,
        note: "炽谐催化炼钢，缩短高温精炼周期并略微降耗",
    },
    CatalystRule {
        id: "silicon_cast_catalyst",
        direction: CatalystDirection::MagicBoostsTech,
        target_key: "boule_silicon",
        catalyst_key: "essence_cast",
        catalyst_cost: 6,
        base_ms: 12_000,
        boosted_ms: 7_200,
        power_discount_pct: 20,
        optional: true,
        note: "铸谐稳晶催化，缩短硅晶拉制周期并降低电耗",
    },
    CatalystRule {
        id: "plastic_flow_catalyst",
        direction: CatalystDirection::MagicBoostsTech,
        target_key: "plate_plastic",
        catalyst_key: "essence_flow",
        catalyst_cost: 3,
        base_ms: 6_000,
        boosted_ms: 3_900,
        power_discount_pct: 10,
        optional: true,
        note: "流谐催化聚合，缩短板材成型时间",
    },
    CatalystRule {
        id: "dissolve_coil_boost",
        direction: CatalystDirection::TechBoostsMagic,
        target_key: "essence_dissolve",
        catalyst_key: "power_coil",
        catalyst_cost: 1,
        base_ms: 5_000,
        boosted_ms: 3_000,
        power_discount_pct: 0,
        optional: true,
        note: "供电线圈加速溶解炉提取谐质",
    },
    CatalystRule {
        id: "infusion_arm_boost",
        direction: CatalystDirection::TechBoostsMagic,
        target_key: "infusion_feed",
        catalyst_key: "precision_arm",
        catalyst_cost: 1,
        base_ms: 4_000,
        boosted_ms: 2_400,
        power_discount_pct: 0,
        optional: true,
        note: "精密机械臂加快注谐自动摆台与供料",
    },
    CatalystRule {
        id: "alchemy_stabilize_boost",
        direction: CatalystDirection::TechBoostsMagic,
        target_key: "alchemy_cycle",
        catalyst_key: "stabilizer_cell",
        catalyst_cost: 1,
        base_ms: 10_000,
        boosted_ms: 6_500,
        power_discount_pct: 0,
        optional: true,
        note: "稳定器能量单元压缩多方块炼金周期",
    },
];

/// 按规则键查找互促规则。
pub fn find_rule(id: &str) -> Option<&'static CatalystRule> {
    CROSS_CATALYST_RULES.iter().find(|r| r.id == id)
}

/// 列出指定方向的所有互促规则。
pub fn rules_for_direction(dir: CatalystDirection) -> impl Iterator<Item = &'static CatalystRule> {
    CROSS_CATALYST_RULES
        .iter()
        .filter(move |r| r.direction == dir)
}

/// 列出作用于指定目标工序/产物的所有互促规则。
pub fn rules_for_target<'a>(
    target_key: &'a str,
) -> impl Iterator<Item = &'static CatalystRule> + 'a {
    CROSS_CATALYST_RULES
        .iter()
        .filter(move |r| r.target_key == target_key)
}

/// 计算实际耗时与消耗的催化剂数量；催化剂不足时回退到 `(base_ms, 0)`。
pub fn effective_duration_ms(rule: &CatalystRule, catalyst_available: u32) -> (u64, u32) {
    if rule.catalyst_cost > 0 && catalyst_available >= rule.catalyst_cost {
        (rule.boosted_ms, rule.catalyst_cost)
    } else {
        (rule.base_ms, 0)
    }
}

/// 计算实际能耗百分比（100 为基础值）；催化剂不足时回退到 100。
pub fn effective_power_pct(rule: &CatalystRule, catalyst_available: u32) -> u8 {
    if rule.catalyst_cost > 0 && catalyst_available >= rule.catalyst_cost {
        100u8.saturating_sub(rule.power_discount_pct)
    } else {
        100
    }
}

/// 计算催化生效时节省的时间百分比（向下取整）。
pub fn time_saved_pct(rule: &CatalystRule) -> u32 {
    if rule.base_ms == 0 || rule.boosted_ms >= rule.base_ms {
        return 0;
    }
    let saved = rule.base_ms - rule.boosted_ms;
    u32::try_from(saved * 100 / rule.base_ms).unwrap_or(100)
}

/// 校验所有规则均为可选增强，未强绑主线纯工业路线。
pub fn all_rules_optional() -> bool {
    CROSS_CATALYST_RULES.iter().all(|r| r.optional)
}
