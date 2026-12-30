//! 铭刻附魔重铸融合与祛魔解刻的桌面只读预览组装器。

use mw_items::enchant::{
    find_enchant, plan_cleanse, plan_extract, plan_imprint, plan_transfer, plan_upgrade,
    preview_reforge_pool, EnchantData, EnchantError, Lineage, ReforgeRequest, MAX_LOCKED_ENTRIES,
    REFORGE_PITY_THRESHOLD,
};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{EnchantStation, ResonanceSummary};
use mw_ui::enchant_screen::{
    CleanseEntryView, ReforgeMode, ReforgePoolEntryView, ReforgePoolPreviewView, ReforgePreviewView,
};
use mw_ui::i18n::{tr, tr_args};

use super::enchant::Open;
use super::enchant_view::{count_item_key, item_name_by_key, to_affixes};

fn format_err(err: EnchantError) -> String {
    match err {
        EnchantError::MutexConflict { .. } => tr("ui.enchant.err.mutex"),
        EnchantError::ImprintLimitReached => tr("ui.enchant.err.imprint_limit"),
        EnchantError::CapacityRollback { .. } => tr("ui.enchant.err.cap_rollback"),
        EnchantError::CapacityExceeded { .. } => tr("ui.enchant.err.cap_exceeded"),
        EnchantError::EntryLimitExceeded { .. } => tr("ui.enchant.err.entry_limit"),
        EnchantError::IncompatibleTarget { .. } => tr("ui.enchant.err.incompatible"),
        EnchantError::CannotUpgrade { .. } => tr("ui.enchant.err.cannot_upgrade"),
        EnchantError::EntryMissing(_) => tr("ui.enchant.err.missing"),
        _ => tr("ui.enchant.err.invalid"),
    }
}

pub(super) fn build_reforge_preview(
    open: &Open,
    reg: &ItemRegistry,
    player: &PlayerInv,
    xp: u64,
    target_stack: Option<ItemStack>,
    target_ench: &EnchantData,
    secondary_ench: &EnchantData,
) -> Option<ReforgePreviewView> {
    let entry_id = open.selected_affix.as_deref()?;
    let quartz_have = count_item_key(reg, player, "quartz");
    let scroll_have = count_item_key(reg, player, "blank_scroll");
    let is_forge = open.station == EnchantStation::FusionForge;
    match open.reforge_mode {
        ReforgeMode::Imprint => match plan_imprint(target_ench, entry_id) {
            Ok(plan) => {
                let reason = if !is_forge {
                    Some(tr("ui.enchant.need_fusion_forge"))
                } else if xp < plan.xp_cost {
                    Some(tr("ui.enchant.err.low_xp"))
                } else if quartz_have < 1 || scroll_have < 1 {
                    Some(tr("ui.enchant.err.missing_scroll_quartz"))
                } else {
                    None
                };
                Some(ReforgePreviewView {
                    mode: ReforgeMode::Imprint,
                    xp_cost: plan.xp_cost,
                    extra_cost: format!(
                        "{}×1 + {}×1",
                        item_name_by_key(reg, "blank_scroll"),
                        item_name_by_key(reg, "quartz")
                    ),
                    result_affixes: to_affixes(&plan.scroll),
                    can_apply: reason.is_none(),
                    reject_reason: reason,
                })
            }
            Err(e) => Some(ReforgePreviewView {
                mode: ReforgeMode::Imprint,
                xp_cost: 0,
                extra_cost: String::new(),
                result_affixes: Vec::new(),
                can_apply: false,
                reject_reason: Some(format_err(e)),
            }),
        },
        ReforgeMode::Pool => None,
        ReforgeMode::Upgrade | ReforgeMode::Transfer => {
            let dst_target = target_stack.and_then(|s| reg.enchant_target(s.item))?;
            let res = if open.reforge_mode == ReforgeMode::Upgrade {
                plan_upgrade(dst_target, target_ench, secondary_ench, entry_id)
                    .map(|p| (p.dst_result, p.xp_cost))
            } else {
                plan_transfer(dst_target, target_ench, secondary_ench, entry_id)
                    .map(|p| (p.dst_result, p.xp_cost))
            };
            match res {
                Ok((dst_res, cost)) => {
                    let reason = if !is_forge {
                        Some(tr("ui.enchant.need_fusion_forge"))
                    } else if xp < cost {
                        Some(tr("ui.enchant.err.low_xp"))
                    } else if quartz_have < 1 {
                        Some(tr_args(
                            "ui.enchant.err.low_catalyst",
                            &[("item", &item_name_by_key(reg, "quartz"))],
                        ))
                    } else {
                        None
                    };
                    Some(ReforgePreviewView {
                        mode: open.reforge_mode,
                        xp_cost: cost,
                        extra_cost: format!("{} ×1", item_name_by_key(reg, "quartz")),
                        result_affixes: to_affixes(&dst_res),
                        can_apply: reason.is_none(),
                        reject_reason: reason,
                    })
                }
                Err(e) => Some(ReforgePreviewView {
                    mode: open.reforge_mode,
                    xp_cost: 0,
                    extra_cost: String::new(),
                    result_affixes: Vec::new(),
                    can_apply: false,
                    reject_reason: Some(format_err(e)),
                }),
            }
        }
    }
}

