//! 远行：生存里去外域采矿并运回家的规则。
//!
//! 只有纯数据与纯规则，不读时钟、不碰渲染与存档目录。宿主（`mw-play`）负责把它接到
//! 维度、方块交互和箱子上。通行、燃料和货运节拍的设计见 `docs/design/world/region-access.md`。
//!
//! - [`far`]：近、远、深三个外域的地形生成器。
//! - [`capsule`]：远行舱的搭法、目的地与燃料。
//! - [`freight`]：钻机产出与货运节拍。
//! - [`manifest`]：多矿种货单与标量核对。
//! - [`structures`]：钻机和货运发射台的搭法。
//! - [`station`]：每个维度记着的起降点。
//! - [`blocks`]：方块、物品和配方登记。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod blocks;
pub mod capsule;
pub mod far;
pub mod freight;
pub mod link;
pub mod manifest;
pub mod outpost;
pub mod protect;
pub mod reef;
mod ships;
mod skin;
pub mod station;
pub mod structures;

#[cfg(test)]
mod manifest_tests;

pub use far::{
    deep_world, far_world, near_world, nearest_ore, DEEP_DIMENSION, DEEP_PRESET, FAR_DIMENSION,
    FAR_PRESET, NEAR_DIMENSION, NEAR_PRESET,
};
