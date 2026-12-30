//! 发电、流体预算和日照的整数计算。
//!
//! Integer generation, fluid budgets and daylight integrals for the game.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
pub mod boiler;
mod codec;
pub mod fuel;
pub mod generator;
pub mod geothermal;
pub mod hrsg;
pub mod incinerator;
pub mod power_fuel_generators;
pub mod power_kinetic_renewables;
pub mod power_large_turbines;
pub mod power_steam_boilers;
pub mod power_steam_boilers_later;
pub mod rotor;
pub mod solar;
pub mod turbine;
pub mod water;
pub mod weather;
pub mod wind;
pub use boiler::*;
pub use codec::DecodeError;
pub use fuel::*;
pub use generator::*;
pub use geothermal::*;
pub use incinerator::*;
pub use rotor::*;
pub use solar::*;
pub use turbine::*;
pub use water::*;
pub use weather::*;
pub use wind::*;

/// 流体或蒸汽体积，单位毫升（ml）。
pub type Ml = u64;
/// 电能总量，单位毫单位（mu，1 单位·秒 = 1000 毫单位）。
pub type Mu = u64;
/// 功率或出力，单位为“单位/秒”。
pub type Units = u64;
/// 功率或出力，单位厘单位/秒（1 单位/秒 = 100 厘单位/秒）。
pub type Cu = u64;

fn bounded(n: u128) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}
