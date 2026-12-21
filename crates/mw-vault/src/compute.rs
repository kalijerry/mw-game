//! 库网算力：控制核和处理核换算成分区的排队容量，以及各类请求花多少。排队本身在 `mw-zone`。

use mw_zone::Capacity;

/// 没有控制核的分区也有的保底算力，每刻份数。
pub const BASE_UNITS: u32 = 4;
/// 每块控制核每刻多给的份数。
pub const CORE_UNITS: u32 = 8;
/// 单个请求每刻最多推进的份数。
pub const PER_REQUEST: u32 = 4;
/// 没有处理核时能同时做的订单数。
pub const BASE_SLOTS: u32 = 2;
/// 一张合成订单开工前要花的份数。
pub const CRAFT_COST: u32 = 12;

/// 一个分区的容量。`cores` 是控制核块数，`lanes` 是贴着控制核的处理核路数之和。
pub fn capacity(cores: u32, lanes: u32) -> Capacity {
    Capacity {
        units: BASE_UNITS.saturating_add(cores.saturating_mul(CORE_UNITS)),
        per_request: PER_REQUEST,
        slots: BASE_SLOTS.saturating_add(lanes),
    }
}
