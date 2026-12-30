//! 棋盘式反应堆的发电规则。
//!
//! Deterministic board-game power rules. No grid, clock or world I/O.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod basin;
pub mod breeder;
mod codec;
pub mod control_safety;
pub mod dry_store;
pub mod enriched;
pub mod fission;
pub mod fusion;
pub mod pool;
pub mod power_enriched_fuel_reactor;
pub mod power_fission_core;
pub mod power_fission_core_later;
pub mod power_fusion;
pub mod power_fusion_later;
pub mod power_waste_to_power;
pub mod turbine_tiers;
pub mod waste_pipeline;

pub use codec::DecodeError;
/// 能量整数计量单位（“单位”）。
pub type Units = u64;
/// 能量毫单位（1 单位 = 1,000 毫单位）。
pub type MilliUnits = u64;

fn bounded(x: u128) -> u64 {
    u64::try_from(x).unwrap_or(u64::MAX)
}
