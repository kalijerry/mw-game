//! 无区块加载的远处地表取样与远景地标（自然小村、前沿高塔与奇观）轮廓宿主适配。
//!
//! 本包把世界生成包络查询、自然小村整平索引以及远景地标剪影转换为 `mw-landmark`
//! 所需的绘制更新，单向依赖场景与世界生成层，不反向依赖游戏局 `mw-play`、窗口或图形设备。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod bridge;
mod frontier;
mod hamlet;
mod relief;
mod sampler;

pub use bridge::sample_bridge_columns;
pub use frontier::{silhouette_to_cells, site_label, FrontierLandmarks};
pub use hamlet::{hamlet_cells, HamletLandmarks};
pub use relief::ReliefLandmarks;
pub use sampler::{FarKey, FarSource, FarSources, FarTerrain, HamletClearings, LandSample};

use mw_landmark::Draw;
use mw_scene::voxel::SpaceId;

/// 远景地标一帧产生的撤下编号与绘制更新。
#[derive(Default)]
pub struct LandmarkUpdate {
    /// 本帧要从渲染器撤下的空间编号。
    pub gone: Vec<SpaceId>,
    /// 本帧要上传、更新或隐藏的远景地标绘制项。
    pub draws: Vec<Draw>,
}
