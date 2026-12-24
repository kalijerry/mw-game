//! 从 `fault_ore_hook` 拆出：`new`、`apply_coupled_with_mask`、`apply_with_mask` 等。

use super::*;

impl Stage for FaultOreBoostStage {
    fn name(&self) -> &'static str {
        "fault-ore-boost"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        self.apply_with_mask(ctx, None, chunk);
    }
}

impl FaultOreBoostStage {
    /// 创建默认的断层富矿壁强化阶段。
    pub const fn new() -> Self {
        Self
    }

    /// 在 `v2` 矿脉耦合模式下委托至 [`crate::vein_fault::apply_fault_veins`]。
    pub fn apply_coupled_with_mask(
        &self,
        ctx: &GenCtx,
        mask: Option<&CaveMask>,
        chunk: &mut dyn ChunkAccess,
    ) {
        crate::vein_fault::apply_fault_veins(ctx, mask, chunk);
    }

    /// 在给定可选 [`CaveMask`] 约束下执行富矿壁强化，严格跳过保护格与封壳格。
    pub fn apply_with_mask(
        &self,
        ctx: &GenCtx,
        mask: Option<&CaveMask>,
        chunk: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = chunk.origin();
        let faults = faults_in_aabb(
            ctx.seed,
            ox,
            oy,
            oz,
            ox + SIZE - 1,
            oy + SIZE - 1,
            oz + SIZE - 1,
        );
        if faults.is_empty() {
            return;
        }
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let surf = ctx.height.surface(ctx.seed, x, z);
                let (y0, y1) = (
                    oy.max(A4_Y_MIN),
                    (oy + SIZE - 1).min(A4_Y_MAX).min(surf - 4),
                );
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                for y in y0..=y1 {
                    let ly = (y - oy) as usize;
                    if mask.is_some_and(|m| m.is_protected(lx, ly, lz)) {
                        continue;
                    }
                    let Some(cur) = chunk.get(x, y, z) else {
                        continue;
                    };
                    if cur == p.air || cur == p.water || !is_ore_host(p, cur) {
                        continue;
                    }
                    let hit = faults.iter().find(|fp| {
                        fp.strike_t(x, z).abs() <= fp.half_len
                            && (fp.half_w..=fp.half_w + A4_ORE_WALL_DEPTH)
                                .contains(&fp.signed_distance(ctx.seed, x, y, z).abs())
                    });
                    if let Some(fp) = hit {
                        let h =
                            hash3_versioned(FAULT_VERSION, ctx.seed, SALT_A4_ORE_BOOST, x, y, z);
                        if below(h, 100) < fp.boost_percent(ctx.seed) {
                            chunk.set(x, y, z, p.ore[below(h.rotate_left(19), 8) as usize]);
                        }
                    }
                }
            }
        }
    }
}
