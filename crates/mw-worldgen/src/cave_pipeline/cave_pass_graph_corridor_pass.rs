//! 从 `cave_pipeline` 拆出：`cave_pass_graph_corridor_pass`、`standard`、`new` 等。

use super::*;

impl CavePass for GraphCorridorPass {
    fn name(&self) -> &'static str {
        "cave-graph-4a"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        zone: ZoneParams,
        _: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = chunk.origin();
        let s = ctx.seed;
        let edges = edges_for_aabb(s, ox, oy, oz, ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1);
        let warp = (!edges.is_empty()).then(|| WARP_LAYER.block3(s, [ox, oy, oz]));
        let (ma_b, mb_b) = (
            MINOR_A_LAYER.block3(s, [ox, oy, oz]),
            MINOR_B_LAYER.block3(s, [ox, oy, oz]),
        );
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                let surf = ctx.height.surface(s, x, z);
                let unlock = self.portals.roof_unlock_y(ctx, x, z);
                let (y0, y1) = (
                    oy.max(MIN_CARVE_Y),
                    unlock
                        .map_or(surf - ROOF_MARGIN, |_| surf)
                        .min(oy + SIZE - 1),
                );
                if y0 > y1 {
                    continue;
                }
                let (wc, ma, mb) = (
                    warp.as_ref().map(|w| w.column(x, z)),
                    ma_b.column(x, z),
                    mb_b.column(x, z),
                );
                for y in y0..=y1 {
                    let ly = (y - oy) as usize;
                    if (y > surf - ROOF_MARGIN && unlock.is_none_or(|u| y < u))
                        || mask.is_protected(lx, ly, lz)
                    {
                        continue;
                    }
                    let w = wc.as_ref().map_or(0, |c| c.at(y));
                    let kind = if edges
                        .iter()
                        .any(|(r, pts)| point_in_corridor(&r.edge, pts, x, y, z, w))
                    {
                        Some(CaveKind::SpineEdge)
                    } else if minor_tunnel_open(y, zone_at(surf, y, zone), ma.at(y), mb.at(y)) {
                        Some(CaveKind::MinorTunnel)
                    } else {
                        None
                    };
                    if let Some(k) = kind {
                        let prev = mask.kind(lx, ly, lz);
                        mask.set_kind_if_higher(lx, ly, lz, k);
                        if prev != mask.kind(lx, ly, lz)
                            && chunk.get(x, y, z).is_some_and(|b| ctx.palette.is_rock(b))
                        {
                            chunk.set(x, y, z, ctx.palette.air);
                        }
                    }
                }
            }
        }
        let _ = harden_chunk_bottom(ctx, self.portals.as_ref(), zone, chunk);
    }
}

impl Stage for CaveStageV2 {
    fn name(&self) -> &'static str {
        "cave-v2"
    }
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let _ = self.run_with_mask(ctx, chunk);
    }
}

impl CaveStageV2 {
    /// 以默认 `4a` 槽位构建 [`CaveStageV2`]。
    pub fn standard(blocks: CaveBlocksV2, portals: Arc<dyn PortalSource>) -> Self {
        Self {
            pipeline: CavePipelineSlots::standard(blocks, Arc::clone(&portals)).build(),
            portals,
        }
    }

    /// 以 `4a` 主干与 `6a` 六大特色洞穴生态构建 [`CaveStageV2`]。
    pub fn standard_with_ecology(
        blocks: CaveBlocksV2,
        eco: crate::cave_ecology_blocks::CaveEcologyBlocks,
        portals: Arc<dyn PortalSource>,
    ) -> Self {
        Self {
            pipeline: CavePipelineSlots::standard_with_ecology(blocks, eco, Arc::clone(&portals))
                .build(),
            portals,
        }
    }

    /// 包装自定义槽位装配得到的 [`CavePipelineV2`]。
    pub fn new(pipeline: CavePipelineV2, portals: Arc<dyn PortalSource>) -> Self {
        Self { pipeline, portals }
    }

    /// 执行全部子阶段与底面重力托底，返回最终栈内 [`CaveMask`]。
    pub fn run_with_mask(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) -> CaveMask {
        let (ox, _, oz) = chunk.origin();
        let zone = ZoneParams::sample(ctx.seed, ox + SIZE / 2, oz + SIZE / 2);
        let mask = self.pipeline.run_passes(ctx, chunk);
        let _ = harden_chunk_bottom(ctx, self.portals.as_ref(), zone, chunk);
        mask
    }
}
