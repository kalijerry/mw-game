//! 将锻造台视图的三个槽位接入装备升阶与纹饰的共用规则。

use mw_items::{
    preview_smithing_with_mode, GearSnapshot, SmithingInput, SmithingOperation, SmithingReject,
    SmithingResult, UpgradeRecipe,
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

impl SmithingStationState {
    /// 按当前模式和槽位计算实际产物、消耗数量或拒绝原因。
    ///
    /// 调用方从当前装备槽提供装备快照及其纹饰适用性，并提供当前的升阶配方。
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
