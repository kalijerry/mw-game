//! 废城探险的规则库与第一张固定地图（#1879 第一块与 Wave 3 规则扩展）。
//!
//! [`rules`] 是基础规则：工程单的缺口与交付、积水的排出、维修间的初始物资。
//! [`orders`] 提供贡献记名、并发防吞超额与单次竣工锁。
//! [`power`] 提供支路配电优先级取舍与整数能耗核算。
//! [`service`] 提供持续供水与滤材补货去重状态机。
//! [`report`] 提供返回报告所需的只读停工原因与批次变化摘要。
//! [`victory`] 提供整城竣工通关的单次触发判定。
//! [`map`] 是固定地图的坐标与方块名，[`DistrictStage`] 把它铺进超平坦世界。
//! 本包不认识站点、宿主和界面；时间只接受调用方给的游戏毫秒。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod map;
pub mod orders;
pub mod power;
pub mod report;
pub mod rules;
pub mod service;
mod service_orders;
mod stage;
pub mod victory;

#[cfg(test)]
mod acceptance_tests;
#[cfg(test)]
mod service_tests;

pub use mw_worldgen::Stage;
pub use stage::{DistrictBlocks, DistrictStage, STAGE_BLOCKS};

/// 存档里钉选废城探险固定地图的生成预设名。
pub const EXPEDITION_PRESET: &str = "expedition";
