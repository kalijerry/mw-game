//! 终境虚空圣所（`base:void_sanctum`）世界生成器预设。
//!
//! 在纯虚空中生成中心 `(0, 64, 0)`、半径 24 格的浮岛竞技场，
//! 以及 4 座正交半径 12 格高柱与顶部 `base:sanctum_crystal`（高度 `y = 68`）、
//! 对角粗石柱掩体、阶梯感底座与外围装饰小浮岛地标，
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
use mw_world::{BlockId, Coord, AIR};

const SALT_VOID_UNDERSIDE: u32 = 0xF90;
/// 浮岛与外围小浮岛底锥最低高度（格）。
const ISLAND_MIN_Y: Coord = 50;
/// 晶柱与外围地标上方预留净空高度（格）。
const CRYSTAL_HEADROOM_Y: Coord = 76;
/// 阶段水平扫描半径，覆盖中央竞技场与外围装饰小浮岛。
const STAGE_HORIZONTAL_PAD: Coord = 42;
/// 竞技场内 4 根对角粗石柱掩体相对中心的水平偏移（避开出生点 `[0, 65, 18]` 与晶柱）。
const VOID_COVER_OFFSETS: [[Coord; 2]; 4] = [[10, 10], [-10, 10], [10, -10], [-10, -10]];

/// 竞技场外围 4 座装饰小浮岛地标 `(dx, dy, dz, radius, spire_h)`（位于 `r = 25` 之外且不含晶柱）。
const VOID_OUTER_ISLETS: [(Coord, Coord, Coord, Coord, Coord); 4] = [
    (32, 62, 32, 5, 3),
    (-32, 66, 31, 4, 4),
    (31, 64, -32, 4, 2),
    (-33, 68, -32, 5, 3),
];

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

fn crystal_plinth_xz(x: Coord, z: Coord) -> bool {
    VOID_CRYSTAL_POSITIONS
        .iter()
        .any(|&[px, _, pz]| (x - px).abs() <= 1 && (z - pz).abs() <= 1 && !(x == px && z == pz))
}

fn cover_pillar_block(
    dx: Coord,
    dz: Coord,
    y: Coord,
    brick: BlockId,
    deep: BlockId,
) -> Option<BlockId> {
    for [ox, oz] in VOID_COVER_OFFSETS {
        let lx = (dx - ox).abs();
        let lz = (dz - oz).abs();
        if lx == 0 && lz == 0 {
            if (VOID_PILLAR_BASE_Y..=VOID_PILLAR_TOP_Y).contains(&y) {
                return Some(deep);
            }
            if y == VOID_CRYSTAL_Y {
                return Some(brick);
            }
        } else if lx + lz == 1 && y == VOID_PILLAR_BASE_Y {
            return Some(brick);
        }
    }
    None
}

fn outer_islet_block(
    dx: Coord,
    dz: Coord,
    y: Coord,
    cy: Coord,
    brick: BlockId,
    deep: BlockId,
) -> BlockId {
    for (odx, ody, odz, radius, spire_h) in VOID_OUTER_ISLETS {
        let ix = dx - odx;
        let iz = dz - odz;
        let r2 = ix * ix + iz * iz;
        if r2 > radius * radius {
            continue;
        }
        let top_y = cy + (ody - VOID_ARENA_CENTER[1]);
        if y == top_y {
            return brick;
        }
        if y < top_y && y >= top_y - 6 {
            let depth = top_y - y;
            let cone_r = (radius - depth).max(0);
            if r2 <= cone_r * cone_r {
                return deep;
            }
        }
        if ix == 0 && iz == 0 && y > top_y && y <= top_y + spire_h {
            return brick;
        }
    }
    AIR
}

impl Stage for VoidSanctumStage {
    fn name(&self) -> &'static str {
        "void-sanctum"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let [cx, cy, cz] = VOID_ARENA_CENTER;
        let pad = STAGE_HORIZONTAL_PAD;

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
                let is_plinth_xz = crystal_plinth_xz(x, z);

