//! 炽隙维度（`base:cinder_rift`）世界生成器预设。
//!
//! 生成火山岩穹窿洞穴、熔岩盆地、原点安全降落台与距原点 48–96 格内的裂隙堡垒，
//! 全部坐标使用 64 位 [`Coord`]，纯整数确定性运算且与区块生成顺序无关。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::LatticeClimate;
use crate::generator::{GenCtx, Stage, WorldGen};
use crate::hash::{below, hash2, hash3};
use crate::lattice::Layer;
use crate::mainline::{MainlineBlocks, CINDER_LAVA_LEVEL, CINDER_TERRACE_Y};
use crate::ores::ScatteredDeposits;
use crate::palette::Palette;
use crate::terrain::HeightSource;
use mw_world::{Coord, AIR};

const SALT_FLOOR_A: u32 = 0xF88;
const SALT_FLOOR_B: u32 = 0xF89;
const SALT_CEIL: u32 = 0xF8A;
const SALT_PILLAR: u32 = 0xF8B;
const SALT_RIFT_VEIN: u32 = 0xF8C;
const SALT_CITADEL: u32 = 0xF8D;

/// 炽隙维度穹顶最高基岩层高度（格）。
pub const CINDER_ROOF_Y: Coord = 118;
/// 原点安全到达平台半径（格）。
pub const CINDER_TERRACE_RADIUS: Coord = 8;
/// 裂隙堡垒甲板高度（格，高于熔岩液面 12 格）。
pub const CINDER_CITADEL_Y: Coord = 44;
/// 裂隙堡垒半边长（格，`21×21` 平台）。
pub const CINDER_CITADEL_HALF: Coord = 10;
/// 裂隙堡垒距原点的最小水平距离（格）。
pub const CINDER_CITADEL_MIN_DIST: Coord = 48;
/// 裂隙堡垒距原点的最大水平距离（格）。
pub const CINDER_CITADEL_MAX_DIST: Coord = 96;

/// 由派生维度种子确定性计算裂隙堡垒中心坐标（水平距离严格落在 `48..=96` 格内）。
pub fn cinder_citadel_center(seed: i64) -> [Coord; 3] {
    let min_sq = (CINDER_CITADEL_MIN_DIST as i128).pow(2);
    let max_sq = (CINDER_CITADEL_MAX_DIST as i128).pow(2);
    let span = (CINDER_CITADEL_MAX_DIST * 2 + 1) as u64;
    for attempt in 0..64i64 {
        let hx = hash2(seed, SALT_CITADEL, attempt, 0);
        let hz = hash2(seed, SALT_CITADEL, attempt, 1);
        let dx = below(hx, span) as Coord - CINDER_CITADEL_MAX_DIST;
        let dz = below(hz, span) as Coord - CINDER_CITADEL_MAX_DIST;
        let d2 = (dx as i128).pow(2) + (dz as i128).pow(2);
        if (min_sq..=max_sq).contains(&d2) {
            return [dx, CINDER_CITADEL_Y, dz];
        }
    }
    let range = (CINDER_CITADEL_MAX_DIST - CINDER_CITADEL_MIN_DIST + 1) as u64;
    let dist = CINDER_CITADEL_MIN_DIST + below(hash2(seed, SALT_CITADEL, 99, 0), range) as Coord;
    [dist, CINDER_CITADEL_Y, 0]
}

/// 返回裂隙堡垒甲板上预留的 4 个安全守卫刷新位（脚下 `y = 44` 为实心裂隙岩）。
pub fn cinder_citadel_guard_spawns(seed: i64) -> [[Coord; 3]; 4] {
    let [cx, cy, cz] = cinder_citadel_center(seed);
    [
        [cx + 6, cy + 1, cz],
        [cx - 6, cy + 1, cz],
        [cx, cy + 1, cz + 6],
        [cx, cy + 1, cz - 6],
    ]
}

struct CinderHeight;

