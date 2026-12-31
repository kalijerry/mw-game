//! `surface_biomes_v2` 每列地表细部氛围装饰放置逻辑。
//!
//! 从 [`crate::surface_v2::stage_decor`] 拆出以保持单文件精简。

use crate::access::ChunkAccess;
use crate::decor::Flora;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::palette::BlockId;
use crate::surface_v2::blocks::{slot, SurfaceBlocksV2};
use crate::surface_v2::catalog::SurfaceBiome;
use crate::surface_v2::SURFACE_BIOME_VERSION;
use crate::terrain::SEA_LEVEL;
use mw_world::Coord;

pub(crate) const SALT_BAMBOO: u32 = 0xF53;
pub(crate) const SALT_GROUND_DETAIL: u32 = 0xF59;

fn set_if(
    chunk: &mut dyn ChunkAccess,
    (x, y, z): (Coord, Coord, Coord),
    from: BlockId,
    to: BlockId,
) {
    if chunk.get(x, y, z) == Some(from) {
        chunk.set(x, y, z, to);
    }
}

/// 在指定列上方放置当前群系的地面/水面小装饰与竹林竹茎。
pub(crate) fn decorate_column(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, h, z): (Coord, Coord, Coord),
    biome: SurfaceBiome,
) {
    let p = ctx.palette;
    let r = hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, SALT_GROUND_DETAIL, x, z);
    let roll = below(r, 1000);
    let put_air = |chunk: &mut dyn ChunkAccess, dy: Coord, id: BlockId| {
        set_if(chunk, (x, h + dy, z), p.air, id);
    };

    match biome {
        SurfaceBiome::Desert if h > SEA_LEVEL => {
            if roll < 12 {
                let ch = 1 + below(r.rotate_left(17), 3) as Coord;
                for dy in 1..=ch {
                    put_air(chunk, dy, p.decor.cactus);
                }
                if below(r.rotate_left(31), 2) == 0 {
                    put_air(chunk, ch + 1, p.decor.flora(Flora::CactusFlower));
                }
            } else if roll < 90 {
                put_air(chunk, 1, bl.get_or(slot::TALL_DRY_GRASS, p));
            }
        }
        SurfaceBiome::Savanna if h > SEA_LEVEL => {
            if roll < 180 {
                put_air(chunk, 1, bl.get_or(slot::TALL_DRY_GRASS, p));
            } else if roll < 220 {
                put_air(chunk, 1, p.decor.flora(Flora::DryBush));
            }
        }
        SurfaceBiome::BambooJungle if h > SEA_LEVEL => {
            let bh = hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, SALT_BAMBOO, x, z);
            if below(bh, 100) < 16 {
                let stalk = bl.get_or(slot::BAMBOO_STALK, p);
                let len = 5 + below(bh.rotate_left(19), 7) as Coord;
                for dy in 1..=len {
                    put_air(chunk, dy, stalk);
                }
            } else if roll < 140 {
                put_air(chunk, 1, bl.get_or(slot::WILDFLOWER_CLUSTER, p));
            }
        }
        SurfaceBiome::Jungle if h > SEA_LEVEL => {
            if roll < 160 {
                put_air(chunk, 1, p.decor.flora(Flora::Fern));
            } else if roll < 210 {
                put_air(chunk, 1, bl.get_or(slot::WILDFLOWER_CLUSTER, p));
            }
        }
        SurfaceBiome::Swamp | SurfaceBiome::MangroveSwamp => {
            if h < SEA_LEVEL && roll < 90 && chunk.get(x, SEA_LEVEL, z) == Some(p.water) {
                set_if(
                    chunk,
                    (x, SEA_LEVEL + 1, z),
                    p.air,
                    bl.get_or(slot::WATER_LILY_PAD, p),
                );
            } else if h >= SEA_LEVEL && roll < 45 {
                put_air(chunk, 1, bl.get_or(slot::FIREFLY_SHRUB, p));
            }
        }
        SurfaceBiome::BlossomGrove if h > SEA_LEVEL => {
            if roll < 220 {
                put_air(chunk, 1, bl.get_or(slot::PETAL_CARPET, p));
            } else if roll < 310 {
                put_air(chunk, 1, bl.get_or(slot::WILDFLOWER_CLUSTER, p));
            }
        }
        SurfaceBiome::PaleWoodland if h > SEA_LEVEL => {
            if roll < 55 {
                put_air(chunk, 1, bl.get_or(slot::PALE_EYEBLOOM, p));
            } else if roll < 110 {
                put_air(chunk, 1, p.decor.flora(Flora::ShroomPale));
            }
        }
        SurfaceBiome::AutumnWoodland if h > SEA_LEVEL => {
            if roll < 170 {
                put_air(chunk, 1, bl.get_or(slot::LEAF_LITTER, p));
            } else if roll < 225 {
                put_air(chunk, 1, bl.get_or(slot::RED_SHRUB, p));
            } else if roll < 260 {
                put_air(chunk, 1, bl.get_or(slot::WILDFLOWER_CLUSTER, p));
            }
        }
        SurfaceBiome::Badlands if h > SEA_LEVEL => {
            if roll < 8 {
                let ch = 1 + below(r.rotate_left(17), 3) as Coord;
                for dy in 1..=ch {
                    put_air(chunk, dy, p.decor.cactus);
                }
                if below(r.rotate_left(31), 3) == 0 {
                    put_air(chunk, ch + 1, p.decor.flora(Flora::CactusFlower));
                }
            } else if roll < 45 {
                put_air(chunk, 1, p.decor.flora(Flora::DryBush));
            } else if roll < 110 {
                put_air(chunk, 1, bl.get_or(slot::TALL_DRY_GRASS, p));
            }
        }
        SurfaceBiome::Beach if h > SEA_LEVEL && roll < 25 => {
            put_air(chunk, 1, bl.get_or(slot::TALL_DRY_GRASS, p));
        }
        SurfaceBiome::StoneShore if h > SEA_LEVEL && roll < 18 => {
            put_air(chunk, 1, p.decor.flora(Flora::DryTuft));
        }
        SurfaceBiome::MushroomIsland if h > SEA_LEVEL && roll < 90 => {
            let sh = if below(r.rotate_left(13), 2) == 0 {
                Flora::ShroomRed
            } else {
                Flora::ShroomBrown
            };
            put_air(chunk, 1, p.decor.flora(sh));
        }
        _ => {}
    }
}
