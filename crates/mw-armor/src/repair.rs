//! 战地应急维修规则：点焊止裂、敲击整形与横向补丁锚点。
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::types::{AnchorId, ArmorEvent, LocalCell, SeamId};

/// 对受损或已断开的接缝执行点焊/缝焊，恢复部分接头效率并中止该缝继续撕裂。
///
/// 恢复后的接头效率 `eta_repair = clamp(base_efficiency, 0, 1) * tuning.repair_efficiency_factor`；
/// 同时清除断缝标记、清零损伤累计并从待撕裂队列移除该接缝。
pub fn repair_seam_weld(
    seam: SeamId,
    base_efficiency: f32,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
) -> ArmorEvent {
    let safe_base = if base_efficiency.is_finite() {
        base_efficiency.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let safe_factor = if tuning.repair_efficiency_factor.is_finite() {
        tuning.repair_efficiency_factor.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let eta_repair = (safe_base * safe_factor).clamp(0.0, 1.0);

    state.clear_seam_severed(seam);
    state.set_seam_damage_q(seam, 0);
    state.set_seam_efficiency_override(seam, Some(eta_repair));
    state.pending_unzip.retain(|&id| id != seam);

    ArmorEvent::FieldRepaired {
        target_cell: None,
        target_seam: Some(seam),
    }
}

/// 对凹陷格执行敲击整形以降低残余塑性凹陷幅值 `|dent_q|`。
///
/// 向零截断确保任意非零凹陷在 `repair_dent_reduction in (0, 1]` 下幅值严格下降；
/// 若凹陷已归零则同步清空偏移法线，并保留累计应变记录。若该格当前无凹陷则返回 `None`。
pub fn repair_hammer_dent(
    cell: LocalCell,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
) -> Option<ArmorEvent> {
    let mut dmg = *state.cell_damage(cell)?;
    if dmg.dent_q == 0 {
        return None;
    }
    let reduction = if tuning.repair_dent_reduction.is_finite() {
        tuning.repair_dent_reduction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let keep = (1.0 - reduction).clamp(0.0, 1.0);
    let orig_mag = dmg.dent_q.unsigned_abs();
    let new_mag = if reduction >= 1.0 {
        0
    } else if reduction == 0.0 {
        orig_mag
    } else {
        let scaled = (f32::from(orig_mag) * keep + 0.5) as u16;
        scaled.min(orig_mag.saturating_sub(1))
    };
    let new_dent = if dmg.dent_q < 0 {
        if new_mag > i16::MAX as u16 {
            i16::MIN
        } else {
            -(new_mag as i16)
        }
    } else {
        new_mag as i16
    };
    dmg.dent_q = new_dent;
    if new_dent == 0 {
        dmg.normal_offset = [0.0, 0.0, 0.0];
    }
    state.set_cell_damage(cell, dmg);
    Some(ArmorEvent::FieldRepaired {
        target_cell: Some(cell),
        target_seam: None,
    })
}

/// 横跨指定接缝贴装局部正交补丁板止裂锚点。
///
/// 后续拉链式撕裂推进至该接缝时，将在此锚点处拦截并触发 [`ArmorEvent::CrackArrested`]。
pub fn repair_apply_patch(seam: SeamId, anchor_id: AnchorId, state: &mut ArmorState) -> ArmorEvent {
    state.insert_patch_anchor(seam, anchor_id);
    ArmorEvent::FieldRepaired {
        target_cell: None,
        target_seam: Some(seam),
    }
}
