//! 从单列高度包络提取中景桥跨，不加载区块。

use mw_world::{BlockId, BlockPos, Coord};
use mw_worldgen::envelope::ColumnEnvelope;
use mw_worldgen::landforms::bridge3d::{bridge_in_cell, sample_axis, CELL_BRIDGE, REACH_BRIDGE};
use mw_worldgen::surface_ctx::SurfaceCtx;
use std::collections::BTreeSet;

/// 在闭区间 `[min, max]` 内对石桥候选列读取真实包络。
///
/// 地貌查询只用于缩小取样范围。返回的底格、含顶高度和材质全部来自
/// `envelope`，没有桥跨的列不产生几何。
pub fn sample_bridge_columns(
    ctx: &SurfaceCtx<'_>,
    min: [Coord; 2],
    max: [Coord; 2],
    mut envelope: impl FnMut(Coord, Coord) -> ColumnEnvelope,
) -> Vec<(BlockPos, Coord, BlockId)> {
    if min[0] > max[0] || min[1] > max[1] {
        return Vec::new();
    }
    let cells = |axis: usize| {
        (min[axis] - REACH_BRIDGE).div_euclid(CELL_BRIDGE)
            ..=(max[axis] + REACH_BRIDGE).div_euclid(CELL_BRIDGE)
    };
    let mut candidates = BTreeSet::new();
    for cz in cells(1) {
        for cx in cells(0) {
            let Some(bridge) = bridge_in_cell(ctx, cx, cz) else {
                continue;
            };
            // 每个轴点只算一次；沿截面的水平投影逐行取候选，最终上下缘由包络决定。
            for t in 0..=32 {
                let ((x, _, z), radius) = sample_axis(&bridge, t);
                let squared = 2 * radius * radius;
                let reach = squared.isqrt();
                for row in (z - reach).max(min[1])..=(z + reach).min(max[1]) {
                    let width = (squared - (row - z).pow(2)).isqrt();
                    for col in (x - width).max(min[0])..=(x + width).min(max[0]) {
                        candidates.insert((col, row));
                    }
                }
            }
        }
    }
    candidates
        .into_iter()
        .filter_map(|(x, z)| {
            let (bottom, top, material) = envelope(x, z).bridge_span?;
            (bottom <= top).then_some((BlockPos::new(x, bottom, z), top, material))
        })
        .collect()
}
