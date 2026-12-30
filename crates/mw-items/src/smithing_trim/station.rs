//! 锻造台执行与结果预览纯规则引擎（统一升阶与盔甲纹饰校验、损耗与确定性拒绝）。
//!
//! 全部逻辑为无状态纯函数，无时钟、无线程、无外部依赖；单机与独立服务端共用。

use serde::{Deserialize, Serialize};

use super::{
    apply_smithing_upgrade, ArmorTrim, GearSnapshot, SmithingError, TrimMaterial, TrimPattern,
    UpgradeRecipe,
};

/// 纹饰模板物品标识前缀。
pub const TRIM_TEMPLATE_PREFIX: &str = "base:trim_template_";
/// 纹饰色材物品标识前缀。
pub const TRIM_MATERIAL_PREFIX: &str = "base:trim_material_";

/// 锻造台操作类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmithingOperation {
    /// 装备升阶（保留改名、铭刻词条、纹饰与耐久比例）。
    Upgrade,
    /// 套用或更换盔甲纹饰（保留改名、铭刻词条与当前耐久）。
    Trim,
}

/// 锻造台三槽输入快照（模板、基础装备、材料/催化剂）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmithingInput<'a> {
    /// 模板槽物品标识。
    pub template_id: Option<&'a str>,
    /// 模板槽数量。
    pub template_count: u32,
    /// 装备槽快照。
    pub gear: Option<&'a GearSnapshot>,
    /// 装备槽数量。
    pub gear_count: u32,
    /// 基础装备是否允许套用盔甲纹饰。
    pub gear_is_trimmable: bool,
    /// 材料/催化剂槽物品标识。
    pub material_key: Option<&'a str>,
    /// 材料/催化剂槽数量。
    pub material_count: u32,
}

/// 锻造台三槽单次执行消耗数量。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmithingSlotConsume {
    /// 消耗的模板数量。
    pub template: u32,
    /// 消耗的装备数量。
    pub gear: u32,
    /// 消耗的材料/催化剂数量。
    pub material: u32,
}

impl SmithingSlotConsume {
    /// 标准单次锻造消耗（各槽消耗 1）。
    pub const ONE_EACH: Self = Self {
        template: 1,
        gear: 1,
        material: 1,
    };
}

/// 锻造台预览或执行成功后的输出摘要。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmithingResult {
    /// 实际匹配的操作类型。
    pub operation: SmithingOperation,
    /// 产出的目标装备快照。
    pub output: GearSnapshot,
    /// 执行时各槽消耗数量。
    pub consumed: SmithingSlotConsume,
    /// 本次新套用的纹饰（升阶操作时为 `None`）。
    pub applied_trim: Option<ArmorTrim>,
}

/// 锻造台预览或执行的确定性拒绝原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmithingReject {
    /// 缺少模板槽物品。
    MissingTemplate,
    /// 缺少装备槽物品。
    MissingGear,
    /// 缺少材料/催化剂槽物品。
    MissingMaterial,
    /// 模板槽数量不足（为 0）。
    InsufficientTemplate,
    /// 装备槽数量不足（为 0）。
    InsufficientGear,
    /// 材料/催化剂槽数量不足（为 0）。
    InsufficientMaterial,
    /// 目标装备不支持套用盔甲纹饰。
    NotTrimmable,
    /// 目标装备已套用完全相同的纹饰与色材组合。
    IdenticalTrim,
    /// 无法解析为已知纹饰模板物品标识。
    InvalidTrimTemplate(String),
    /// 无法解析为已知纹饰色材物品标识。
    InvalidTrimMaterial(String),
    /// 未匹配到任何升阶配方或合法纹饰组合。
    NoMatchingRecipe,
    /// 底层升阶规则校验失败。
    RuleError(SmithingError),
}

/// 由 [`TrimPattern`] 生成规范模板物品标识。
pub fn trim_template_item_key(pattern: TrimPattern) -> String {
    format!("{TRIM_TEMPLATE_PREFIX}{}", pattern.slug())
}

/// 由模板物品标识解析 [`TrimPattern`]，前缀不匹配或未知时返回 `None`。
pub fn parse_trim_template_item_key(key: &str) -> Option<TrimPattern> {
    let slug = key.strip_prefix(TRIM_TEMPLATE_PREFIX)?;
    TrimPattern::from_slug(slug)
}

/// 由 [`TrimMaterial`] 生成规范色材物品标识。
pub fn trim_material_item_key(material: TrimMaterial) -> String {
    format!("{TRIM_MATERIAL_PREFIX}{}", material.slug())
}

/// 由色材物品标识解析 [`TrimMaterial`]，前缀不匹配或未知时返回 `None`。
pub fn parse_trim_material_item_key(key: &str) -> Option<TrimMaterial> {
    let slug = key.strip_prefix(TRIM_MATERIAL_PREFIX)?;
    TrimMaterial::from_slug(slug)
}

/// 校验并对装备套用或更换盔甲纹饰，完整保留改名、铭刻词条与当前耐久。
pub fn apply_armor_trim(
    gear: &GearSnapshot,
    is_trimmable: bool,
    pattern: TrimPattern,
    material: TrimMaterial,
) -> Result<GearSnapshot, SmithingReject> {
    if !is_trimmable {
        return Err(SmithingReject::NotTrimmable);
    }
    let next_trim = ArmorTrim::new(pattern, material);
    if gear.trim == Some(next_trim) {
        return Err(SmithingReject::IdenticalTrim);
    }
    let mut output = gear.clone();
    output.trim = Some(next_trim);
    Ok(output)
}

