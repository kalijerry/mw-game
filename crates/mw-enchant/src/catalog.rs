//! 铭刻词条静态目录：50 条常规词条 + 5 条禁忌刻痕，共计 55 条。

use crate::types::{Lineage, MutexGroup, TargetMask};

/// 单条词条的静态规则定义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnchantDef {
    /// 稳定字符串 ID。
    pub id: &'static str,
    /// 中文显示名称。
    pub name: &'static str,
    /// 最高等级。
    pub max_level: u8,
    /// 占用的词条容量（禁忌刻痕固定为 0）。
    pub capacity: u8,
    /// 所属共鸣谱系。
    pub lineage: Lineage,
    /// 适用的装备部位掩码。
    pub targets: TargetMask,
    /// 所属互斥组（如有）。
    pub mutex: Option<MutexGroup>,
    /// 是否为双刃禁忌刻痕。
    pub is_curse: bool,
}

macro_rules! r {
    ($id:expr, $name:expr, $max:expr, $cap:expr, $lin:ident, $tgt:expr) => {
        EnchantDef {
            id: $id,
            name: $name,
            max_level: $max,
            capacity: $cap,
            lineage: Lineage::$lin,
            targets: $tgt,
            mutex: None,
            is_curse: false,
        }
    };
    ($id:expr, $name:expr, $max:expr, $cap:expr, $lin:ident, $tgt:expr, $mx:ident) => {
        EnchantDef {
            id: $id,
            name: $name,
            max_level: $max,
            capacity: $cap,
            lineage: Lineage::$lin,
            targets: $tgt,
            mutex: Some(MutexGroup::$mx),
            is_curse: false,
        }
    };
}

macro_rules! c {
    ($id:expr, $name:expr, $lin:ident, $tgt:expr) => {
        EnchantDef {
            id: $id,
            name: $name,
            max_level: 1,
            capacity: 0,
            lineage: Lineage::$lin,
            targets: $tgt,
            mutex: Some(MutexGroup::CurseLimit),
            is_curse: true,
        }
    };
}

