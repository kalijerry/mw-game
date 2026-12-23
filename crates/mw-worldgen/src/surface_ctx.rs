//! `v2` 地表阶段只读上下文、遗迹避让接口与 `WorldGen::standard_v2` 骨架入口。

use crate::access::ChunkAccess;
use crate::generator::{GenCtx, WorldGen};
use crate::palette::Palette;
use crate::portals::PortalSource;
use crate::province::ProvinceSource;

/// 遗迹或保护区域的只读避让掩码（装配层可注入外部实现，避免生成器依赖上层模块）。
pub trait ExclusionMask: Send + Sync {
    /// 判断以 `(x, z)` 为中心、半径 `radius` 的范围是否需要避让地表改造。
    fn excludes_surface(&self, x: i64, z: i64, radius: i64) -> bool;
}

/// 不排除任何位置的默认避让掩码。
#[derive(Clone, Copy, Debug, Default)]
pub struct NoExclusion;

impl ExclusionMask for NoExclusion {
    fn excludes_surface(&self, _x: i64, _z: i64, _radius: i64) -> bool {
        false
    }
}

/// `v2` 地表阶段看到的只读上下文，不向 [`GenCtx`] 增加必填字段。
pub struct SurfaceCtx<'a> {
    /// 基础 `v1` 生成上下文。
    pub gen: &'a GenCtx<'a>,
    /// 地貌省只读查询。
    pub provinces: &'a dyn ProvinceSource,
    /// 地表入口只读查询。
    pub portals: &'a dyn PortalSource,
    /// 外部避让掩码查询。
    pub exclusions: &'a dyn ExclusionMask,
}

/// `v2` 地表生成阶段接口。实现必须是坐标的纯函数。
pub trait StageV2: Send + Sync {
    /// 返回阶段名称，便于装配顺序检查与调试。
    fn name(&self) -> &'static str;
    /// 在只读 [`SurfaceCtx`] 上将阶段结果写入 `chunk`。
    fn apply_v2(&self, ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess);
}

impl WorldGen {
    /// 构建生成器 `v2` 骨架入口。
    ///
    /// 当前阶段链保持与 `v1` 一致，后续波次在此按顺序挂载 `StageV2` 地表与入口阶段。
    pub fn standard_v2(seed: i64, palette: Palette) -> Self {
        Self::standard(seed, palette)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Slab;
    use crate::portals::NoPortals;
    use crate::province::DefaultProvinces;
    use mw_world::{ChunkPos, Registry, AIR};

    struct ProbeStage;

    impl StageV2 for ProbeStage {
        fn name(&self) -> &'static str {
            "probe-v2"
        }

        fn apply_v2(&self, ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
            let (ox, oy, oz) = chunk.origin();
            if !ctx.exclusions.excludes_surface(ox, oz, 8) {
                let _ = ctx.provinces.chunk_mask(ctx.gen.seed, ox, oz);
                let _ = ctx.portals.roof_unlock_y(ctx.gen, ox, oz);
                chunk.set(ox, oy, oz, ctx.gen.palette.stone);
            }
        }
    }

    #[test]
    fn surface_ctx_and_stage_v2_compose_without_changing_gen_ctx() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let gen = WorldGen::standard_v2(99, palette);
        let gctx = gen.ctx();
        let provinces = DefaultProvinces;
        let portals = NoPortals;
        let exclusions = NoExclusion;
        let sctx = SurfaceCtx {
            gen: &gctx,
            provinces: &provinces,
            portals: &portals,
            exclusions: &exclusions,
        };
        let mut slab = Slab::new(ChunkPos::new(0, 0, 0), AIR);
        let stage = ProbeStage;
        assert_eq!(stage.name(), "probe-v2");
        stage.apply_v2(&sctx, &mut slab);
        assert_eq!(slab.get(0, 0, 0), Some(gctx.palette.stone));
    }
}
