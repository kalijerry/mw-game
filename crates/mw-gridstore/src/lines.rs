//! 线缆、并联线缆、变压器与能量口的整数容量规则。
use crate::{rated, Units};

/// 返回指定能级（0 至 7）单根线缆的容量；超出范围返回 0。
pub fn cable_capacity(tier: u8) -> Units {
    [15, 60, 240, 900, 2_700, 9_000, 27_000, 81_000]
        .get(tier as usize)
        .copied()
        .unwrap_or(0)
}
/// 返回 `count` 根（仅支持 1、2、4）同级线缆并联的总容量；参数非法返回 `None`。
pub fn parallel_capacity(tier: u8, count: u8) -> Option<Units> {
    (tier <= 7 && matches!(count, 1 | 2 | 4)).then(|| cable_capacity(tier) * u64::from(count))
}
/// 判断额定能级为 `cable_rated` 的线缆能否承载 `segment_tier` 网段。
pub fn cable_tier_ok(cable_rated: u8, segment_tier: u8) -> bool {
    cable_rated <= 7 && segment_tier <= cable_rated
}
/// 返回高侧能级为 `high_tier`（1 至 7）的变压器容量；超出范围返回 0。
pub fn transformer_capacity(high_tier: u8) -> Units {
    if (1..=7).contains(&high_tier) {
        rated(high_tier)
    } else {
        0
    }
}
/// 返回指定能级（0 至 7）和宽度（1、2、4）的能量口容量；参数非法返回 0。
pub fn port_cap(tier: u8, width: u8) -> Units {
    if tier <= 7 && matches!(width, 1 | 2 | 4) {
        rated(tier) * u64::from(width)
    } else {
        0
    }
}
