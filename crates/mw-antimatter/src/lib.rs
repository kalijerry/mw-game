//! 反物质的规则：打靶慢慢攒、磁阱要不断电、转运瓶有时限。
//!
//! 只有整数和游戏时间。一段时间分成几次推进，结果和一次推进一样。
//! 断电和超时只丢存货，不损坏任何东西。
//!
//! - [`Maker`]：束流打靶，专用或与束流装置共用。
//! - [`Trap`]：磁阱，主供电、后备电和安全排空。
//! - [`Bottle`]：限时的转运瓶。
//! - [`Use`]：三种用法各吃多少。

mod make;
mod store;

pub use make::{Maker, Output, Target, ENERGY_PER_UNIT};
pub use store::{Bottle, Supply, Trap, TrapSize, BOTTLE_LIMIT_MILLIS};

/// 一份反物质湮灭放出的能量。远小于造它花掉的 [`ENERGY_PER_UNIT`]。
pub const RELEASE_PER_UNIT: u64 = 40_000;

/// 反物质的用处。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// 给聚变点火，省下大部分点火电。
    FusionIgnition,
    /// 深空货运的推进剂，航段更快。
    Freight,
    /// 极硬材料加工的催化。
    Hardening,
    /// 直接发电。做得到，但净亏。
    Power,
}

impl Use {
    /// 用一次要多少份。
    pub fn cost(self) -> u64 {
        match self {
            Use::FusionIgnition => 4,
            Use::Freight => 10,
            Use::Hardening => 1,
            Use::Power => 1,
        }
    }
}
