//! 将锻造台视图的三个槽位接入装备升阶与纹饰的共用规则。

use mw_items::enchant::ENCH_VERSION;
use mw_items::{
    preview_smithing_with_mode, ArmorTrim, GearSnapshot, ItemRegistry, ItemStack, SmithingError,
    SmithingInput, SmithingOperation, SmithingReject, SmithingResult, UpgradeRecipe,
    ARMOR_TRIM_KEY, ARMOR_WEAR_KEY, TOOL_WEAR_KEY,
};

use super::{SmithingMode, SmithingSlotKind, SmithingStationState};

/// 锻造台规则预览无法产出结果的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmithingPreviewReject {
    /// 装备槽有条目，但当前装备快照缺失或无法读取。
    MissingGearSnapshot,
    /// 装备快照与装备槽的物品标识或数量不一致。
    GearSnapshotMismatch,
    /// 共用锻造规则拒绝了这组输入。
    Rule(SmithingReject),
}

impl SmithingPreviewReject {
    /// 按当前界面语言返回锻造台预览失败时可显示的提示。
    pub fn hint(&self) -> String {
        use SmithingError as Error;
        use SmithingReject as Reject;

        let key = match self {
            Self::MissingGearSnapshot => "ui.smithing.reject.gear_unavailable",
            Self::GearSnapshotMismatch => "ui.smithing.reject.gear_changed",
            Self::Rule(reject) => match reject {
                Reject::MissingTemplate => "ui.smithing.reject.missing_template",
                Reject::MissingGear => "ui.smithing.reject.missing_gear",
                Reject::MissingMaterial => "ui.smithing.reject.missing_material",
                Reject::InsufficientTemplate => "ui.smithing.reject.insufficient_template",
                Reject::InsufficientGear => "ui.smithing.reject.insufficient_gear",
                Reject::InsufficientMaterial => "ui.smithing.reject.insufficient_material",
                Reject::NotTrimmable => "ui.smithing.reject.not_trimmable",
                Reject::IdenticalTrim => "ui.smithing.reject.identical_trim",
                Reject::InvalidTrimTemplate(_) => "ui.smithing.reject.invalid_trim_template",
                Reject::InvalidTrimMaterial(_) => "ui.smithing.reject.invalid_trim_material",
                Reject::NoMatchingRecipe => "ui.smithing.reject.no_matching_recipe",
                Reject::RuleError(error) => match error {
                    Error::UnknownPattern(_)
                    | Error::UnknownMaterial(_)
                    | Error::InvalidTrimFormat => "ui.smithing.reject.invalid_trim_data",
                    Error::EmptyRecipeField | Error::ZeroOutputDurability => {
                        "ui.smithing.reject.invalid_upgrade_recipe"
                    }
                    Error::TemplateMismatch => "ui.smithing.reject.template_mismatch",
                    Error::CatalystMismatch => "ui.smithing.reject.material_mismatch",
                    Error::BaseItemMismatch => "ui.smithing.reject.gear_mismatch",
                },
            },
        };
        crate::i18n::tr(key)
    }
}

