//! 一个维度里没做完的工程：飞行机任务和一键搭建。
//!
//! 另有“走开后继续施工”的开关。

use mw_crew::Crew;
use mw_world::BlockId;
use std::collections::HashSet;

/// 一个维度的工程。
pub(crate) struct Works {
    /// 指挥台的工程单位。
    pub(crate) crew: Crew,
    /// 它们放置时用的方块。
    pub(crate) material: Option<BlockId>,
    /// 进行中的多方块一键搭建。
    #[cfg(feature = "factory")]
    pub(crate) mega: Option<crate::megabuild::Mega>,
    /// 走开后是否继续施工。
    pub(crate) keep: bool,
    /// 现在为工地留住的区块，和离下次重挑还有多久；不存盘。
    pub(crate) held: HashSet<mw_world::ChunkPos>,
    pub(crate) held_ms: u32,
}

impl Default for Works {
    fn default() -> Self {
        Self {
            crew: Crew::default(),
            material: None,
            #[cfg(feature = "factory")]
            mega: None,
            keep: true,
            held: HashSet::new(),
            held_ms: 0,
        }
    }
}

impl Works {}
