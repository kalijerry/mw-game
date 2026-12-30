//! 深层兼容预设的基础地形阶段。
//!
//! 填充兼容高度段 `Y = -64..=319`：底部基岩过渡、海平面 `62` 水体、
//! `Y = 0` 附近普通岩石向深层岩的平滑过渡，以及按温度/湿度/海拔选定的地表覆盖。

use super::height::{
    hash3_q, sample_climate, surface_coord, DEEP_SALT_BEDROCK, DEEP_SALT_DEEP_STRATA, MAX_Y, MIN_Y,
    SEA_LEVEL,
};
use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::palette::{BlockId, Palette};
use mw_world::Coord;

/// 底部基岩渐薄段顶界（含）：`-64` 为全实心基岩，`-63..=-60` 概率递减。
pub(crate) const BEDROCK_TOP: Coord = MIN_Y + 4;

/// 岩层过渡区上界（含）：`Y < 0` 全深层岩，`Y in 0..=7` 平滑过渡，`Y >= 8` 全岩石。
pub(crate) const DEEP_STRATA_TOP: Coord = 7;

/// 高峰裸岩/积雪起始高度。
const HIGH_PEAK_Y: Coord = 155;
const SNOW_CAP_Y: Coord = 175;
const COL_COUNT: usize = (SIZE * SIZE) as usize;

/// 判定 `(x, y, z)` 是否放置底部基岩。
#[inline]
pub(crate) fn is_bedrock(seed: i64, x: Coord, y: Coord, z: Coord) -> bool {
    if y == MIN_Y {
        return true;
    }
    if !(MIN_Y + 1..=BEDROCK_TOP).contains(&y) {
        return false;
    }
    let permille = ((BEDROCK_TOP + 1 - y) * 200) as u64;
    hash3_q(seed, DEEP_SALT_BEDROCK, x, y, z) % 1000 < permille
}

/// 在 `Y = 0..=7` 之间按确定性千分比平滑将普通岩石过渡为深层岩。
#[inline]
pub(crate) fn rock_at(seed: i64, p: &Palette, x: Coord, y: Coord, z: Coord) -> BlockId {
    if y < 0 {
        return p.decor.deep_stone;
    }
    if y > DEEP_STRATA_TOP {
        return p.stone;
    }
    let deep_permille = (((DEEP_STRATA_TOP + 1 - y) * 1000) / (DEEP_STRATA_TOP + 2)) as u64;
    if hash3_q(seed, DEEP_SALT_DEEP_STRATA, x, y, z) % 1000 < deep_permille {
        p.decor.deep_stone
    } else {
        p.stone
    }
}

/// 选择表层方块（`y == top`）。
#[inline]
fn surface_block(p: &Palette, top: Coord, temp_q12: i64, moist_q12: i64) -> BlockId {
    if top < SEA_LEVEL {
        if moist_q12 > 500 || temp_q12 < -600 {
            p.gravel
        } else {
            p.sand
        }
    } else if top <= SEA_LEVEL + 2 {
        if temp_q12 < -1200 {
            p.gravel
        } else {
            p.sand
        }
    } else if top >= SNOW_CAP_Y || (top >= HIGH_PEAK_Y && temp_q12 < 400) || temp_q12 < -1400 {
        p.snow
    } else if top >= HIGH_PEAK_Y {
        p.stone
    } else if temp_q12 > 1400 && moist_q12 < -900 {
        p.sand
    } else {
        p.grass
    }
}

/// 选择次表层方块（`top - 3 <= y < top`）。
#[inline]
fn subsurface_block(p: &Palette, top: Coord, temp_q12: i64, moist_q12: i64) -> BlockId {
    if top <= SEA_LEVEL + 2 {
        if moist_q12 > 500 || temp_q12 < -600 {
            p.gravel
        } else {
            p.sand
        }
    } else if top >= HIGH_PEAK_Y {
        p.stone
    } else if temp_q12 > 1400 && moist_q12 < -900 {
        p.sand
    } else {
        p.dirt
    }
}

/// 深层兼容预设的基础地形填充阶段。
pub struct DeepCompatTerrainStage;

impl Stage for DeepCompatTerrainStage {
    fn name(&self) -> &'static str {
        "deep_compat_terrain"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let y_start = oy.max(MIN_Y);
        let y_end = oy.saturating_add(SIZE - 1).min(MAX_Y);
        if y_start > y_end {
            return;
        }

        let mut tops = [0 as Coord; COL_COUNT];
        let mut temps = [0i64; COL_COUNT];
        let mut moists = [0i64; COL_COUNT];
        for lz in 0..SIZE {
            let z = oz + lz;
            for lx in 0..SIZE {
                let x = ox + lx;
                let idx = (lz * SIZE + lx) as usize;
                tops[idx] = surface_coord(ctx.seed, x, z);
                let (t, m) = sample_climate(ctx.seed, x, z);
                temps[idx] = t;
                moists[idx] = m;
            }
        }

        let p = ctx.palette;
        for lz in 0..SIZE {
            let z = oz + lz;
            for lx in 0..SIZE {
                let x = ox + lx;
                let idx = (lz * SIZE + lx) as usize;
                let top = tops[idx];
                let temp = temps[idx];
                let moist = moists[idx];
                let col_end = y_end.min(top.max(SEA_LEVEL));
                for y in y_start..=col_end {
                    let block = if y > top {
                        p.water
                    } else if is_bedrock(ctx.seed, x, y, z) {
                        p.bedrock
                    } else if y == top {
                        surface_block(p, top, temp, moist)
                    } else if y >= top - 3 {
                        subsurface_block(p, top, temp, moist)
                    } else {
                        rock_at(ctx.seed, p, x, y, z)
                    };
                    chunk.set(x, y, z, block);
                }
            }
        }
    }
}
