//! `surface_biomes_v2` 确定性纯整数群系分类器与远景/气候采样。
//!
//! 全部采样严格绑定 [`SURFACE_BIOME_VERSION`]（2）与预留盐段 `0xF40..=0xF46`，
//! 世界坐标统一为 64 位 [`Coord`]，与区块加载顺序及线程数无关。

use crate::smooth_noise::{rotated_grad2_q12, value2_q12_subblock, SCALE, SUB_SCALE};
use crate::surface_v2::catalog::SurfaceBiome;
use crate::surface_v2::SURFACE_BIOME_VERSION;
use crate::terrain::{HeightSource, SEA_LEVEL};
use mw_world::{coord, set_column_climate, ChunkPos, Coord, WaterTones, CHUNK_SIZE};

pub(crate) const SALT_TEMP: u32 = 0xF40;
pub(crate) const SALT_HUMID: u32 = 0xF41;
pub(crate) const SALT_OCEAN: u32 = 0xF42;
pub(crate) const SALT_SPECIAL: u32 = 0xF43;
pub(crate) const SALT_WARP_X: u32 = 0xF44;
pub(crate) const SALT_WARP_Z: u32 = 0xF45;
pub(crate) const SALT_SHORE: u32 = 0xF46;

#[inline]
fn q12_to_sub(v_q12: i64) -> i128 {
    (i128::from(v_q12) * SUB_SCALE + i128::from(SCALE / 2)).div_euclid(i128::from(SCALE))
}

fn sample_fields(seed: i64, x: Coord, z: Coord) -> (i64, i64, i64, i64, i64) {
    let sx = i128::from(x) * SUB_SCALE;
    let sz = i128::from(z) * SUB_SCALE;
    let wx = rotated_grad2_q12(SURFACE_BIOME_VERSION, seed, SALT_WARP_X, 64, 24, 1, sx, sz);
    let wz = rotated_grad2_q12(SURFACE_BIOME_VERSION, seed, SALT_WARP_Z, 64, 24, 2, sx, sz);
    let (ux, uz) = (sx + q12_to_sub(wx), sz + q12_to_sub(wz));
    let val = |salt: u32, spacing: i64| {
        let raw = value2_q12_subblock(SURFACE_BIOME_VERSION, seed, salt, spacing, 1000, ux, uz);
        (raw + SCALE / 2).div_euclid(SCALE).clamp(-1000, 1000)
    };
    (
        val(SALT_TEMP, 256),
        val(SALT_HUMID, 256),
        val(SALT_OCEAN, 224),
        val(SALT_SPECIAL, 192),
        val(SALT_SHORE, 96),
    )
}

/// 按种子、64 位世界水平坐标与地表高度确定性分类 [`SurfaceBiome`]。
pub fn sample_surface_biome(seed: i64, x: Coord, z: Coord, surface_y: Coord) -> SurfaceBiome {
    use SurfaceBiome::*;
    let (temp, humid, ocean, special, shore) = sample_fields(seed, x, z);

    if surface_y < SEA_LEVEL {
        if surface_y == SEA_LEVEL - 1 && humid >= 360 {
            return if temp >= 120 { MangroveSwamp } else { Swamp };
        }
        return if surface_y <= SEA_LEVEL - 14 {
            DeepOcean
        } else if temp <= -320 || ocean <= -480 {
            FrozenOcean
        } else if temp >= 180 || ocean >= 240 {
            WarmCoralSea
        } else {
            ShallowOcean
        };
    }

    if surface_y <= SEA_LEVEL + 3 {
        if shore > 220 {
            return StoneShore;
        }
        if special > 620 && humid > 80 {
            return MushroomIsland;
        }
        if humid >= 360 {
            return if temp >= 120 { MangroveSwamp } else { Swamp };
        }
        return Beach;
    }

    if special >= 680 {
        return MushroomIsland;
    }
    if special <= -620 {
        return PaleWoodland;
    }
    if (380..680).contains(&special) && temp < 320 {
        return AutumnWoodland;
    }
    if (-620..-320).contains(&special) && humid >= 0 {
        return BlossomGrove;
    }

    if temp >= 360 {
        if humid <= -340 {
            return if special >= 40 { Badlands } else { Desert };
        }
        if humid <= 80 {
            return Savanna;
        }
        return if special >= 0 { BambooJungle } else { Jungle };
    }
    if humid >= 420 {
        return if temp >= -80 { MangroveSwamp } else { Swamp };
    }
    if humid <= -380 {
        return if temp >= -40 { Badlands } else { Savanna };
    }
    if temp < -180 {
        PaleWoodland
    } else if humid >= 140 {
        if special < 0 {
            Jungle
        } else {
            BambooJungle
        }
    } else if special >= 0 {
        AutumnWoodland
    } else {
        BlossomGrove
    }
}

/// 生成一个区块列（16×16）的 [`SurfaceBiome`] 表，下标为 `z * 16 + x`。
pub fn chunk_surface_biomes_v2(
    seed: i64,
    height: &dyn HeightSource,
    pos: ChunkPos,
) -> [SurfaceBiome; 256] {
    let origin = pos.origin();
    let mut out = [SurfaceBiome::Beach; 256];
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let (wx, wz) = (origin.x + coord(x), origin.z + coord(z));
            let y = height.surface(seed, wx, wz);
            out[(z * CHUNK_SIZE + x) as usize] = sample_surface_biome(seed, wx, wz, y);
        }
    }
    out
}

/// 计算区块的 `v2` 按列水色与降水标记表，供客户端与服务端流式加载保持一致。
pub fn chunk_water_tones_v2(
    seed: i64,
    height: &dyn HeightSource,
    pos: ChunkPos,
) -> Option<WaterTones> {
    let biomes = chunk_surface_biomes_v2(seed, height, pos);
    let mut tones: WaterTones = [0; 128];
    for z in 0..CHUNK_SIZE as usize {
        for x in 0..CHUNK_SIZE as usize {
            let biome = biomes[z * CHUNK_SIZE as usize + x];
            set_column_climate(&mut tones, x, z, biome.water_tone(), biome.precipitation());
        }
    }
    (tones != [0; 128]).then_some(tones)
}

/// 远景采样契约：返回 `(地表高度, 群系, 植被/远景色相 RGB)`。
pub fn surface_vista_sample(
    seed: i64,
    height: &dyn HeightSource,
    x: Coord,
    z: Coord,
) -> (Coord, SurfaceBiome, [u8; 3]) {
    let y = height.surface(seed, x, z);
    let biome = sample_surface_biome(seed, x, z, y);
    (y, biome, biome.canopy_tint())
}
