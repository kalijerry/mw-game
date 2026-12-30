//! 分格罐的配置正文，使用从一开始的格号与稳定流体键。

/// 分格罐配置正文的前缀。
pub const PREFIX: &str = "compartment:";
/// 指定格已有实存或预留，不能改成另一种流体。
pub const OCCUPIED: &str = "已有其他流体的实存或预留";
/// 目标处没有已成形的分格罐。
pub const UNAVAILABLE: &str = "分格储罐未成形或已拆除";
/// 工厂没有登记所指定的流体。
pub const UNKNOWN_FLUID: &str = "流体未登记";
/// 超出本罐格号范围。
pub const UNKNOWN_CELL: &str = "储液格不存在";

/// 生成设置正文。传入从零开始的下标；`None` 恢复自动分配。
pub fn setting(cell: u8, fluid: Option<&str>) -> String {
    format!(
        "{PREFIX}{}:{}",
        u16::from(cell) + 1,
        fluid.unwrap_or_default()
    )
}

/// 读出从零开始的下标与可选的流体键。
pub fn parse(spec: &str) -> Option<(usize, Option<&str>)> {
    let (number, key) = spec.strip_prefix(PREFIX)?.split_once(':')?;
    let cell = number.parse::<usize>().ok()?.checked_sub(1)?;
    Some((cell, (!key.is_empty()).then_some(key)))
}
