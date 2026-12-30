//! 锻造台升阶规则：三槽校验与耐久比例、改名、铭刻词条、纹饰无损保留。

use serde::{Deserialize, Serialize};

use super::{ArmorTrim, SmithingError};

/// 锻造台装备升阶配方定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeRecipe<'a> {
    /// 所需升阶模板标识。
    pub template_id: &'a str,
    /// 基础装备标识。
    pub base_item_key: &'a str,
    /// 所需顶阶合金材料标识。
    pub catalyst_key: &'a str,
    /// 升阶后的装备标识。
    pub output_item_key: &'a str,
    /// 升阶后的最大耐久度（须大于 0）。
    pub output_max_durability: u32,
}

/// 参与锻造台升阶的装备快照，保留耐久比例、自定义名称、铭刻词条与纹饰。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearSnapshot {
    /// 装备物品标识。
    pub item_key: String,
    /// 当前已损耗耐久度。
    pub damage_taken: u32,
    /// 最大耐久度。
    pub max_durability: u32,
    /// 自定义改名。
    pub custom_name: Option<String>,
    /// 铭刻词条清单（词条标识, 等级）。
    pub inscriptions: Vec<(String, u16)>,
    /// 已套用的盔甲纹饰。
    pub trim: Option<ArmorTrim>,
}

/// 按剩余耐久比例换算升阶后的已损耗耐久值（防除零、防溢出、边界裁剪）。
///
/// - `old_max == 0` 或 `new_max == 0` 时返回 `0`。
/// - 若原装备仍有剩余耐久（`remaining > 0`），结果至少保留 `1` 点耐久。
pub fn upgrade_durability_damage(old_damage: u32, old_max: u32, new_max: u32) -> u32 {
    if old_max == 0 || new_max == 0 {
        return 0;
    }
    let clamped_damage = old_damage.min(old_max);
    let old_remaining = old_max - clamped_damage;
    if old_remaining == 0 {
        return new_max;
    }
    if clamped_damage == 0 {
        return 0;
    }
    let num = u128::from(old_remaining) * u128::from(new_max) + u128::from(old_max) / 2;
    let scaled_remaining = (num / u128::from(old_max)).clamp(1, u128::from(new_max)) as u32;
    new_max.saturating_sub(scaled_remaining)
}

/// 执行锻造台升阶规则：校验三槽输入并无损保留改名、铭刻词条、纹饰与耐久比例。
pub fn apply_smithing_upgrade(
    recipe: &UpgradeRecipe<'_>,
    template_id: &str,
    catalyst_key: &str,
    gear: &GearSnapshot,
) -> Result<GearSnapshot, SmithingError> {
    if recipe.template_id.is_empty()
        || recipe.base_item_key.is_empty()
        || recipe.catalyst_key.is_empty()
        || recipe.output_item_key.is_empty()
    {
        return Err(SmithingError::EmptyRecipeField);
    }
    if recipe.output_max_durability == 0 {
        return Err(SmithingError::ZeroOutputDurability);
    }
    if template_id != recipe.template_id {
        return Err(SmithingError::TemplateMismatch);
    }
    if catalyst_key != recipe.catalyst_key {
        return Err(SmithingError::CatalystMismatch);
    }
    if gear.item_key != recipe.base_item_key {
        return Err(SmithingError::BaseItemMismatch);
    }
    let damage_taken = upgrade_durability_damage(
        gear.damage_taken,
        gear.max_durability,
        recipe.output_max_durability,
    );
    Ok(GearSnapshot {
        item_key: recipe.output_item_key.to_owned(),
        damage_taken,
        max_durability: recipe.output_max_durability,
        custom_name: gear.custom_name.clone(),
        inscriptions: gear.inscriptions.clone(),
        trim: gear.trim,
    })
}
