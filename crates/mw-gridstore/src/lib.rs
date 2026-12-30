//! 储能、输电容量和功率读数的整数计算。
//!
//! Pure integer storage, transmission capacity and rolling power readouts.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod array;
pub mod busbar;
pub mod cabinet;
mod codec;
pub mod hydrogen;
pub mod lines;
pub mod meter;
pub mod power_energy_storage;
pub mod power_energy_storage_later;
pub mod power_grid_transmission;
pub mod power_grid_transmission_later;
pub mod power_long_range_transmission;
pub mod power_monitoring_later;
pub mod power_pumped_storage;
pub mod pumped;
pub mod remote;
pub mod switch;
pub mod window;

pub use array::*;
pub use busbar::*;
pub use cabinet::*;
pub use codec::DecodeError;
pub use hydrogen::*;
pub use lines::*;
pub use meter::*;
pub use pumped::*;
pub use remote::*;
pub use switch::*;
pub use window::*;

/// 毫单位能量（`1 Units = 1000 Mu`）。
pub type Mu = u64;
/// 功率或能量单位数（功率语境下为 单位/秒）。
pub type Units = u64;
/// 返回指定能级（超过 7 按 7 计）的额定功率。
pub fn rated(tier: u8) -> Units {
    10 * 3u64.pow(u32::from(tier.min(7)))
}
fn bounded(n: u128) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}
