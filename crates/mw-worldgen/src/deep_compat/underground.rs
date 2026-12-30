//! 深层兼容预设的地下洞穴、深层溶洞与矿物散布阶段。
//!
//! 基于与区块对齐的 `4×4×4` 粗糙采样网格做纯整数 Q12 三线性插值，
//! 保证跨区块无缝连续、确定性与低开销。仅修改普通岩石与深层岩。

use super::height::{
    hash3_q, lerp_q12, surface_coord, value3_q12, DEEP_SALT_CAVERN, DEEP_SALT_CAVE_A,
    DEEP_SALT_CAVE_B, DEEP_SALT_GRAVEL_POCKET, DEEP_SALT_ORE_CLUSTER, DEEP_SALT_ORE_SELECT, MAX_Y,
    Q12, SEA_LEVEL,
};
use super::terrain::BEDROCK_TOP;
use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::palette::{BlockId, Palette};
use mw_world::Coord;

/// 深层洞穴底部熔岩液面高度（含）。
pub const DEEP_LAVA_LEVEL: Coord = -54;

const GRID_DIM: usize = 5;
const GRID_STEP: Coord = 4;
const GRID_NODES: usize = GRID_DIM * GRID_DIM * GRID_DIM;
const COL_COUNT: usize = (SIZE * SIZE) as usize;
const QUARTER_Q12: i64 = Q12 / 4;

#[inline]
fn grid_idx(gx: usize, gy: usize, gz: usize) -> usize {
    (gy * GRID_DIM + gz) * GRID_DIM + gx
}

/// 在区块 `4×4×4` 对齐节点上采样三维 Q12 场。
fn sample_grid(
    seed: i64,
    salt: u32,
    ox: Coord,
    oy: Coord,
    oz: Coord,
    period_xz: Coord,
    period_y: Coord,
) -> [i64; GRID_NODES] {
    let mut out = [0i64; GRID_NODES];
    for gy in 0..GRID_DIM {
        let y = oy + (gy as Coord) * GRID_STEP;
        for gz in 0..GRID_DIM {
            let z = oz + (gz as Coord) * GRID_STEP;
            for gx in 0..GRID_DIM {
                let x = ox + (gx as Coord) * GRID_STEP;
                out[grid_idx(gx, gy, gz)] = value3_q12(seed, salt, x, y, z, period_xz, period_y);
            }
        }
    }
    out
}

/// 在 `4×4×4` 节点网格内对区块局部坐标做 Q12 三线性插值。
#[inline]
fn interp_grid(grid: &[i64; GRID_NODES], lx: usize, ly: usize, lz: usize) -> i64 {
    let (gx, gy, gz) = (lx / 4, ly / 4, lz / 4);
    let (wx, wy, wz) = (
        (lx % 4) as i64 * QUARTER_Q12,
        (ly % 4) as i64 * QUARTER_Q12,
        (lz % 4) as i64 * QUARTER_Q12,
    );
    let c00 = lerp_q12(
        grid[grid_idx(gx, gy, gz)],
        grid[grid_idx(gx + 1, gy, gz)],
        wx,
    );
    let c10 = lerp_q12(
        grid[grid_idx(gx, gy + 1, gz)],
        grid[grid_idx(gx + 1, gy + 1, gz)],
        wx,
    );
    let c01 = lerp_q12(
        grid[grid_idx(gx, gy, gz + 1)],
        grid[grid_idx(gx + 1, gy, gz + 1)],
        wx,
    );
    let c11 = lerp_q12(
        grid[grid_idx(gx, gy + 1, gz + 1)],
        grid[grid_idx(gx + 1, gy + 1, gz + 1)],
        wx,
    );
    lerp_q12(lerp_q12(c00, c10, wy), lerp_q12(c01, c11, wy), wz)
}