impl HeightSource for CinderHeight {
    fn surface(&self, seed: i64, x: Coord, z: Coord) -> Coord {
        let floor_a = Layer::new(SALT_FLOOR_A, 64, 14).sample(seed, x, z);
        let floor_b = Layer::new(SALT_FLOOR_B, 20, 6).sample(seed, x, z);
        let base = (36 + floor_a + floor_b).clamp(20, 56);
        let dist2 = (x as i128).saturating_mul(x as i128) + (z as i128).saturating_mul(z as i128);
        if dist2 <= (CINDER_TERRACE_RADIUS as i128).pow(2) {
            return CINDER_TERRACE_Y;
        }
        let [cx, cy, cz] = cinder_citadel_center(seed);
        if (x - cx).abs() <= CINDER_CITADEL_HALF && (z - cz).abs() <= CINDER_CITADEL_HALF {
            return cy;
        }
        base
    }
}

struct CinderRiftStage {
    blocks: MainlineBlocks,
}

impl Stage for CinderRiftStage {
    fn name(&self) -> &'static str {
        "cinder-rift"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let y1 = oy.saturating_add(SIZE - 1);
        if oy > CINDER_ROOF_Y || y1 < 0 {
            return;
        }
        let p = ctx.palette;
        let basalt = p.lava.basalt;
        let rift = self.blocks.rift_stone_or(p);
        let deep = p.decor.deep_stone;
        let pal = CinderPalette { basalt, deep, rift };
        let lava = p.lava.source;
        let citadel = cinder_citadel_center(ctx.seed);
        let ceil_layer = Layer::new(SALT_CEIL, 72, 10);
        let pillar_layer = Layer::new(SALT_PILLAR, 44, 100);
        let floor_a = Layer::new(SALT_FLOOR_A, 64, 14);
        let floor_b = Layer::new(SALT_FLOOR_B, 20, 6);