impl SmithingStationState {
    /// 从当前装备槽的运行时物品堆读取装备信息并预览。
    ///
    /// 物品堆必须来自所给注册表和当前槽位。槽位摘要只能核对物品标识与数量，
    /// 调用方须随槽位变化更新物品堆，并传入这件装备已有的改名（如有）。
    /// 配方使用槽位中的物品标识，与 [Self::preview_with_rules] 一致。
    pub fn preview_with_gear_stack(
        &self,
        registry: &ItemRegistry,
        gear_stack: Option<ItemStack>,
        custom_name: Option<&str>,
        upgrade_recipes: &[UpgradeRecipe<'_>],
    ) -> Result<SmithingResult, SmithingPreviewReject> {
        use SmithingPreviewReject::MissingGearSnapshot;

        let Some(slot) = self.slot(SmithingSlotKind::Gear) else {
            return self.preview_with_rules(None, false, upgrade_recipes);
        };
        let stack = gear_stack.ok_or(MissingGearSnapshot)?;
        if stack.item.0 as usize >= registry.len() {
            return Err(MissingGearSnapshot);
        }
        let def = registry.get(stack.item);
        if !same_item_key(&slot.item_id, &def.key) || slot.count != stack.count {
            return Err(SmithingPreviewReject::GearSnapshotMismatch);
        }

        let data = stack
            .data
            .map(|id| registry.try_item_data(id).ok_or(MissingGearSnapshot))
            .transpose()?;
        if stack.count != 1
            || def.max_stack != 1
            || registry.modular_armor(stack).is_some()
            || registry.modular_tool(stack).is_some()
        {
            return Err(MissingGearSnapshot);
        }

        let (wear_key, durability) = if def.armor.is_some() {
            (ARMOR_WEAR_KEY, registry.armor_durability(stack))
        } else if def.tool.is_some() || def.weapon.is_some() {
            (TOOL_WEAR_KEY, registry.tool_durability(stack))
        } else {
            return Err(MissingGearSnapshot);
        };
        if data
            .as_ref()
            .and_then(|data| data.get(wear_key))
            .is_some_and(|wear| wear.len() != std::mem::size_of::<u32>())
        {
            return Err(MissingGearSnapshot);
        }
        let (remaining, max_durability) = durability.ok_or(MissingGearSnapshot)?;
        if max_durability == 0 {
            return Err(MissingGearSnapshot);
        }
        let inscriptions = match registry.enchant_data(stack) {
            Ok(Some(enchant)) if enchant.version == ENCH_VERSION => enchant
                .entries
                .into_iter()
                .map(|entry| (entry.id, u16::from(entry.level)))
                .collect(),
            Ok(None) => Vec::new(),
            _ => return Err(MissingGearSnapshot),
        };
        let trim = data
            .as_ref()
            .and_then(|data| data.get(ARMOR_TRIM_KEY))
            .map(|bytes| ArmorTrim::from_bytes(bytes))
            .transpose()
            .map_err(|error| SmithingPreviewReject::Rule(SmithingReject::RuleError(error)))?;
        let snapshot = GearSnapshot {
            item_key: slot.item_id.clone(),
            damage_taken: max_durability - remaining,
            max_durability,
            custom_name: custom_name.map(str::to_owned),
            inscriptions,
            trim,
        };
        self.preview_with_rules(Some(&snapshot), def.armor.is_some(), upgrade_recipes)
    }

    /// 按当前模式和槽位计算实际产物、消耗数量或拒绝原因。
    ///
    /// 调用方从当前装备槽提供装备快照及其纹饰适用性，并提供当前的升阶配方。
    /// 预览失败时可用 [SmithingPreviewReject::hint] 生成界面提示。
    /// 此预览只读，提交操作时仍需由权威侧按当时的输入执行规则。
    pub fn preview_with_rules(
        &self,
        gear: Option<&GearSnapshot>,
        gear_is_trimmable: bool,
        upgrade_recipes: &[UpgradeRecipe<'_>],
    ) -> Result<SmithingResult, SmithingPreviewReject> {
        let template = self.slot(SmithingSlotKind::Template);
        let gear_slot = self.slot(SmithingSlotKind::Gear);
        let material = self.slot(SmithingSlotKind::Material);
        let gear = match (gear_slot, gear) {
            (None, _) => None,
            (Some(slot), Some(gear)) if slot.item_id == gear.item_key => Some(gear),
            (Some(_), Some(_)) => return Err(SmithingPreviewReject::GearSnapshotMismatch),
            (Some(_), None) => return Err(SmithingPreviewReject::MissingGearSnapshot),
        };

        let mode = match self.mode {
            SmithingMode::Upgrade => SmithingOperation::Upgrade,
            SmithingMode::Trim => SmithingOperation::Trim,
        };
        let input = SmithingInput {
            template_id: template.map(|entry| entry.item_id.as_str()),
            template_count: template.map_or(0, |entry| entry.count),
            gear,
            gear_count: gear_slot.map_or(0, |entry| entry.count),
            gear_is_trimmable,
            material_key: material.map(|entry| entry.item_id.as_str()),
            material_count: material.map_or(0, |entry| entry.count),
        };
        preview_smithing_with_mode(mode, &input, upgrade_recipes)
            .map_err(SmithingPreviewReject::Rule)
    }
}

fn same_item_key(slot_key: &str, registry_key: &str) -> bool {
    if slot_key == registry_key {
        return true;
    }
    let slot_key = slot_key.strip_prefix("base:").unwrap_or(slot_key);
    let registry_key = registry_key.strip_prefix("base:").unwrap_or(registry_key);
    !slot_key.contains(':') && slot_key == registry_key
}
