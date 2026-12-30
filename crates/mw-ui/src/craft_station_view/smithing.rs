//! 将锻造台视图的三个槽位接入装备升阶与纹饰的共用规则。

use mw_items::{
    preview_smithing_with_mode, GearSnapshot, SmithingError, SmithingInput, SmithingOperation,
    SmithingReject, SmithingResult, UpgradeRecipe,
};

use super::{SmithingMode, SmithingSlotKind, SmithingStationState};

/// 锻造台规则预览无法产出结果的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmithingPreviewReject {
    /// 装备槽有条目，但调用方未提供当前装备快照。
    MissingGearSnapshot,
    /// 装备快照与装备槽的物品标识不一致。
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
