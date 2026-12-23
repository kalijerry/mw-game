//! 远景双层高度包络：零堆分配、不生成区块，兼容 `top_of_column` 与 `bed_of_column`。

use crate::generator::GenCtx;
use crate::stages::{bed_of_column, top_of_column};
use crate::surface_ctx::SurfaceCtx;
use mw_world::BlockId;

/// 某列的远景高度包络，供远景网格与后续 `v2` 桥洞/洞口渲染消费。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnEnvelope {
    /// 从高处向下看到的基准顶面 `(y, 方块)`。
    pub base_top: (i64, BlockId),
    /// 可选的悬跨结构区间 `(底 y, 顶 y, 方块)`。
    pub bridge_span: Option<(i64, i64, BlockId)>,
    /// 可选的顶盖解封高度提示（对应地表洞口/天坑）。
    pub carve_hint: Option<i64>,
    /// 可选的水色覆盖下标。
    pub water_tone_override: Option<u8>,
}

/// 计算 `v1` 列的远景高度包络（零堆分配、不生成区块）。
///
/// 返回的 `base_top` 与 [`top_of_column`] 完全一致，其余 `v2` 扩展字段置空。
pub fn column_envelope(ctx: &GenCtx, x: i64, z: i64) -> ColumnEnvelope {
    ColumnEnvelope {
        base_top: top_of_column(ctx, x, z),
        bridge_span: None,
        carve_hint: None,
        water_tone_override: None,
    }
}

/// 查询某列的水底地面 `(y, 方块)`，与 [`bed_of_column`] 一致。
pub fn envelope_bed(ctx: &GenCtx, x: i64, z: i64) -> (i64, BlockId) {
    bed_of_column(ctx, x, z)
}

/// 在只读地表上下文上计算远景高度包络，并写入入口顶盖解封提示。
pub fn column_envelope_v2(ctx: &SurfaceCtx, x: i64, z: i64) -> ColumnEnvelope {
    let mut env = column_envelope(ctx.gen, x, z);
    env.carve_hint = ctx.portals.roof_unlock_y(ctx.gen, x, z);
    env
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Palette;
    use crate::portals::NoPortals;
    use crate::province::DefaultProvinces;
    use crate::surface_ctx::NoExclusion;
    use crate::WorldGen;
    use mw_world::Registry;

    #[test]
    fn column_envelope_matches_v1_top_and_bed() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let gen = WorldGen::standard(42, palette);
        let ctx = gen.ctx();
        let provinces = DefaultProvinces;
        let portals = NoPortals;
        let exclusions = NoExclusion;
        let sctx = SurfaceCtx {
            gen: &ctx,
            provinces: &provinces,
            portals: &portals,
            exclusions: &exclusions,
        };
        for (x, z) in [(0, 0), (-128, 64), (900, -1300), (-2048, 711)] {
            let env = column_envelope(&ctx, x, z);
            assert_eq!(env.base_top, top_of_column(&ctx, x, z));
            assert_eq!(env.bridge_span, None);
            assert_eq!(env.carve_hint, None);
            assert_eq!(env.water_tone_override, None);
            assert_eq!(envelope_bed(&ctx, x, z), bed_of_column(&ctx, x, z));
            assert_eq!(column_envelope_v2(&sctx, x, z), env);
        }
    }
}
