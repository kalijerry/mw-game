//! 终境虚空圣所（`base:void_sanctum`）世界生成器预设。
//!
//! 在纯虚空中生成中心 `(0, 64, 0)`、半径 24 格的浮岛竞技场，
//! 以及 4 座正交半径 12 格高柱与顶部 `base:sanctum_crystal`（高度 `y = 68`），
//! 与 `mw-mainline::sanctum` 冻结坐标严格对齐。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::LatticeClimate;
use crate::generator::{GenCtx, Stage, WorldGen};
use crate::hash::{below, hash2};
use crate::mainline::{
    MainlineBlocks, VOID_ARENA_CENTER, VOID_ARENA_RADIUS, VOID_CRYSTAL_POSITIONS, VOID_CRYSTAL_Y,
    VOID_PILLAR_BASE_Y, VOID_PILLAR_TOP_Y,
};
use crate::ores::ScatteredDeposits;
use crate::palette::Palette;
use crate::terrain::HeightSource;
use mw_world::{Coord, AIR};

const SALT_VOID_UNDERSIDE: u32 = 0xF90;
/// 浮岛底锥最低高度（格）。
const ISLAND_MIN_Y: Coord = 52;
/// 晶柱上方预留净空高度（格）。
const CRYSTAL_HEADROOM_Y: Coord = 72;

struct VoidHeight;

impl HeightSource for VoidHeight {
    fn surface(&self, _seed: i64, x: Coord, z: Coord) -> Coord {
        let dx = x - VOID_ARENA_CENTER[0];
        let dz = z - VOID_ARENA_CENTER[2];
        let r2 = (dx as i128).saturating_mul(dx as i128) + (dz as i128).saturating_mul(dz as i128);
        if r2 <= (VOID_ARENA_RADIUS as i128).pow(2) {
            VOID_ARENA_CENTER[1]
        } else {
            0
        }
    }
}

struct VoidSanctumStage {
    blocks: MainlineBlocks,
}

impl Stage for VoidSanctumStage {
    fn name(&self) -> &'static str {
        "void-sanctum"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let cx = VOID_ARENA_CENTER[0];
        let cy = VOID_ARENA_CENTER[1];
        let cz = VOID_ARENA_CENTER[2];
        let pad = VOID_ARENA_RADIUS;

        let x1 = ox.saturating_add(SIZE - 1);
        let y1 = oy.saturating_add(SIZE - 1);
        let z1 = oz.saturating_add(SIZE - 1);
        if x1 < cx - pad || ox > cx + pad || z1 < cz - pad || oz > cz + pad {
            return;
        }
        if y1 < ISLAND_MIN_Y || oy > CRYSTAL_HEADROOM_Y {
            return;
        }

        let brick = self.blocks.sanctum_brick_or(ctx.palette);
        let deep = ctx.palette.decor.deep_stone;
        let crystal = self.blocks.sanctum_crystal;

        let gx0 = ox.max(cx - pad);
        let gx1 = x1.min(cx + pad);
        let gz0 = oz.max(cz - pad);
        let gz1 = z1.min(cz + pad);
        let gy0 = oy.max(ISLAND_MIN_Y);
        let gy1 = y1.min(CRYSTAL_HEADROOM_Y);

        for z in gz0..=gz1 {
            let dz = z - cz;
            for x in gx0..=gx1 {
                let dx = x - cx;
                let r2 = dx * dx + dz * dz;
                let underside_jitter = if r2 <= (VOID_ARENA_RADIUS - 2).pow(2) {
                    below(hash2(ctx.seed, SALT_VOID_UNDERSIDE, x, z), 3) as Coord
                } else {
                    0
                };
                let is_pillar_xz = VOID_CRYSTAL_POSITIONS
                    .iter()
                    .any(|&[px, _, pz]| x == px && z == pz);

                for y in gy0..=gy1 {
                    let is_deck = (y == cy && r2 <= VOID_ARENA_RADIUS * VOID_ARENA_RADIUS)
                        || (y == cy - 1 && r2 <= (VOID_ARENA_RADIUS - 1).pow(2));
                    let b = if is_deck {
                        brick
                    } else if y < cy - 1 {
                        let depth = cy - y;
                        let max_r = (VOID_ARENA_RADIUS - depth * 2).max(0);
                        let adj_r = if y < 60 {
                            (max_r - underside_jitter).max(0)
                        } else {
                            max_r
                        };
                        if r2 <= adj_r * adj_r {
                            deep
                        } else {
                            AIR
                        }
                    } else if is_pillar_xz && (VOID_PILLAR_BASE_Y..=VOID_PILLAR_TOP_Y).contains(&y)
                    {
                        brick
                    } else if is_pillar_xz && y == VOID_CRYSTAL_Y {
                        crystal.unwrap_or(AIR)
                    } else {
                        AIR
                    };
                    if b != AIR {
                        chunk.set(x, y, z, b);
                    }
                }
            }
        }
    }
}

/// 构造 `preset = "void_sanctum"` 的终境虚空圣所世界生成器。
pub fn void_sanctum_world(seed: i64, palette: Palette, blocks: MainlineBlocks) -> WorldGen {
    let deposits = ScatteredDeposits::native_default(&palette);
    WorldGen {
        seed,
        palette,
        height: Box::new(VoidHeight),
        climate: Box::new(LatticeClimate::default()),
        deposits: Box::new(deposits),
        stages: vec![Box::new(VoidSanctumStage { blocks })],
        columns: Default::default(),
    }
}
