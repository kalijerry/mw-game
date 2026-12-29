//! `surface_biomes_v2` 地形表层覆写阶段。
//!
//! 负责为新增地表群系覆写表土、沙滩/石岸、沙漠沙丘、恶地陶瓦分层岩带、
//! 沼泽泥泞、蘑菇菌岛菌丝草皮、苍白苔藓以及冰海冰山（跨区块单元一致）。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2_versioned};
use crate::land::Surface;
use crate::palette::{BlockId, Palette};
use crate::smooth_noise::{value2_q12_subblock, SCALE, SUB_SCALE};
use crate::surface_v2::blocks::{slot, SurfaceBlocksV2};
use crate::surface_v2::catalog::{sample_surface_biome, SurfaceBiome};
use crate::surface_v2::{SURFACE_BIOME_STAGE_NAME, SURFACE_BIOME_VERSION};
use crate::terrain::SEA_LEVEL;
use mw_world::Coord;

/// 沙漠沙丘起伏盐值。
pub(crate) const SALT_DUNE: u32 = 0xF47;
/// 恶地陶瓦条带抖动盐值。
pub(crate) const SALT_STRATA: u32 = 0xF48;
/// 冰山单元网格盐值。
pub(crate) const SALT_ICEBERG: u32 = 0xF50;
/// 珊瑚底斑块盐值。
pub(crate) const SALT_CORAL_BED: u32 = 0xF5A;

/// 冰山单元边长（格）与扫描半径。
const ICEBERG_CELL: Coord = 32;
const ICEBERG_REACH: Coord = 8;

/// 地表群系 `v2` 地形覆写阶段。
#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceBiomeStageV2 {
    /// 可选新方块槽位表。
    pub blocks: SurfaceBlocksV2,
}

impl SurfaceBiomeStageV2 {
    /// 创建带指定可选方块表的地表覆写阶段。
    pub const fn new(blocks: SurfaceBlocksV2) -> Self {
        Self { blocks }
    }

    fn terracotta_band(&self, p: &Palette, y: Coord, warp: i64) -> BlockId {
        let band = (y + warp).rem_euclid(12);
        match band {
            0..=2 | 7 => self.blocks.get_or(slot::TERRACOTTA_RED, p),
            3..=5 | 10 => self.blocks.get_or(slot::TERRACOTTA_OCHRE, p),
            6 | 8..=9 => self.blocks.get_or(slot::TERRACOTTA_UMBER, p),
            _ => p.red_sand,
        }
    }

    fn apply_column(
        &self,
        ctx: &GenCtx,
        chunk: &mut dyn ChunkAccess,
        x: Coord,
        z: Coord,
        oy: Coord,
    ) {
        let p = ctx.palette;
        let h = ctx.height.surface(ctx.seed, x, z);
        if oy + SIZE <= h - 6 || oy > h.max(SEA_LEVEL) + 4 {
            return;
        }
        let biome = sample_surface_biome(ctx.seed, x, z, h);
        let warp = (value2_q12_subblock(
            SURFACE_BIOME_VERSION,
            ctx.seed,
            SALT_STRATA,
            48,
            3,
            i128::from(x) * SUB_SCALE,
            i128::from(z) * SUB_SCALE,
        ) + SCALE / 2)
            .div_euclid(SCALE);

        let (top, sub) = match biome {
            SurfaceBiome::WarmCoralSea => {
                let bed_h = hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, SALT_CORAL_BED, x, z);
                let live = below(bed_h, 5) < 2;
                let bed = if live && h <= SEA_LEVEL - 2 {
                    self.blocks.get_or(slot::CORAL_LIVE, p)
                } else {
                    p.sand
                };
                (bed, p.sand)
            }
            SurfaceBiome::ShallowOcean => (p.sand, p.gravel),
            SurfaceBiome::DeepOcean => (p.gravel, p.decor.deep_stone),
            SurfaceBiome::FrozenOcean => {
                if oy <= SEA_LEVEL && oy + SIZE > SEA_LEVEL {
                    chunk.set(x, SEA_LEVEL, z, p.decor.ice);
                }
                (p.gravel, p.stone)
            }
            SurfaceBiome::Beach => (p.sand, p.sand),
            SurfaceBiome::StoneShore => (p.stone, p.gravel),
            SurfaceBiome::Desert => {
                let dune = value2_q12_subblock(
                    SURFACE_BIOME_VERSION,
                    ctx.seed,
                    SALT_DUNE,
                    24,
                    2,
                    i128::from(x) * SUB_SCALE,
                    i128::from(z) * SUB_SCALE,
                );
                let top = if dune > SCALE / 2 { p.sand } else { p.red_sand };
                (top, p.decor.sandstone)
            }
            SurfaceBiome::Savanna => (p.land.surface(Surface::DrySteppe), p.dirt),
            SurfaceBiome::Jungle | SurfaceBiome::BambooJungle => {
                (p.land.surface(Surface::Rain), p.land.topsoil_loam)
            }
            SurfaceBiome::Swamp => (p.land.surface(Surface::Wetland), p.decor.silt),
            SurfaceBiome::MangroveSwamp => (
                self.blocks.get_or(slot::MUD_BLOCK, p),
                self.blocks.get_or(slot::MUD_BLOCK, p),
            ),
            SurfaceBiome::Badlands => (
                self.terracotta_band(p, h, warp),
                self.terracotta_band(p, h - 1, warp),
            ),
            SurfaceBiome::BlossomGrove => (p.land.surface(Surface::Blossom), p.land.topsoil_loam),
            SurfaceBiome::MushroomIsland => (self.blocks.get_or(slot::MYCELIUM_TURF, p), p.dirt),
            SurfaceBiome::PaleWoodland => (self.blocks.get_or(slot::PALE_MOSS, p), p.dirt),
            SurfaceBiome::AutumnWoodland => (p.land.surface(Surface::Golden), p.land.topsoil_loam),
        };

