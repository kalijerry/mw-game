//! 批量拆解回收纯规则：保证整数向下取整守恒与反合拆刷料不变量。

use crate::catalog::find_enchant;
use crate::loot_filter::Rarity;
use crate::ops::refund_cleanse;
use crate::types::EnchantData;
use std::collections::BTreeMap;

/// 默认基础材料回收率（千分比：500‰ = 50%）。
pub const SALVAGE_MATERIAL_RATE_PERMILLE: u16 = 500;
/// 允许配置的最高基础材料回收率（千分比：750‰ = 75%），严禁达到 1000‰ 以防合拆刷料。
pub const MAX_SALVAGE_MATERIAL_PERMILLE: u16 = 750;
/// 回收精华受耐久缩放时的千分比基数。
const PERMILLE_BASE: u64 = 1000;

/// 单件或同规格成批待拆解装备的输入描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalvageSpec<'a> {
    /// 对应合成基础材料 ID（如 `"iron_ingot"`）。
    pub material_id: &'a str,
    /// 合成单件满耐久该装备所消耗的基础材料数量。
    pub craft_material_cost: u32,
    /// 当前剩余耐久千分比（`0..=1000`，超出按 `1000` 钳位）。
    pub durability_permille: u16,
    /// 装备稀有度。
    pub rarity: Rarity,
    /// 装备携带的铭刻数据（禁忌刻痕不产精华与历练）。
    pub enchants: &'a EnchantData,
    /// 同规格批量数量。
    pub quantity: u32,
    /// 基础材料回收率千分比（会被钳位至 `0..=MAX_SALVAGE_MATERIAL_PERMILLE`）。
    pub recycle_rate_permille: u16,
}

impl<'a> SalvageSpec<'a> {
    /// 使用默认回收率 [`SALVAGE_MATERIAL_RATE_PERMILLE`] 构造单件拆解描述。
    pub fn single(
        material_id: &'a str,
        craft_material_cost: u32,
        durability_permille: u16,
        rarity: Rarity,
        enchants: &'a EnchantData,
    ) -> Self {
        Self {
            material_id,
            craft_material_cost,
            durability_permille,
            rarity,
            enchants,
            quantity: 1,
            recycle_rate_permille: SALVAGE_MATERIAL_RATE_PERMILLE,
        }
    }
}

/// 拆解产出的单种基础材料汇总。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialYield {
    /// 基础材料 ID。
    pub material_id: String,
    /// 回收数量。
    pub amount: u64,
}

/// 批量拆解回收汇总结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SalvageSummary {
    /// 实际拆解的装备件数。
    pub items_salvaged: u64,
    /// 按材料 ID 升序聚合的回收材料清单。
    pub materials: Vec<MaterialYield>,
    /// 产出的回收精华总数。
    pub essence: u64,
    /// 产出的历练经验总数（复用祛魔净洗 500‰ 返还公式）。
    pub xp: u64,
}

impl SalvageSummary {
    /// 查询指定材料 ID 的回收数量。
    pub fn material_amount(&self, material_id: &str) -> u64 {
        self.materials
            .iter()
            .find(|m| m.material_id == material_id)
            .map_or(0, |m| m.amount)
    }
}

/// 计算单件装备可回收的基础材料数量。
///
/// 守恒不变量：无论输入如何，`返回值 <= floor(craft_material_cost * MAX_SALVAGE_MATERIAL_PERMILLE / 1000)`，
/// 当 `craft_material_cost > 0` 时严格小于合成消耗。
pub const fn salvaged_material_per_unit(
    craft_material_cost: u32,
    durability_permille: u16,
    recycle_rate_permille: u16,
) -> u64 {
    let dur = if durability_permille > 1000 {
        1000u64
    } else {
        durability_permille as u64
    };
    let rate = if recycle_rate_permille > MAX_SALVAGE_MATERIAL_PERMILLE {
        MAX_SALVAGE_MATERIAL_PERMILLE as u64
    } else {
        recycle_rate_permille as u64
    };
    (craft_material_cost as u64) * dur * rate / (PERMILLE_BASE * PERMILLE_BASE)
}

/// 计算单件装备拆解可回收的历练点数（仅常规已知词条计入，复用 `refund_cleanse` 500‰ 返还）。
pub fn salvaged_xp_per_unit(enchants: &EnchantData) -> u64 {
    let mut total = 0u64;
    for entry in &enchants.entries {
        if let Some(def) = find_enchant(&entry.id) {
            if !def.is_curse {
                total = total.saturating_add(refund_cleanse(entry.level));
            }
        }
    }
    total
}

/// 计算单件装备拆解可回收的精华点数。
///
/// - 基础精华由稀有度决定并受耐久千分比缩放（保底 0）；
/// - 每条已知常规词条额外提供 `level * 2` 精华（禁忌刻痕不产精华，防上诅咒刷料）。
pub fn salvaged_essence_per_unit(
    rarity: Rarity,
    durability_permille: u16,
    enchants: &EnchantData,
) -> u64 {
    let dur = durability_permille.min(1000) as u64;
    let base = rarity.base_essence() * dur / PERMILLE_BASE;
    let enchant_bonus: u64 = enchants
        .entries
        .iter()
        .filter_map(|e| find_enchant(&e.id).map(|d| (d, e.level)))
        .filter(|(d, _)| !d.is_curse)
        .map(|(_, lv)| (lv as u64) * 2)
        .sum();
    base.saturating_add(enchant_bonus)
}

/// 规划并汇总一批待拆解装备的回收结果。
///
/// 采用“先算单件向下取整，再乘批量件数”的保守规则，确保拆 `N` 次单件与批量拆 `N` 件完全一致，
/// 且不可能通过拆分或合批套利刷材料。
pub fn plan_batch_salvage(specs: &[SalvageSpec<'_>]) -> SalvageSummary {
    let mut materials_map: BTreeMap<String, u64> = BTreeMap::new();
    let mut summary = SalvageSummary::default();

    for spec in specs {
        if spec.quantity == 0 {
            continue;
        }
        let qty = spec.quantity as u64;
        summary.items_salvaged = summary.items_salvaged.saturating_add(qty);

        let unit_mat = salvaged_material_per_unit(
            spec.craft_material_cost,
            spec.durability_permille,
            spec.recycle_rate_permille,
        );
        let mat_total = unit_mat.saturating_mul(qty);
        if mat_total > 0 {
            let entry = materials_map
                .entry(spec.material_id.to_owned())
                .or_insert(0);
            *entry = entry.saturating_add(mat_total);
        }

        let unit_ess =
            salvaged_essence_per_unit(spec.rarity, spec.durability_permille, spec.enchants);
        let unit_xp = salvaged_xp_per_unit(spec.enchants);
        summary.essence = summary.essence.saturating_add(unit_ess.saturating_mul(qty));
        summary.xp = summary.xp.saturating_add(unit_xp.saturating_mul(qty));
    }

    summary.materials = materials_map
        .into_iter()
        .map(|(material_id, amount)| MaterialYield {
            material_id,
            amount,
        })
        .collect();
    summary
}
