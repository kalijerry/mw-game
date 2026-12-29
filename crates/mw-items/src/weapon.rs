//! 武器属性与规格：物品数据里的可选 `weapon` 字段（旧物品表缺省兼容）。

use serde::Deserialize;

use crate::item::{ItemId, ItemRegistry, ItemStack};

/// 武器类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponKind {
    /// 剑：支持满蓄力横扫群伤。
    Sword,
    /// 弓：蓄力抛射箭矢。
    Bow,
    /// 弩：预装弹平射箭矢。
    Crossbow,
    /// 斧：兼作伐木工具，重击可破盾。
    Axe,
    /// 镐：兼作采掘工具，轻型近战武器。
    Pickaxe,
    /// 三叉戟。
    Trident,
    /// 重锤。
    Mace,
    /// 长矛。
    Spear,
}

impl WeaponKind {
    /// 小写稳定标识。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Sword => "sword",
            Self::Bow => "bow",
            Self::Crossbow => "crossbow",
            Self::Axe => "axe",
            Self::Pickaxe => "pickaxe",
            Self::Trident => "trident",
            Self::Mace => "mace",
            Self::Spear => "spear",
        }
    }
}

/// 单件物品的武器规格（纯整数，单机与服务端共用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct WeaponSpec {
    /// 武器类别。
    pub kind: WeaponKind,
    /// 基础伤害（整数）。
    pub base_damage: u32,
    /// 近战攻速冷却或基础装填冷却（毫秒，须大于 0）。
    pub attack_cooldown_ms: u32,
    /// 有效触及距离或射程（毫米，须大于 0）。
    pub reach_mm: u32,
    /// 是否支持满蓄力横扫群伤。
    #[serde(default)]
    pub sweep: bool,
    /// 是否支持破盾（禁用目标盾牌 5 秒）。
    #[serde(default)]
    pub shield_break: bool,
}

impl ItemRegistry {
    /// 查询物品定义上的 [`WeaponSpec`]；未声明时返回 `None`。
    pub fn weapon_spec_for(&self, item: ItemId) -> Option<WeaponSpec> {
        self.get(item).weapon
    }

    /// 查询物品堆对应的 [`WeaponSpec`]；未声明时返回 `None`。
    pub fn weapon_spec(&self, stack: ItemStack) -> Option<WeaponSpec> {
        self.get(stack.item).weapon
    }
}
