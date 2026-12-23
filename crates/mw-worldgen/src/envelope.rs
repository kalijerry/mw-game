//! 双层远景高度包络契约（v2 基础骨架）。
//!
//! 兼容现有 [`crate::stages::top_of_column`] 与 [`crate::stages::bed_of_column`]，
//! 以无堆分配纯函数返回主地表顶面、可选 3D 石桥/拱门包络与大尺度下切可见高度提示。
//! 小口径横向洞口保持 `carve_hint = None`，避免远景粗网格出现撕裂。

use crate::generator::GenCtx;
use crate::hash::LEGACY_GENERATOR_VERSION;
use crate::portals::for_each_portal_in_rect;
use crate::stages::top_of_column;
use mw_world::BlockId;

/// 单列双层远景高度包络（零堆分配、可 Copy）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnEnvelope {
    /// 主地表 / 台地 / 水面或冰面的顶面 `(y, 方块编号)`。
    pub base_top: (i64, BlockId),
    /// 可选 3D 天生石桥或海蚀拱门的 `(下缘 y, 上缘 y, 方块编号)` 包络。
    pub bridge_span: Option<(i64, i64, BlockId)>,
    /// 大尺度天坑（`drops_far_height = true`）、窄峡或火山口的底部可见高度提示。
    pub carve_hint: Option<i64>,
}

/// 查询 `(x, z)` 处的双层远景高度包络（纯函数、无堆分配）。
///
/// - v1 生成器路径直接返回 `base_top = top_of_column(ctx, x, z)`，其余字段为 `None`；
/// - v2 生成器路径额外检查覆盖该列且 `drops_far_height = true` 的共享入口契约。
pub fn column_envelope(ctx: &GenCtx, x: i64, z: i64) -> ColumnEnvelope {
    let base_top = top_of_column(ctx, x, z);
    if ctx.version <= LEGACY_GENERATOR_VERSION {
        return ColumnEnvelope {
            base_top,
            bridge_span: None,
            carve_hint: None,
        };
    }

    let mut carve_hint: Option<i64> = None;
    for_each_portal_in_rect(ctx, x, z, x, z, |spec| {
        if !spec.drops_far_height {
            return;
        }
        let dx = x - spec.anchor.0;
        let dz = z - spec.anchor.2;
        let r = i64::from(spec.radius);
        if dx * dx + dz * dz <= r * r && spec.throat_bottom < base_top.0 {
            carve_hint = Some(match carve_hint {
                Some(prev) => prev.min(spec.throat_bottom),
                None => spec.throat_bottom,
            });
        }
    });

    ColumnEnvelope {
        base_top,
        bridge_span: None,
        carve_hint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portals::portals_in_rect;
    use crate::{Palette, WorldGen};
    use mw_world::Registry;

    #[test]
    fn v1_envelope_matches_top_of_column_with_no_bridge_or_carve() {
        let palette = Palette::register(&mut Registry::new()).unwrap();
        let g = WorldGen::standard_v1(42, palette);
        let ctx = g.ctx();
        for (x, z) in [(0, 0), (-300, 500), (1200, -900)] {
            let env = column_envelope(&ctx, x, z);
            assert_eq!(env.base_top, top_of_column(&ctx, x, z));
            assert_eq!(env.bridge_span, None);
            assert_eq!(env.carve_hint, None);
        }
    }

    #[test]
    fn v2_envelope_hints_only_drops_far_height_portals() {
        let palette = Palette::register(&mut Registry::new()).unwrap();
        let g = WorldGen::standard_v2(17, palette);
        let ctx = g.ctx();
        let portals = portals_in_rect(&ctx, -1600, -1600, 1600, 1600);
        for spec in portals {
            let (x, _, z) = spec.anchor;
            let env = column_envelope(&ctx, x, z);
            assert_eq!(env.base_top, top_of_column(&ctx, x, z));
            if spec.drops_far_height {
                assert!(env.carve_hint.is_some_and(|y| y < env.base_top.0));
            }
        }
    }
}