        let x1 = ox.saturating_add(SIZE - 1);
        let z1 = oz.saturating_add(SIZE - 1);
        for z in oz..=z1 {
            for x in ox..=x1 {
                let floor = (36 + floor_a.sample(ctx.seed, x, z) + floor_b.sample(ctx.seed, x, z))
                    .clamp(20, 56);
                let ceil = (100 + ceil_layer.sample(ctx.seed, x, z)).clamp(88, 110);
                let pillar = pillar_layer.sample(ctx.seed, x, z) > 82;
                let near_origin = (x as i128).saturating_mul(x as i128)
                    + (z as i128).saturating_mul(z as i128)
                    <= (CINDER_TERRACE_RADIUS as i128 + 3).pow(2);
                let on_terrace = (x as i128).saturating_mul(x as i128)
                    + (z as i128).saturating_mul(z as i128)
                    <= (CINDER_TERRACE_RADIUS as i128).pow(2);
                let cdx = x - citadel[0];
                let cdz = z - citadel[2];
                let in_citadel =
                    cdx.abs() <= CINDER_CITADEL_HALF && cdz.abs() <= CINDER_CITADEL_HALF;
                let near_citadel =
                    cdx.abs() <= CINDER_CITADEL_HALF + 2 && cdz.abs() <= CINDER_CITADEL_HALF + 2;

                for y in oy.max(0)..=y1.min(CINDER_ROOF_Y) {
                    let b = if y == 0 || y == CINDER_ROOF_Y {
                        p.bedrock
                    } else if in_citadel {
                        citadel_block(cdx, cdz, y, floor, ceil, pal)
                    } else if on_terrace && y <= CINDER_TERRACE_Y {
                        terrace_block(x, z, y, pal)
                    } else if on_terrace && y <= CINDER_TERRACE_Y + 12 {
                        AIR
                    } else if y <= floor || y >= ceil || (pillar && !near_origin && !near_citadel) {
                        rock_block(ctx.seed, x, y, z, floor, pal)
                    } else if y <= CINDER_LAVA_LEVEL && !near_origin && !near_citadel {
                        lava
                    } else {
                        AIR
                    };
                    chunk.set(x, y, z, b);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct CinderPalette {
    basalt: mw_world::BlockId,
    deep: mw_world::BlockId,
    rift: mw_world::BlockId,
}

fn rock_block(
    seed: i64,
    x: Coord,
    y: Coord,
    z: Coord,
    floor: Coord,
    pal: CinderPalette,
) -> mw_world::BlockId {
    if (26..=56).contains(&y) && below(hash3(seed, SALT_RIFT_VEIN, x, y, z), 100) < 12 {
        pal.rift
    } else if y >= floor - 2 {
        pal.basalt
    } else {
        pal.deep
    }
}

fn terrace_block(x: Coord, z: Coord, y: Coord, pal: CinderPalette) -> mw_world::BlockId {
    if y == CINDER_TERRACE_Y && x * x + z * z >= (CINDER_TERRACE_RADIUS - 1).pow(2) {
        pal.rift
    } else {
        pal.basalt
    }
}

fn citadel_block(
    dx: Coord,
    dz: Coord,
    y: Coord,
    floor: Coord,
    ceil: Coord,
    pal: CinderPalette,
) -> mw_world::BlockId {
    let half = CINDER_CITADEL_HALF;
    let ax = dx.abs();
    let az = dz.abs();
    let is_pier = (ax >= half - 1 && az >= half - 1) || (ax <= 1 && az <= 1);
    if y == CINDER_CITADEL_Y {
        return pal.rift;
    }
    if y < CINDER_CITADEL_Y {
        if is_pier || y <= floor || y <= CINDER_LAVA_LEVEL {
            // 堡垒下方保持熔岩空腔视觉隔离，避免误踩。
            return pal.basalt;
        }
        return AIR;
    }
    if y >= ceil {
        return pal.basalt;
    }
    let dy = y - CINDER_CITADEL_Y;
    // 四角双层柱墩与冠顶，形成清晰堡垒轮廓。
    if ax == half && az == half {
        return match dy {
            1..=7 => pal.basalt,
            8 => pal.rift,
            _ => AIR,
        };
    }
    if ax == half - 1 && az == half - 1 {
        return match dy {
            1..=6 => pal.rift,
            7 => pal.basalt,
            _ => AIR,
        };
    }
    if ((ax == half && az == half - 1) || (az == half && ax == half - 1)) && (1..=2).contains(&dy) {
        return pal.basalt;
    }
    if ((ax == half - 1 && az == half - 2) || (az == half - 1 && ax == half - 2)) && dy == 6 {
        return pal.basalt;
    }
    // 四向回廊拱门：宽 3 高 3 净空，两侧玄武岩门柱与上方裂隙岩拱券。
    let is_edge = ax == half || az == half;
    let edge_off = if ax == half { az } else { ax };
    if is_edge {
        return match (edge_off, dy) {
            (2, 1..=4) => pal.basalt,
            (2, 5) => pal.rift,
            (1, 4..=5) => pal.rift,
            (0, 5..=6) => pal.rift,
            (3..=8, 1) => pal.rift,
            (5 | 7, 2) => pal.rift,
            _ => AIR,
        };
    }
    AIR
}

/// 构造 `preset = "cinder_rift"` 的炽隙维度世界生成器。
pub fn cinder_rift_world(seed: i64, palette: Palette, blocks: MainlineBlocks) -> WorldGen {
    let deposits = ScatteredDeposits::native_default(&palette);
    WorldGen {
        seed,
        palette,
        height: Box::new(CinderHeight),
        climate: Box::new(LatticeClimate::default()),
        deposits: Box::new(deposits),
        stages: vec![Box::new(CinderRiftStage { blocks })],
        columns: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::BlockId;

    #[test]
    fn citadel_has_corner_columns_archways_and_clear_guards() {
        let pal = CinderPalette {
            basalt: BlockId(2),
            deep: BlockId(3),
            rift: BlockId(9),
        };
        let h = CINDER_CITADEL_HALF;
        let y0 = CINDER_CITADEL_Y;
        assert_eq!(citadel_block(h, h, y0 + 1, 24, 100, pal), pal.basalt);
        assert_eq!(citadel_block(h, h, y0 + 8, 24, 100, pal), pal.rift);
        assert_eq!(citadel_block(h - 1, h - 1, y0 + 6, 24, 100, pal), pal.rift);
        assert_eq!(
            citadel_block(h - 1, h - 1, y0 + 7, 24, 100, pal),
            pal.basalt
        );
        assert_eq!(citadel_block(2, h, y0 + 3, 24, 100, pal), pal.basalt);
        assert_eq!(citadel_block(0, h, y0 + 2, 24, 100, pal), AIR);
        assert_eq!(citadel_block(0, h, y0 + 5, 24, 100, pal), pal.rift);
        assert_eq!(citadel_block(6, 0, y0, 24, 100, pal), pal.rift);
        assert_eq!(citadel_block(6, 0, y0 + 1, 24, 100, pal), AIR);
    }
}
