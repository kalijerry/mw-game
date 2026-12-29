//! 武器词条只读汇总（从 `modifiers.rs` 拆出以控制单文件体积）。

use crate::modifiers::{level, unbreaking_val};
use crate::synergy::{active_synergies, has_synergy, SynergyId};
use crate::types::EnchantData;

/// 供底座战斗与玩法包读取的武器词条汇总效果（纯整数）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeaponEnchantMod {
    /// 基础伤害加成（千分比）。
    pub damage_bonus_permille: i32,
    /// 回声打击第二段伤害（千分比；共鸣时提升为 650‰）。
    pub echo_damage_permille: u16,
    /// 动能突进冷却毫秒（0 表示未启用）。
    pub dash_cooldown_ms: u32,
    /// 横扫目标数量。
    pub sweep_targets: u8,
    /// 横扫伤害比例（千分比）。
    pub sweep_permille: u16,
    /// 余烬灼烧秒数。
    pub ember_seconds: u8,
    /// 破锋穿甲削减护甲点数。
    pub armor_pierce: u8,
    /// 远矢初速/射程加成（千分比）。
    pub volley_permille: u16,
    /// 远矢额外穿透轻目标数。
    pub volley_pierce: u8,
    /// 掠夺增掉等级（0..=3）。
    pub loot_level: u8,
    /// 击退冲击等级（0..=2）。
    pub knockback_level: u8,
    /// 炽焰箭矢。
    pub flame_arrow: bool,
    /// 无限箭囊。
    pub infinite_quiver: bool,
    /// 震荡重箭等级（0..=2）。
    pub punch_level: u8,
    /// 多重齐射额外箭数（启用时为 3 支齐射，否则 0）。
    pub multishot_count: u8,
    /// 迅捷装填等级（0..=3）。
    pub quick_draw_level: u8,
    /// 贯矢穿刺等级（0..=4）。
    pub pierce_level: u8,
    /// 历练修补（全装备通用）。
    pub mending_xp: bool,
    /// 激流涌动等级（三叉戟）。
    pub riptide_level: u8,
    /// 回返牵引等级（三叉戟）。
    pub loyalty_level: u8,
    /// 引雷聚峰（三叉戟）。
    pub channel_storm: bool,
    /// 渊潮穿刺等级（三叉戟）。
    pub impale_level: u8,
    /// 重坠压迫等级（重锤）。
    pub density_level: u8,
    /// 破盾裂甲等级（重锤）。
    pub breach_level: u8,
    /// 风爆腾跃等级（重锤）。
    pub wind_burst_level: u8,
    /// 突刺冲锋等级（长矛）。
    pub lunge_level: u8,
    /// 耐久磨损倍率（裂甲强击为 2，否则 1）。
    pub wear_multiplier: u8,
    /// 坚韧加固免耗概率（千分比）。
    pub unbreaking_permille: u16,
    /// 灵魂绑定。
    pub soul_anchor: bool,
    /// 激活的共鸣列表。
    pub synergies: Vec<SynergyId>,
}

/// 从 [`EnchantData`] 汇总武器词条效果。
pub fn summarize_weapon(data: &EnchantData) -> WeaponEnchantMod {
    if data.version != crate::types::ENCH_VERSION {
        return WeaponEnchantMod::default();
    }
    let e = &data.entries;
    let syn = active_synergies(e);
    let mut echo = match level(e, "echo_strike") {
        1 => 300,
        2 => 450,
        _ => 0,
    };
    if echo > 0 && has_synergy(&syn, SynergyId::EchoDash) {
        echo = 650;
    }
    let brittle = level(e, "curse_brittle") > 0;
    WeaponEnchantMod {
        damage_bonus_permille: if brittle { 350 } else { 0 },
        echo_damage_permille: echo,
        dash_cooldown_ms: match level(e, "kinetic_dash") {
            1 => 3000,
            2 => 2200,
            _ => 0,
        },
        sweep_targets: match level(e, "arc_sweep") {
            1 => 2,
            2 => 3,
            _ => 0,
        },
        sweep_permille: match level(e, "arc_sweep") {
            1 => 400,
            2 => 550,
            _ => 0,
        },
        ember_seconds: if level(e, "ember_edge") > 0 { 3 } else { 0 },
        armor_pierce: level(e, "keen_pierce").saturating_mul(2),
        volley_permille: u16::from(level(e, "far_volley")).saturating_mul(150),
        volley_pierce: level(e, "far_volley"),
        loot_level: level(e, "plunder_loot"),
        knockback_level: level(e, "knockback_blow"),
        flame_arrow: level(e, "flame_arrow") > 0,
        infinite_quiver: level(e, "infinite_quiver") > 0,
        punch_level: level(e, "punch_shot"),
        multishot_count: if level(e, "multi_volley") > 0 { 3 } else { 0 },
        quick_draw_level: level(e, "quick_draw"),
        pierce_level: level(e, "pierce_bolt"),
        mending_xp: level(e, "mending_xp") > 0,
        riptide_level: level(e, "riptide_surge"),
        loyalty_level: level(e, "loyalty_return"),
        channel_storm: level(e, "channel_storm") > 0,
        impale_level: level(e, "tide_impale"),
        density_level: level(e, "heavy_density"),
        breach_level: level(e, "armor_breach"),
        wind_burst_level: level(e, "gale_burst"),
        lunge_level: level(e, "lance_lunge"),
        wear_multiplier: if brittle { 2 } else { 1 },
        unbreaking_permille: unbreaking_val(level(e, "unbreaking")),
        soul_anchor: level(e, "soul_anchor") > 0,
        synergies: syn,
    }
}
