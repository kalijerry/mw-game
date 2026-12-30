//! 遗迹与浮礁。布局、坐标求值和战利品只依赖输入，不读取邻块或共享随机流。
//! 地面世界将 RuinStage 插在 trees 之后，浮礁世界用 island_worldgen 单独生成。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod archaeology;
mod blocks;
pub mod cinder_blueprint;
pub mod cinder_loot;
pub mod cinder_sites;
mod home;
mod home_query;
mod island;
mod loot;
mod persist_codec;
mod persist_trial_codec;
mod persist_wire;
mod plan;
mod plot_dim;
mod plot_layout;
mod query;
mod spawner;
mod stage;
pub mod surface_blueprint;
mod surface_sites;
mod surface_sites_query;
mod surface_sites_themes;
pub mod surface_sites_validate;
mod trial_spawner;
pub mod underground_blueprint;
pub mod underground_loot;
pub mod underground_sites;
pub mod void_blueprint;
pub mod void_loot;
pub mod void_sites;
pub mod world_deep_ruins;
pub mod world_deep_ruins_later;
pub mod world_frontier_islands;
pub mod world_pocket_plots;
pub mod world_pocket_plots_later;

pub use archaeology::*;
pub use blocks::*;
pub use home::*;
pub use home_query::*;
pub use island::*;
pub use loot::*;
pub use persist_codec::*;
pub use persist_wire::*;
pub use plan::*;
pub use plot_dim::*;
pub use plot_layout::*;
pub use query::*;
pub use spawner::*;
pub use stage::*;
pub use surface_sites::*;
pub use surface_sites_query::*;
pub use surface_sites_themes::*;
pub use trial_spawner::*;

use mw_worldgen::hash::{below, hash3};

/// 对同一组键始终返回同一个 0..=9999 的判定值。
pub trait Rolls {
    /// 根据盐值与三维坐标键返回确定的 `0..=9999` 判定值。
    fn roll(&self, salt: u32, a: i64, b: i64, c: i64) -> u16;
}

/// 基于固定世界种子和哈希函数的 [`Rolls`] 实现。
#[derive(Debug, Copy, Clone)]
pub struct SeededRolls {
    /// 用于哈希计算的世界种子。
    pub seed: i64,
}

impl Rolls for SeededRolls {
    fn roll(&self, salt: u32, a: i64, b: i64, c: i64) -> u16 {
        below(hash3(self.seed, salt, a, b, c), 10000) as u16
    }
}

// 保证整个足迹在本单元内，区块阶段不必扫描邻单元。
fn scatter(
    cell: i64,
    margin: i64,
    reach: i64,
    cx: i64,
    cz: i64,
    x: u16,
    z: u16,
) -> Option<(i64, i64)> {
    if margin < reach {
        return None;
    }
    let width = cell.checked_sub(margin.checked_mul(2)?)?;
    if width <= 0 {
        return None;
    }
    let at = |c: i64, value: u16| {
        let pos = c
            .checked_mul(cell)?
            .checked_add(margin + i64::from(value) % width)?;
        pos.checked_add(reach)?;
        pos.checked_sub(reach)?;
        Some(pos)
    };
    Some((at(cx, x)?, at(cz, z)?))
}
