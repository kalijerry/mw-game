//! 射线隔离：放射线的工位周围一圈内不能有别的工位，否则它停着。
//!
//! 按两台设备占地之间空着的格数算，取三个方向里最大的那个，只由方块位置决定。
//! 配套组件（铅屏、控制柜）不算工位。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockId, BlockPos, Coord};

use crate::catalog::{Catalog, Part};

/// 放射线工位和别的工位之间至少要空出的格数。
pub const CLEARANCE: Coord = 4;

/// 周围有别的工位的放射线工位。
pub(crate) fn exposed(
    catalog: &Catalog,
    pieces: &BTreeMap<BlockPos, BlockId>,
) -> BTreeSet<BlockPos> {
    let devices: Vec<_> = pieces
        .iter()
        .filter_map(|(&p, b)| match catalog.part(*b) {
            Some(Part::Device(i)) => {
                let span = catalog.spans.get(b).copied().unwrap_or_default();
                let home = [p.x, p.y, p.z];
                let min = [0, 1, 2].map(|i| home[i] + span.min[i]);
                let max = [0, 1, 2].map(|i| home[i] + span.max[i]);
                Some((p, min, max, catalog.isolated.contains(&i)))
            }
            _ => None,
        })
        .collect();
    let gap = |a: &(_, [Coord; 3], [Coord; 3], _), b: &(_, [Coord; 3], [Coord; 3], _)| {
        let axis = |i: usize| (b.1[i] - a.2[i] - 1).max(a.1[i] - b.2[i] - 1);
        (0..3).map(axis).max().unwrap_or(0)
    };
    devices
        .iter()
        .filter(|a| a.3)
        .filter(|a| devices.iter().any(|b| b.0 != a.0 && gap(a, b) < CLEARANCE))
        .map(|a| a.0)
        .collect()
}
