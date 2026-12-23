//! 战地应急维修规则：点焊止裂、敲击整形与横向补丁锚点（S05 / #3580 填充实现）。
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::types::{AnchorId, ArmorEvent, LocalCell, SeamId};

/// 对受损接缝执行点焊/缝焊以恢复部分接头效率（待 S05 实现）。
pub fn repair_seam_weld(
    _seam: SeamId,
    _base_efficiency: f32,
    _state: &mut ArmorState,
    _tuning: &ArmorTuning,
) -> ArmorEvent {
    todo!("S05 (#3580) 实现接缝点焊维修")
}

/// 对凹陷格执行敲击整形以降低残余塑性凹陷幅值（待 S05 实现）。
pub fn repair_hammer_dent(
    _cell: LocalCell,
    _state: &mut ArmorState,
    _tuning: &ArmorTuning,
) -> Option<ArmorEvent> {
    todo!("S05 (#3580) 实现凹陷敲击整形")
}

/// 横跨指定接缝贴装局部正交补丁板止裂锚点（待 S05 实现）。
pub fn repair_apply_patch(
    _seam: SeamId,
    _anchor_id: AnchorId,
    _state: &mut ArmorState,
) -> ArmorEvent {
    todo!("S05 (#3580) 实现战地补丁止裂锚点")
}