        for y in oy.max(h - 5)..(oy + SIZE).min(h + 1) {
            if y < 1 {
                continue;
            }
            let block = if biome == SurfaceBiome::Badlands {
                self.terracotta_band(p, y, warp)
            } else if y == h {
                top
            } else {
                sub
            };
            if chunk
                .get(x, y, z)
                .is_some_and(|c| c != p.water && c != p.air)
            {
                chunk.set(x, y, z, block);
            }
        }
    }

    fn apply_icebergs(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy + SIZE <= SEA_LEVEL - 4 || oy > SEA_LEVEL + 16 {
            return;
        }
        let p = ctx.palette;
        let packed = self.blocks.pack_ice_or(p);
        let gx0 = (ox - ICEBERG_REACH).div_euclid(ICEBERG_CELL);
        let gx1 = (ox + SIZE + ICEBERG_REACH).div_euclid(ICEBERG_CELL);
        let gz0 = (oz - ICEBERG_REACH).div_euclid(ICEBERG_CELL);
        let gz1 = (oz + SIZE + ICEBERG_REACH).div_euclid(ICEBERG_CELL);

        for gz in gz0..=gz1 {
            for gx in gx0..=gx1 {
                let h = hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, SALT_ICEBERG, gx, gz);
                if below(h, 100) >= 35 {
                    continue;
                }
                let cx = gx * ICEBERG_CELL + below(h.rotate_left(11), ICEBERG_CELL as u64) as Coord;
                let cz = gz * ICEBERG_CELL + below(h.rotate_left(29), ICEBERG_CELL as u64) as Coord;
                let floor_y = ctx.height.surface(ctx.seed, cx, cz);
                if sample_surface_biome(ctx.seed, cx, cz, floor_y) != SurfaceBiome::FrozenOcean {
                    continue;
                }
                let rad = 3 + below(h.rotate_left(41), 4) as Coord;
                let peak = 4 + below(h.rotate_left(53), 9) as Coord;
                for z in oz.max(cz - rad)..(oz + SIZE).min(cz + rad + 1) {
                    for x in ox.max(cx - rad)..(ox + SIZE).min(cx + rad + 1) {
                        let d2 = (x - cx) * (x - cx) + (z - cz) * (z - cz);
                        if d2 > rad * rad {
                            continue;
                        }
                        let drop = d2 * peak / (rad * rad).max(1);
                        let top_y = SEA_LEVEL + peak - drop;
                        let bot_y = SEA_LEVEL - (rad - 1 - drop / 2).max(1);
                        for y in oy.max(bot_y)..(oy + SIZE).min(top_y + 1) {
                            let block = if y == top_y && top_y > SEA_LEVEL + 2 {
                                p.snow
                            } else {
                                packed
                            };
                            chunk.set(x, y, z, block);
                        }
                    }
                }
            }
        }
    }
}

impl Stage for SurfaceBiomeStageV2 {
    fn name(&self) -> &'static str {
        SURFACE_BIOME_STAGE_NAME
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                self.apply_column(ctx, chunk, x, z, oy);
            }
        }
        self.apply_icebergs(ctx, chunk);
    }
}

/// 替代 `v1` 树木阶段：仅在适合兼容旧树的群系中保留旧树木。
pub struct FilteredV1TreeStage;

impl Stage for FilteredV1TreeStage {
    fn name(&self) -> &'static str {
        "trees"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy <= SEA_LEVEL - 4 || oy > 180 {
            return;
        }
        let reach = crate::tree_shapes::REACH;
        for z in oz - reach..oz + SIZE + reach {
            for x in ox - reach..ox + SIZE + reach {
                let Some(tree) = crate::trees::tree_at(ctx, x, z) else {
                    continue;
                };
                if tree.base_y + tree.trunk + 3 < oy || tree.base_y - 6 >= oy + SIZE {
                    continue;
                }
                let biome = sample_surface_biome(ctx.seed, tree.x, tree.z, tree.base_y);
                let allow_v1 = matches!(
                    biome,
                    SurfaceBiome::Savanna
                        | SurfaceBiome::Jungle
                        | SurfaceBiome::Swamp
                        | SurfaceBiome::BlossomGrove
                );
                if allow_v1 {
                    crate::trees::grow(ctx, chunk, &tree);
                }
            }
        }
    }
}
