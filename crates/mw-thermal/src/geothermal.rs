//! 地热井单热源槽位上限计算。

/// 计算热源处还可新增的地热井数量（每处热源上限为 4 口）。
pub fn geothermal_slots_free(existing: u32) -> u32 {
    4u32.saturating_sub(existing)
}
