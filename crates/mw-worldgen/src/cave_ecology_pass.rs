//! 六大地下特色洞穴生态（繁茂、钟乳、晶洞、深暗、硫磺、冰晶）的 `Decor6a` 精修阶段。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEF4..=0xEF5`），全程整数运算，
//! 无可选方块时通过 [`CaveEcologyBlocks`] 平滑回退至基础调色板方块。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_ecology_blocks::CaveEcologyBlocks;
use crate::cave_ecology_city::apply_ancient_city;
use crate::cave_ecology_dress::dress_cell;
pub use crate::cave_ecology_dress::{ICICLE_MAX_LEN, SALT_ECOLOGY_DECOR, SALT_ECOLOGY_POOL};
use crate::cave_flora::is_cold_biome;
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_micro::CaveMicroPass;
use crate::cave_zones::{cave_biome_at, CaveBiome, ZoneParams};
use crate::generator::{GenCtx, Stage};
use crate::palette::Palette;
use crate::v2_dispatch::{CaveBlocksV2, CavePass};

/// 探测上方是否存在水体或熔岩水源（供钟乳石缓慢滴落表现与规则消费）。
pub fn drip_source_above(
    chunk: &dyn ChunkAccess,
    p: &Palette,
    x: i64,
    y: i64,
    z: i64,
) -> Option<bool> {
    let ceil = chunk.get(x, y + 1, z)?;
    if ceil == p.air || ceil == p.water || ceil == p.lava.source {
        return None;
    }
    match chunk.get(x, y + 2, z)? {
        b if b == p.water => Some(false),
        b if b == p.lava.source => Some(true),
        _ => None,
    }
}

/// 六大特色洞穴生态精修子阶段（含深暗古城雕刻）。
#[derive(Clone, Copy, Debug, Default)]
pub struct CaveEcologyPass {
    /// 可选生态方块表；缺失时平滑回退至基础方块。
    pub eco: CaveEcologyBlocks,
}

impl CaveEcologyPass {
    /// 创建带指定生态方块表的精修子阶段。
    pub const fn new(eco: CaveEcologyBlocks) -> Self {
        Self { eco }
    }
}

impl CavePass for CaveEcologyPass {
    fn name(&self) -> &'static str {
        "cave-ecology-6a"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        zone: ZoneParams,
        _bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        apply_ancient_city(ctx, &self.eco, mask, chunk);
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        let skip = CaveMask::FLAG_FLOODED | CaveMask::FLAG_LAVA;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let surf = ctx.height.surface(ctx.seed, x, z);
                let cold = is_cold_biome(ctx.climate.biome(ctx.seed, x, z));
                let lz = (z - oz) as usize;
                let lx = (x - ox) as usize;
                for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                    let ly = (y - oy) as usize;
                    let kind = mask.kind(lx, ly, lz);
                    if kind == CaveKind::Solid
                        || mask.is_protected(lx, ly, lz)
                        || mask.flags(lx, ly, lz) & skip != 0
                        || chunk.get(x, y, z) != Some(p.air)
                    {
                        continue;
                    }
                    let biome = if kind == CaveKind::A8Geode {
                        CaveBiome::Geode
                    } else {
                        cave_biome_at(ctx.seed, cold, surf, y, zone, x, z)
                    };
                    dress_cell(ctx.seed, p, &self.eco, chunk, biome, (x, y, z));
                }
            }
        }
    }
}

/// 组合微结构精修与六大洞穴生态的 `Decor6a` 子阶段。
#[derive(Clone, Copy, Debug, Default)]
pub struct DecorEcologyPass {
    micro: CaveMicroPass,
    ecology: CaveEcologyPass,
}

impl DecorEcologyPass {
    /// 创建组合 `6a` 子阶段。
    pub const fn new(eco: CaveEcologyBlocks) -> Self {
        Self {
            micro: CaveMicroPass::new(),
            ecology: CaveEcologyPass::new(eco),
        }
    }
}

impl CavePass for DecorEcologyPass {
    fn name(&self) -> &'static str {
        "cave-decor-ecology-6a"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        zone: ZoneParams,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        self.micro.apply_pass(ctx, zone, bl, mask, chunk);
        self.ecology.apply_pass(ctx, zone, bl, mask, chunk);
    }
}

/// 独立 [`Stage`] 包装：可在任意生成序列中按区块运行六大生态精修（基于现有空气洞穴）。
#[derive(Clone, Copy, Debug, Default)]
pub struct CaveEcologyStage {
    /// 可选生态方块表。
    pub eco: CaveEcologyBlocks,
}

impl CaveEcologyStage {
    /// 创建独立生态精修阶段。
    pub const fn new(eco: CaveEcologyBlocks) -> Self {
        Self { eco }
    }
}

impl Stage for CaveEcologyStage {
    fn name(&self) -> &'static str {
        "cave-ecology"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let zone = ZoneParams::sample(ctx.seed, ox + SIZE / 2, oz + SIZE / 2);
        let mut mask = CaveMask::empty();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let surf = ctx.height.surface(ctx.seed, x, z);
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                    if chunk.get(x, y, z) == Some(ctx.palette.air) {
                        mask.set_kind(lx, (y - oy) as usize, lz, CaveKind::MinorTunnel);
                    }
                }
            }
        }
        CaveEcologyPass::new(self.eco).apply_pass(
            ctx,
            zone,
            &CaveBlocksV2::default(),
            &mut mask,
            chunk,
        );
    }
}