/// 全部 55 条铭刻词条（50 条常规 + 5 条禁忌）。
#[rustfmt::skip]
pub const CATALOG: &[EnchantDef] = &[
    // 工具类（7 条常规）
    r!("quick_hand", "疾手", 3, 1, Archive, TargetMask::TOOL),
    r!("vein_chain", "连锁采掘", 3, 2, Crystal, TargetMask::TOOL, MineShape),
    r!("area_work", "范围施工", 2, 2, Signal, TargetMask::TOOL, MineShape),
    r!("auto_smelt", "自动熔炼", 1, 1, Hearth, TargetMask::TOOL, DropMode),
    r!("silk_shape", "精准塑形", 1, 1, Archive, TargetMask::TOOL, DropMode),
    r!("fortune_ore", "矿脉析出", 3, 1, Crystal, TargetMask::TOOL, DropMode),
    r!("dig_mend", "采掘修补", 2, 1, Sylvan, TargetMask::TOOL),
    // 武器类（6 条既有核心词条，已随 WeaponSpec 解除冻结）
    r!("echo_strike", "回声打击", 2, 2, Signal, TargetMask::WEAPON),
    r!("kinetic_dash", "动能突进", 2, 1, Signal, TargetMask::WEAPON),
    r!("arc_sweep", "横扫余波", 2, 1, Archive, TargetMask::WEAPON),
    r!("ember_edge", "余烬刃锋", 1, 1, Hearth, TargetMask::WEAPON),
    r!("keen_pierce", "破锋穿甲", 2, 1, Abyssal, TargetMask::WEAPON),
    r!("far_volley", "远矢贯穿", 2, 1, Crystal, TargetMask::WEAPON),
    // 近战/远程扩展武器词条（8 条常规）
    r!("plunder_loot", "掠夺增掉", 3, 1, Abyssal, TargetMask::WEAPON),
    r!("knockback_blow", "击退冲击", 2, 1, Signal, TargetMask::WEAPON),
    r!("flame_arrow", "炽焰箭矢", 1, 1, Hearth, TargetMask::WEAPON),
    r!("infinite_quiver", "无限箭囊", 1, 2, Crystal, TargetMask::WEAPON),
    r!("punch_shot", "震荡重箭", 2, 1, Signal, TargetMask::WEAPON),
    r!("multi_volley", "多重齐射", 1, 2, Crystal, TargetMask::WEAPON, BoltShape),
    r!("quick_draw", "迅捷装填", 3, 1, Signal, TargetMask::WEAPON),
    r!("pierce_bolt", "贯矢穿刺", 4, 1, Crystal, TargetMask::WEAPON, BoltShape),
    // 特色兵器专属词条（8 条常规：三叉戟/重锤/长矛）
    r!("riptide_surge", "激流涌动", 3, 2, Abyssal, TargetMask::WEAPON, TridentMode),
    r!("loyalty_return", "回返牵引", 3, 1, Crystal, TargetMask::WEAPON, TridentMode),
    r!("channel_storm", "引雷聚峰", 1, 2, Signal, TargetMask::WEAPON),
    r!("tide_impale", "渊潮穿刺", 5, 1, Abyssal, TargetMask::WEAPON),
    r!("heavy_density", "重坠压迫", 5, 1, Hearth, TargetMask::WEAPON, MaceMode),
    r!("armor_breach", "破盾裂甲", 4, 1, Abyssal, TargetMask::WEAPON, MaceMode),
    r!("gale_burst", "风爆腾跃", 3, 2, Sylvan, TargetMask::WEAPON),
    r!("lance_lunge", "突刺冲锋", 3, 1, Signal, TargetMask::WEAPON),
    // 护甲类（8 条既有 + 7 条扩展 = 15 条常规）
    r!("ward_shell", "固守铭护", 3, 1, Archive, TargetMask::ALL_ARMOR),
    r!("frost_stride", "踏水凝冰", 2, 1, Sylvan, TargetMask::BOOTS),
    r!("magma_walk", "踏熔行石", 2, 1, Hearth, TargetMask::BOOTS),
    r!("gale_step", "疾风步", 2, 1, Sylvan, TargetMask::LEGS.union(TargetMask::BOOTS)),
    r!("feather_drop", "缓降羽落", 3, 1, Sylvan, TargetMask::BOOTS),
    r!("shock_ward", "反震护盾", 2, 2, Signal, TargetMask::CHEST),
    r!("thorn_shell", "荆棘甲壳", 2, 2, Sylvan, TargetMask::CHEST.union(TargetMask::LEGS)),
    r!("aqua_breath", "潮汐气囊", 2, 1, Abyssal, TargetMask::HEAD),
    r!("deep_strider", "深潜疾游", 3, 1, Abyssal, TargetMask::BOOTS),
    r!("aqua_dig", "潮涌速掘", 1, 1, Abyssal, TargetMask::HEAD),
    r!("soul_runner", "魂径疾行", 3, 1, Abyssal, TargetMask::BOOTS),
    r!("swift_sneak", "静步潜行", 3, 1, Signal, TargetMask::LEGS),
    r!("fire_ward", "烈焰防护", 4, 1, Hearth, TargetMask::ALL_ARMOR, WardKind),
    r!("blast_ward", "爆震防护", 4, 1, Signal, TargetMask::ALL_ARMOR, WardKind),
    r!("projectile_ward", "弹幕防护", 4, 1, Crystal, TargetMask::ALL_ARMOR, WardKind),
    // 通用与探索/垂钓类（6 条常规）
    r!("unbreaking", "坚韧加固", 3, 1, Archive, TargetMask::ALL),
    r!("magnet_pull", "磁吸拾取", 2, 1, Crystal, TargetMask::TOOL.union(TargetMask::BOOTS)),
    r!("soul_anchor", "灵魂绑定", 1, 2, Abyssal, TargetMask::ALL),
    r!("mending_xp", "历练修补", 1, 2, Sylvan, TargetMask::ALL),
    r!("angler_lure", "疾饵诱钓", 3, 1, Sylvan, TargetMask::TOOL),
    r!("tide_luck", "潮汐眷顾", 3, 1, Crystal, TargetMask::TOOL),
    // 禁忌刻痕（5 条）
    c!("curse_overheat", "炙脉狂涌", Hearth, TargetMask::TOOL),
    c!("curse_brittle", "裂甲强击", Abyssal, TargetMask::WEAPON),
    c!("curse_heavy", "沉渊重锚", Abyssal, TargetMask::ALL_ARMOR),
    c!("curse_greed", "贪婪回噬", Abyssal, TargetMask::TOOL),
    c!("curse_unstable", "易散铭印", Abyssal, TargetMask::ALL),
];

/// 按稳定 ID 查询词条定义。
pub fn find_enchant(id: &str) -> Option<&'static EnchantDef> {
    CATALOG.iter().find(|d| d.id == id)
}

/// 判定词条 ID 是否为已知禁忌刻痕。
pub fn is_curse(id: &str) -> bool {
    find_enchant(id).is_some_and(|d| d.is_curse)
}

/// 常规词条总数（固定为 50）。
pub fn regular_count() -> usize {
    CATALOG.iter().filter(|d| !d.is_curse).count()
}

/// 禁忌刻痕总数（固定为 5）。
pub fn curse_count() -> usize {
    CATALOG.iter().filter(|d| d.is_curse).count()
}

/// 常规词条各等级的基础历练值（净洗返还按 500‰ 向下取整）。
pub const fn base_xp_value(level: u8) -> u64 {
    match level {
        1 => 16,
        2 => 32,
        3 => 52,
        4 => 76,
        5 => 104,
        _ => 0,
    }
}