pub(super) fn build_reforge_pool_preview(
    open: &Open,
    reg: &ItemRegistry,
    xp: u64,
    target_stack: Option<ItemStack>,
    target_ench: &EnchantData,
    res_summary: &ResonanceSummary,
) -> Option<ReforgePoolPreviewView> {
    let target = target_stack.and_then(|s| reg.enchant_target(s.item))?;
    let locked_refs: Vec<&str> = open
        .locked_affixes
        .iter()
        .map(String::as_str)
        .filter(|id| target_ench.entries.iter().any(|e| e.id == *id))
        .collect();
    let preferred_lineage = Lineage::ALL
        .iter()
        .copied()
        .max_by_key(|l| res_summary.lineage_power[l.index()])
        .filter(|l| res_summary.lineage_power[l.index()] > 0);
    let req = ReforgeRequest {
        seed: 0,
        nonce: 0,
        target,
        current: target_ench,
        locked_ids: &locked_refs,
        preferred_lineage,
        tier: res_summary.tier.max(1),
        pity_count: 0,
        desired_slots: target_ench.entries.len().max(1),
    };
    let is_forge = open.station == EnchantStation::FusionForge;
    match preview_reforge_pool(&req) {
        Ok(prev) => {
            let locked_data = EnchantData {
                entries: prev.locked_entries.clone(),
                ..EnchantData::default()
            };
            let pool = prev
                .pool
                .into_iter()
                .map(|e| ReforgePoolEntryView {
                    id: e.id.to_owned(),
                    name: find_enchant(e.id).map_or_else(|| e.id.to_owned(), |d| d.name.to_owned()),
                    lineage_label: e.lineage.label().to_owned(),
                    prob_permille: e.prob_permille,
                    range_start_permille: e.range_start_permille,
                    range_end_permille: e.range_end_permille,
                })
                .collect();
            let reason = if !is_forge {
                Some(tr("ui.enchant.need_fusion_forge"))
            } else if xp < prev.xp_cost {
                Some(tr("ui.enchant.err.low_xp"))
            } else {
                None
            };
            Some(ReforgePoolPreviewView {
                locked_affixes: to_affixes(&locked_data),
                max_locks: MAX_LOCKED_ENTRIES,
                roll_slots: prev.roll_slots,
                pool,
                essence_cost: prev.essence_cost,
                xp_cost: prev.xp_cost,
                max_level_chance_permille: prev.max_level_chance_permille,
                pity_count: 0,
                pity_threshold: REFORGE_PITY_THRESHOLD,
                can_roll: reason.is_none(),
                reject_reason: reason,
            })
        }
        Err(err) => Some(ReforgePoolPreviewView {
            max_locks: MAX_LOCKED_ENTRIES,
            pity_threshold: REFORGE_PITY_THRESHOLD,
            can_roll: false,
            reject_reason: Some(err.to_string()),
            ..ReforgePoolPreviewView::default()
        }),
    }
}

pub(super) fn build_cleanse_entries(
    open: &Open,
    reg: &ItemRegistry,
    player: &PlayerInv,
    xp: u64,
    target_stack: Option<ItemStack>,
    target_ench: &EnchantData,
) -> Vec<CleanseEntryView> {
    let Some(target_kind) = target_stack.and_then(|s| reg.enchant_target(s.item)) else {
        return Vec::new();
    };
    let is_basin = open.station == EnchantStation::DisenchantBasin;
    let scroll_have = count_item_key(reg, player, "blank_scroll");
    to_affixes(target_ench)
        .into_iter()
        .map(|affix| {
            let (c_refund, c_cost, c_reason) =
                match plan_cleanse(target_kind, target_ench, &affix.id) {
                    Ok(p) => {
                        let r = if !is_basin {
                            Some(tr("ui.enchant.need_disenchant_basin"))
                        } else if xp < p.xp_cost {
                            Some(tr("ui.enchant.err.low_xp"))
                        } else {
                            None
                        };
                        (p.xp_refund, p.xp_cost, r)
                    }
                    Err(e) => (0, 0, Some(format_err(e))),
                };
            let (e_cost, e_reason) = match plan_extract(target_kind, target_ench, &affix.id) {
                Ok(p) => {
                    let r = if !is_basin {
                        Some(tr("ui.enchant.need_disenchant_basin"))
                    } else if xp < p.xp_cost {
                        Some(tr("ui.enchant.err.low_xp"))
                    } else if scroll_have < 1 {
                        Some(tr_args(
                            "ui.enchant.err.low_catalyst",
                            &[("item", &item_name_by_key(reg, "blank_scroll"))],
                        ))
                    } else {
                        None
                    };
                    (p.xp_cost, r)
                }
                Err(e) => (0, Some(format_err(e))),
            };
            CleanseEntryView {
                affix,
                cleanse_xp_refund: c_refund,
                cleanse_xp_cost: c_cost,
                extract_xp_cost: e_cost,
                can_cleanse: c_reason.is_none(),
                cleanse_reason: c_reason,
                can_extract: e_reason.is_none(),
                extract_reason: e_reason,
            }
        })
        .collect()
}