/// 按深度分布从既有基础矿石表中挑选矿种（顺序对应 `ORE_NAMES`）。
#[inline]
fn pick_ore(seed: i64, p: &Palette, x: Coord, y: Coord, z: Coord) -> Option<BlockId> {
    let cluster = hash3_q(
        seed,
        DEEP_SALT_ORE_CLUSTER,
        x.div_euclid(2),
        y.div_euclid(2),
        z.div_euclid(2),
    );
    if cluster % 1000 >= 28 {
        return None;
    }
    let pick = hash3_q(seed, DEEP_SALT_ORE_SELECT, x, y, z);
    if pick % 100 >= 55 {
        return None;
    }
    // 0:iron 1:copper 2:coal 3:tin 4:zinc 5:nickel 6:sulfur 7:quartz
    let roll = (cluster >> 16) % 100;
    let idx = if y < 0 {
        if roll < 30 {
            0
        } else if roll < 48 {
            5
        } else if roll < 66 {
            6
        } else if roll < 82 {
            7
        } else if roll < 92 {
            4
        } else {
            3
        }
    } else if roll < 30 {
        2
    } else if roll < 54 {
        1
    } else if roll < 76 {
        0
    } else if roll < 90 {
        3
    } else {
        4
    };
    Some(p.ore[idx])
}

/// 深层兼容预设的地下洞穴、深层熔岩与矿石散布阶段。
pub struct DeepCompatUndergroundStage;

impl Stage for DeepCompatUndergroundStage {
    fn name(&self) -> &'static str {
        "deep_compat_underground"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let min_carve = BEDROCK_TOP + 1;
        let max_possible = MAX_Y - 12;
        if oy.saturating_add(SIZE) <= min_carve || oy > max_possible {
            return;
        }

        let cave_a = sample_grid(ctx.seed, DEEP_SALT_CAVE_A, ox, oy, oz, 36, 20);
        let cave_b = sample_grid(ctx.seed, DEEP_SALT_CAVE_B, ox, oy, oz, 36, 20);
        let cavern = sample_grid(ctx.seed, DEEP_SALT_CAVERN, ox, oy, oz, 48, 28);

        let mut tops = [0 as Coord; COL_COUNT];
        for lz in 0..SIZE {
            for lx in 0..SIZE {
                tops[(lz * SIZE + lx) as usize] = surface_coord(ctx.seed, ox + lx, oz + lz);
            }
        }

        let p = ctx.palette;
        for ly in 0..SIZE as usize {
            let y = oy + ly as Coord;
            if !(min_carve..=max_possible).contains(&y) {
                continue;
            }
            let tube_half = if y < 0 { 420 } else { 340 };
            for lz in 0..SIZE as usize {
                let z = oz + lz as Coord;
                for lx in 0..SIZE as usize {
                    let x = ox + lx as Coord;
                    let top = tops[lz * (SIZE as usize) + lx];
                    // 海底与岸边多留一层顶盖，避免洞穴直穿海床。
                    let cover = if top <= SEA_LEVEL + 2 { 6 } else { 5 };
                    if y > top - cover {
                        continue;
                    }
                    let Some(cur) = chunk.get(x, y, z) else {
                        continue;
                    };
                    if cur != p.stone && cur != p.decor.deep_stone {
                        continue;
                    }

                    let a = interp_grid(&cave_a, lx, ly, lz);
                    let b = interp_grid(&cave_b, lx, ly, lz);
                    let tunnel = a.abs() < tube_half && b.abs() < tube_half;
                    let dome = y < 24 && interp_grid(&cavern, lx, ly, lz) > 1750;
                    if tunnel || dome {
                        let fill = if y <= DEEP_LAVA_LEVEL {
                            p.lava.source
                        } else {
                            p.air
                        };
                        chunk.set(x, y, z, fill);
                        continue;
                    }

                    if value3_q12(ctx.seed, DEEP_SALT_GRAVEL_POCKET, x, y, z, 20, 12) > 2050 {
                        chunk.set(x, y, z, p.gravel);
                    } else if let Some(ore) = pick_ore(ctx.seed, p, x, y, z) {
                        chunk.set(x, y, z, ore);
                    }
                }
            }
        }
    }
}