fn validate_slots<'a>(
    input: &'a SmithingInput<'a>,
) -> Result<(&'a str, &'a GearSnapshot, &'a str), SmithingReject> {
    let template = input.template_id.ok_or(SmithingReject::MissingTemplate)?;
    let gear = input.gear.ok_or(SmithingReject::MissingGear)?;
    let material = input.material_key.ok_or(SmithingReject::MissingMaterial)?;
    if input.template_count == 0 {
        return Err(SmithingReject::InsufficientTemplate);
    }
    if input.gear_count == 0 {
        return Err(SmithingReject::InsufficientGear);
    }
    if input.material_count == 0 {
        return Err(SmithingReject::InsufficientMaterial);
    }
    Ok((template, gear, material))
}

fn find_upgrade_recipe<'a>(
    upgrade_recipes: &'a [UpgradeRecipe<'a>],
    template: &str,
    base_item_key: &str,
    material: &str,
) -> Option<&'a UpgradeRecipe<'a>> {
    upgrade_recipes.iter().find(|r| {
        r.template_id == template && r.base_item_key == base_item_key && r.catalyst_key == material
    })
}

fn try_preview_trim(
    template: &str,
    gear: &GearSnapshot,
    is_trimmable: bool,
    material: &str,
) -> Result<SmithingResult, SmithingReject> {
    let pattern = parse_trim_template_item_key(template)
        .ok_or_else(|| SmithingReject::InvalidTrimTemplate(template.to_owned()))?;
    let trim_material = parse_trim_material_item_key(material)
        .ok_or_else(|| SmithingReject::InvalidTrimMaterial(material.to_owned()))?;
    let output = apply_armor_trim(gear, is_trimmable, pattern, trim_material)?;
    Ok(SmithingResult {
        operation: SmithingOperation::Trim,
        output,
        consumed: SmithingSlotConsume::ONE_EACH,
        applied_trim: Some(ArmorTrim::new(pattern, trim_material)),
    })
}

fn try_preview_upgrade(
    template: &str,
    gear: &GearSnapshot,
    material: &str,
    upgrade_recipes: &[UpgradeRecipe<'_>],
) -> Result<SmithingResult, SmithingReject> {
    let recipe = find_upgrade_recipe(upgrade_recipes, template, &gear.item_key, material)
        .ok_or(SmithingReject::NoMatchingRecipe)?;
    let output = apply_smithing_upgrade(recipe, template, material, gear)
        .map_err(SmithingReject::RuleError)?;
    Ok(SmithingResult {
        operation: SmithingOperation::Upgrade,
        output,
        consumed: SmithingSlotConsume::ONE_EACH,
        applied_trim: None,
    })
}

/// 按指定模式计算锻造台预览结果或确定性拒绝原因。
pub fn preview_smithing_with_mode(
    mode: SmithingOperation,
    input: &SmithingInput<'_>,
    upgrade_recipes: &[UpgradeRecipe<'_>],
) -> Result<SmithingResult, SmithingReject> {
    let (template, gear, material) = validate_slots(input)?;
    match mode {
        SmithingOperation::Upgrade => {
            try_preview_upgrade(template, gear, material, upgrade_recipes)
        }
        SmithingOperation::Trim => {
            try_preview_trim(template, gear, input.gear_is_trimmable, material)
        }
    }
}

/// 自动识别升阶或纹饰操作并计算锻造台预览结果或确定性拒绝原因。
pub fn preview_smithing(
    input: &SmithingInput<'_>,
    upgrade_recipes: &[UpgradeRecipe<'_>],
) -> Result<SmithingResult, SmithingReject> {
    let (template, gear, material) = validate_slots(input)?;
    if find_upgrade_recipe(upgrade_recipes, template, &gear.item_key, material).is_some() {
        return try_preview_upgrade(template, gear, material, upgrade_recipes);
    }
    if parse_trim_template_item_key(template).is_some() {
        return try_preview_trim(template, gear, input.gear_is_trimmable, material);
    }
    if parse_trim_material_item_key(material).is_some() {
        return Err(SmithingReject::InvalidTrimTemplate(template.to_owned()));
    }
    Err(SmithingReject::NoMatchingRecipe)
}

/// 按指定模式执行锻造台操作，返回输出摘要与执行后三槽剩余数量 `[模板, 装备, 材料]`。
pub fn execute_smithing_with_mode(
    mode: SmithingOperation,
    input: &SmithingInput<'_>,
    upgrade_recipes: &[UpgradeRecipe<'_>],
) -> Result<(SmithingResult, [u32; 3]), SmithingReject> {
    let result = preview_smithing_with_mode(mode, input, upgrade_recipes)?;
    let remaining = [
        input
            .template_count
            .saturating_sub(result.consumed.template),
        input.gear_count.saturating_sub(result.consumed.gear),
        input
            .material_count
            .saturating_sub(result.consumed.material),
    ];
    Ok((result, remaining))
}

/// 自动识别升阶或纹饰模式执行锻造台操作，返回输出摘要与执行后三槽剩余数量。
pub fn execute_smithing(
    input: &SmithingInput<'_>,
    upgrade_recipes: &[UpgradeRecipe<'_>],
) -> Result<(SmithingResult, [u32; 3]), SmithingReject> {
    let result = preview_smithing(input, upgrade_recipes)?;
    let remaining = [
        input
            .template_count
            .saturating_sub(result.consumed.template),
        input.gear_count.saturating_sub(result.consumed.gear),
        input
            .material_count
            .saturating_sub(result.consumed.material),
    ];
    Ok((result, remaining))
}