                for y in gy0..=gy1 {
                    let is_deck = (y == cy && r2 <= VOID_ARENA_RADIUS * VOID_ARENA_RADIUS)
                        || (y == cy - 1 && r2 <= (VOID_ARENA_RADIUS - 1).pow(2));
                    let b = if is_deck {
                        brick
                    } else if y < cy - 1 && r2 <= VOID_ARENA_RADIUS * VOID_ARENA_RADIUS {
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
                    } else if is_plinth_xz && y == VOID_PILLAR_BASE_Y {
                        deep
                    } else if let Some(cover) = cover_pillar_block(dx, dz, y, brick, deep) {
                        cover
                    } else if r2 > (VOID_ARENA_RADIUS + 1).pow(2) {
                        outer_islet_block(dx, dz, y, cy, brick, deep)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mainline::VOID_SANCTUM_SPAWN;
    use crate::palette::BlockId;
    use mw_world::BlockPos;

    fn test_palette() -> (Palette, MainlineBlocks) {
        let p = Palette::register(&mut mw_world::Registry::new()).unwrap();
        let blocks = MainlineBlocks {
            sanctum_brick: Some(BlockId(100)),
            sanctum_crystal: Some(BlockId(101)),
            ..MainlineBlocks::default()
        };
        (p, blocks)
    }

    fn sample(gen: &WorldGen, x: Coord, y: Coord, z: Coord) -> BlockId {
        let pos = BlockPos::new(x, y, z);
        gen.chunk(pos.chunk()).get(pos.local())
    }

    #[test]
    fn cover_pillars_plinths_and_outer_islets_do_not_block_spawn_or_crystals() {
        let (palette, blocks) = test_palette();
        let brick = blocks.sanctum_brick.unwrap();
        let crystal = blocks.sanctum_crystal.unwrap();
        let deep = palette.decor.deep_stone;
        let gen = void_sanctum_world(2026, palette, blocks);

        // 出生点与头顶保持净空。
        let [sx, sy, sz] = VOID_SANCTUM_SPAWN;
        assert_eq!(sample(&gen, sx, sy - 1, sz), brick);
        assert_eq!(sample(&gen, sx, sy, sz), AIR);
        assert_eq!(sample(&gen, sx, sy + 1, sz), AIR);

        // 4 根晶柱保持完整且拥有阶梯感底座。
        for [px, py, pz] in VOID_CRYSTAL_POSITIONS {
            assert_eq!(sample(&gen, px, py, pz), crystal);
            assert_eq!(sample(&gen, px + 1, VOID_PILLAR_BASE_Y, pz), deep);
        }

        // 4 根对角粗石柱掩体具备深石柱身与砖顶盖。
        let [cx, cy, cz] = VOID_ARENA_CENTER;
        for [ox, oz] in VOID_COVER_OFFSETS {
            assert_eq!(sample(&gen, cx + ox, VOID_PILLAR_BASE_Y, cz + oz), deep);
            assert_eq!(sample(&gen, cx + ox, VOID_CRYSTAL_Y, cz + oz), brick);
            assert_eq!(
                sample(&gen, cx + ox + 1, VOID_PILLAR_BASE_Y, cz + oz),
                brick
            );
        }

        // 外围 4 座装饰小浮岛地标实心存在且不生成额外晶柱。
        for (odx, ody, odz, _, spire_h) in VOID_OUTER_ISLETS {
            let iy: Coord = cy + (ody - VOID_ARENA_CENTER[1]);
            assert_eq!(sample(&gen, cx + odx, iy, cz + odz), brick);
            assert_eq!(sample(&gen, cx + odx, iy + 1, cz + odz), brick);
            assert_ne!(sample(&gen, cx + odx, iy + spire_h, cz + odz), crystal);
        }
    }
}
