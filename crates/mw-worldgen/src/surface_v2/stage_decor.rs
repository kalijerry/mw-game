//! `surface_biomes_v2` 群系装饰与大气细节阶段。
//!
//! 按 [`FEATURE_REACH`] 邻域调用 [`crate::surface_v2::features`] 放置跨区块结构，
//! 并逐列委派 [`crate::surface_v2::ground_detail`] 放置地面/水面氛围细节。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2_versioned};
use crate::surface_v2::blocks::{slot, SurfaceBlocksV2};
use crate::surface_v2::catalog::{sample_surface_biome, SurfaceBiome};
use crate::surface_v2::features::{
    place_autumn_poplar, place_blossom_tree, place_coral_reef, place_fallen_log,
    place_giant_mushroom, place_mangrove_tree, place_pale_oak, FEATURE_REACH, SALT_AUTUMN_POPLAR,
    SALT_BLOSSOM_TREE, SALT_CORAL, SALT_FALLEN_LOG, SALT_GIANT_SHROOM, SALT_MANGROVE,
    SALT_PALE_OAK,
};
use crate::surface_v2::ground_detail::decorate_column;
use crate::surface_v2::{SURFACE_BIOME_VERSION, SURFACE_DECOR_STAGE_NAME};
use crate::terrain::SEA_LEVEL;

/// 地表群系 `v2` 装饰与自然细节阶段。
#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceDecorStageV2 {
    /// 可选新方块槽位表。
    pub blocks: SurfaceBlocksV2,
}

impl SurfaceDecorStageV2 {
    /// 创建带指定可选方块表的装饰阶段。
    pub const fn new(blocks: SurfaceBlocksV2) -> Self {
        Self { blocks }
    }

    fn apply_features(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy + SIZE < SEA_LEVEL - 16 || oy > 165 {
            return;
        }
        let p = ctx.palette;
        for z in oz - FEATURE_REACH..oz + SIZE + FEATURE_REACH {
            for x in ox - FEATURE_REACH..ox + SIZE + FEATURE_REACH {
                let y = ctx.height.surface(ctx.seed, x, z);
                let biome = sample_surface_biome(ctx.seed, x, z, y);
                let roll = |salt: u32| hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, salt, x, z);
                match biome {
                    SurfaceBiome::WarmCoralSea => {
                        let h = roll(SALT_CORAL);
                        if below(h, 1000) < 28 {
                            place_coral_reef(ctx, &self.blocks, chunk, (x, y, z), h);
                        }
                    }
                    SurfaceBiome::MangroveSwamp if (SEA_LEVEL - 1..=145).contains(&y) => {
                        let h = roll(SALT_MANGROVE);
                        if below(h, 1000) < 18 {
                            place_mangrove_tree(ctx, &self.blocks, chunk, (x, y, z), h);
                        }
                    }
                    SurfaceBiome::BlossomGrove if (SEA_LEVEL + 1..=145).contains(&y) => {
                        let h = roll(SALT_BLOSSOM_TREE);
                        if below(h, 1000) < 22 {
                            place_blossom_tree(ctx, &self.blocks, chunk, (x, y, z), h);
                        }
                    }
                    SurfaceBiome::MushroomIsland if (SEA_LEVEL + 1..=145).contains(&y) => {
                        let h = roll(SALT_GIANT_SHROOM);
                        if below(h, 1000) < 18 {
                            place_giant_mushroom(ctx, &self.blocks, chunk, (x, y, z), h);
                        }
                    }
                    SurfaceBiome::PaleWoodland if (SEA_LEVEL + 1..=145).contains(&y) => {
                        let h = roll(SALT_PALE_OAK);
                        if below(h, 1000) < 16 {
                            place_pale_oak(ctx, &self.blocks, chunk, (x, y, z), h);
                        } else {
                            let lh = roll(SALT_FALLEN_LOG);
                            if below(lh, 1000) < 6 {
                                let log = self.blocks.get_or(slot::LOG_PALE, p);
                                place_fallen_log(ctx, &self.blocks, chunk, (x, y, z), lh, log);
                            }
                        }
                    }
                    SurfaceBiome::AutumnWoodland if (SEA_LEVEL + 1..=145).contains(&y) => {
                        let h = roll(SALT_AUTUMN_POPLAR);
                        if below(h, 1000) < 20 {
                            place_autumn_poplar(ctx, &self.blocks, chunk, (x, y, z), h);
                        } else {
                            let lh = roll(SALT_FALLEN_LOG);
                            if below(lh, 1000) < 7 {
                                place_fallen_log(ctx, &self.blocks, chunk, (x, y, z), lh, p.log);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

impl Stage for SurfaceDecorStageV2 {
    fn name(&self) -> &'static str {
        SURFACE_DECOR_STAGE_NAME
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        self.apply_features(ctx, chunk);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let h = ctx.height.surface(ctx.seed, x, z);
                if oy + SIZE <= h || oy > h.max(SEA_LEVEL) + 12 {
                    continue;
                }
                let biome = sample_surface_biome(ctx.seed, x, z, h);
                decorate_column(ctx, &self.blocks, chunk, (x, h, z), biome);
            }
        }
    }
}
