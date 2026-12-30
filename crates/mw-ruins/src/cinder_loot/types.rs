//! 炽隙维度远古残骸深层分布高度带定义与默认权重表。

use mw_world::Coord;

/// 远古残骸深层分布高度带。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebrisBand {
    /// 高度带下界 Y 坐标（含）。
    pub min_y: Coord,
    /// 高度带上界 Y 坐标（含）。
    pub max_y: Coord,
    /// 高度带抽取权重。
    pub weight: u32,
    /// 单条矿脉最小方块数。
    pub vein_min: u32,
    /// 单条矿脉最大方块数。
    pub vein_max: u32,
}

/// 深层峰值集中于 Y=8..=22，中层与高层呈递减分布。
pub const ANCIENT_DEBRIS_BANDS: [DebrisBand; 3] = [
    DebrisBand {
        min_y: 8,
        max_y: 22,
        weight: 600,
        vein_min: 1,
        vein_max: 3,
    },
    DebrisBand {
        min_y: 23,
        max_y: 64,
        weight: 280,
        vein_min: 1,
        vein_max: 2,
    },
    DebrisBand {
        min_y: 65,
        max_y: 119,
        weight: 120,
        vein_min: 1,
        vein_max: 1,
    },
];
