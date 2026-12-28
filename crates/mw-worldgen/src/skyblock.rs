//! 空岛预设：虚空里只有一座起始岛，没有矿和洞穴。预设名见 [`SKYBLOCK_PRESET`]。
//!
//! 岛面高度和超平坦一致（[`FLAT_SURFACE`]），出生点在原点正上方。岛上有一棵树和一池水，
//! 够做成无限水源；岩浆、矿物和其余方块由版本配方给。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::LatticeClimate;
use crate::flat::{FlatHeight, FLAT_SURFACE};
use crate::generator::{GenCtx, Stage, WorldGen};
use crate::ores::ScatteredDeposits;
use crate::palette::{BlockId, Palette};
use mw_world::Coord;

/// 存档里钉选空岛预设的名称。
pub const SKYBLOCK_PRESET: &str = "skyblock";

/// 岛面从原点向四边伸出的格数。
const HALF: Coord = 4;
/// 树干所在的列和树干高度。
const TREE: (Coord, Coord) = (-3, -3);
const TRUNK: Coord = 4;

/// 起始岛上 `(x, y, z)` 处的方块；虚空返回 `None`。
fn island(p: &Palette, x: Coord, y: Coord, z: Coord) -> Option<BlockId> {
    let top = FLAT_SURFACE;
    let (dx, dz) = (x - TREE.0, z - TREE.1);
    if dx == 0 && dz == 0 && y > top && y <= top + TRUNK {
        return Some(p.log);
    }
    // 树冠：树干顶上下两层 5×5 去角，再往上一个十字。
    let (ax, az) = (dx.abs(), dz.abs());
    let crown = match y - top - TRUNK {
        -1 | 0 => ax <= 2 && az <= 2 && ax + az < 4,
        1 => ax + az <= 1,
        _ => false,
    };
    if crown {
        return Some(p.leaves);
    }
    // 岛身向下逐层收小。
    let depth = top - y;
    if !(0..=3).contains(&depth) || x.abs() > HALF - depth || z.abs() > HALF - depth {
        return None;
    }
    // 岛面一角的 2×2 水池，底下是泥土。
    if depth == 0 && (2..=3).contains(&x) && (2..=3).contains(&z) {
        return Some(p.water);
    }
    Some(if depth == 0 { p.grass } else { p.dirt })
}

/// 只放起始岛，别处全是空气。
pub struct SkyblockStage;

impl Stage for SkyblockStage {
    fn name(&self) -> &'static str {
        "skyblock"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        for y in oy..oy + SIZE {
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    if let Some(b) = island(ctx.palette, x, y, z) {
                        chunk.set(x, y, z, b);
                    }
                }
            }
        }
    }
}

impl WorldGen {
    /// 空岛预设。出生点由调用方按 [`FLAT_SURFACE`] 自定。
    pub fn skyblock(seed: i64, palette: Palette) -> Self {
        let deposits = ScatteredDeposits::native_default(&palette);
        WorldGen {
            seed,
            palette,
            height: Box::new(FlatHeight(FLAT_SURFACE)),
            climate: Box::new(LatticeClimate::default()),
            deposits: Box::new(deposits),
            stages: vec![Box::new(SkyblockStage)],
            columns: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Registry;

    #[test]
    fn only_the_island_is_solid() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let top = FLAT_SURFACE;
        assert_eq!(island(&p, 0, top, 0), Some(p.grass));
        assert_eq!(island(&p, 2, top, 2), Some(p.water));
        assert_eq!(island(&p, 2, top - 1, 2), Some(p.dirt));
        assert_eq!(island(&p, TREE.0, top + 1, TREE.1), Some(p.log));
        assert_eq!(island(&p, 0, top + 1, 0), None, "出生点上方要空着");
        assert_eq!(island(&p, 0, top + 2, 0), None);
        assert_eq!(island(&p, HALF + 1, top, 0), None);
        assert_eq!(island(&p, 1000, 1, -1000), None);
    }
}
