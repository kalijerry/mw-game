//! 服务端世界的地面读数：方块取地形快照，固体、液体与发光按名称对齐参考注册表。
//!
//! 光照是估算：头顶没有挡光方块算露天（天光 15 扣天气），否则没有天光；方块光取附近发光方块
//! 按曼哈顿距离衰减的最大值，不考虑墙体阻隔。单机用逐格传播的光照，阴影边缘的数值会有出入。

use crate::authority::block_table::{reference, WalkDefs};
use crate::authority::presence::TerrainView;
use crate::authority::terrain::TerrainSnapshot;
use anyhow::Result;
use mw_mod_combat::host::{Cell, Ground};
use mw_world::{
    coord, shift, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, LocalPos, AIR, CHUNK_SIZE,
};

/// 向上找遮挡的最大格数。
const SKY_SCAN: i32 = 64;
/// 找附近发光方块的半径。
const GLOW_RADIUS: i32 = 8;

#[derive(Clone, Copy, Default)]
pub(super) struct Flags {
    solid: bool,
    liquid: bool,
    opaque: bool,
    rock: bool,
    emission: u8,
}

/// 按存档方块编号列出每种方块的属性。参考表里没有的名称按实心不挡光处理，与方块规则表一致。
pub(super) fn flag_table(names: &[String]) -> Result<Vec<Flags>> {
    let reference = reference()?;
    Ok(names
        .iter()
        .enumerate()
        .map(|(i, name)| match reference.lookup(name) {
            Some(id) => Flags {
                solid: i != AIR.0 as usize && reference.is_solid(id),
                liquid: reference.is_liquid(id),
                opaque: reference.is_opaque(id),
                rock: matches!(
                    name.as_str(),
                    "base:stone"
                        | "base:deep_stone"
                        | "base:limestone"
                        | "base:sandstone"
                        | "base:moss_stone"
                ),
                emission: reference.emission(id),
            },
            None => Flags {
                solid: i != AIR.0 as usize,
                ..Flags::default()
            },
        })
        .collect())
}

pub(super) struct ServerGround<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub flags: &'a [Flags],
    /// 整机的真实外形，和 `flags` 一样按存档方块编号排。
    pub hulls: &'a WalkDefs,
    /// 当前天气对天光的扣减。
    pub penalty: u8,
}

impl ServerGround<'_> {
    fn flags_at(&self, p: [Coord; 3]) -> Option<Flags> {
        let p = BlockPos::new(p[0], p[1], p[2]);
        let id: BlockId = self.terrain.chunks.get(&p.chunk())?.get(p.local());
        Some(self.flags.get(id.0 as usize).copied().unwrap_or_default())
    }

    fn open_sky(&self, p: [Coord; 3]) -> bool {
        for dy in 1..=SKY_SCAN {
            match self.flags_at(shift(p, [0, dy, 0])) {
                Some(f) if f.opaque => return false,
                Some(_) => {}
                // 上面没装入：不当作遮挡。
                None => return true,
            }
        }
        true
    }

    fn glow(&self, p: [Coord; 3], floor: u8) -> u8 {
        let mut best = floor;
        let side = coord(CHUNK_SIZE);
        let lo = shift(p, [-GLOW_RADIUS, -GLOW_RADIUS, -GLOW_RADIUS]);
        let hi = shift(p, [GLOW_RADIUS, GLOW_RADIUS, GLOW_RADIUS]);
        let c_lo = BlockPos::new(lo[0], lo[1], lo[2]).chunk();
        let c_hi = BlockPos::new(hi[0], hi[1], hi[2]).chunk();
        for cx in c_lo.x..=c_hi.x {
            let ox = cx * side;
            let lx0 = (lo[0].max(ox) - ox) as u8;
            let lx1 = (hi[0].min(ox + side - 1) - ox) as u8;
            for cy in c_lo.y..=c_hi.y {
                let oy = cy * side;
                let ly0 = (lo[1].max(oy) - oy) as u8;
                let ly1 = (hi[1].min(oy + side - 1) - oy) as u8;
                for cz in c_lo.z..=c_hi.z {
                    let cpos = ChunkPos::new(cx, cy, cz);
                    let Some(chunk) = self.terrain.chunks.get(&cpos) else {
                        continue;
                    };
                    let max_emit = chunk
                        .present()
                        .filter_map(|id| self.flags.get(id.0 as usize))
                        .map(|f| f.emission)
                        .max()
                        .unwrap_or(0);
                    if max_emit <= best {
                        continue;
                    }
                    let oz = cz * side;
                    let lz0 = (lo[2].max(oz) - oz) as u8;
                    let lz1 = (hi[2].min(oz + side - 1) - oz) as u8;
                    let limit = max_emit.saturating_sub(best);
                    for lx in lx0..=lx1 {
                        let dx = (ox + Coord::from(lx) - p[0]).unsigned_abs() as u8;
                        if dx >= limit {
                            continue;
                        }
                        for ly in ly0..=ly1 {
                            let dxy = dx + (oy + Coord::from(ly) - p[1]).unsigned_abs() as u8;
                            if dxy >= limit {
                                continue;
                            }
                            for lz in lz0..=lz1 {
                                let d = dxy + (oz + Coord::from(lz) - p[2]).unsigned_abs() as u8;
                                if d >= max_emit.saturating_sub(best) {
                                    continue;
                                }
                                let id = chunk.get(LocalPos::new(lx, ly, lz));
                                let emit = self.flags.get(id.0 as usize).map_or(0, |f| f.emission);
                                best = best.max(emit.saturating_sub(d));
                            }
                        }
                    }
                }
            }
        }
        best
    }
}

impl Ground for ServerGround<'_> {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        let f = self.flags_at(p)?;
        let view = TerrainView(&self.terrain.chunks);
        let top = self.hulls.hull_top(&view, BlockPos::new(p[0], p[1], p[2]));
        Some(top.map_or(Cell::whole(f.solid, f.liquid), Cell::up_to))
    }

    fn cavern(&self, p: [Coord; 3]) -> bool {
        // 与地形岩石种类对齐。第一层顶板必须是岩石，不能穿过屋顶或未加载区块。
        if !self.flags_at(shift(p, [0, -1, 0])).is_some_and(|f| f.rock) {
            return false;
        }
        for dy in 0..=SKY_SCAN {
            let Some(f) = self.flags_at(shift(p, [0, dy, 0])) else {
                return false;
            };
            if f.solid || f.liquid {
                return dy >= 2 && f.rock;
            }
        }
        false
    }

    fn light(&self, p: [Coord; 3]) -> u8 {
        let sky = if self.open_sky(p) {
            15u8.saturating_sub(self.penalty)
        } else {
            0
        };
        if sky >= 15 {
            return sky;
        }
        self.glow(p, sky)
    }

    fn suffocates(&self, p: [Coord; 3]) -> bool {
        self.flags_at(p)
            .is_some_and(|f| f.solid && f.opaque && !f.liquid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Chunk;

    #[test]
    fn light_short_circuits_open_sky_and_matches_glow_across_chunk_boundary() {
        let flags = [
            Flags::default(),
            Flags {
                solid: true,
                opaque: true,
                ..Flags::default()
            },
            Flags {
                emission: 14,
                ..Flags::default()
            },
        ];
        let hulls = WalkDefs::with_capacity(3);
        let mut terrain = TerrainSnapshot::default();
        let mut c0 = Chunk::default();
        let mut c1 = Chunk::default();
        let side = coord(CHUNK_SIZE);
        // 遮挡 (15, 1, 2) 上方天空，不放光源。
        c0.set(LocalPos::new(15, 4, 2), BlockId(1));
        terrain.chunks.insert(ChunkPos::new(0, 0, 0), c0);
        terrain.chunks.insert(ChunkPos::new(1, 0, 0), c1.clone());

        let day = ServerGround {
            terrain: &terrain,
            flags: &flags,
            hulls: &hulls,
            penalty: 0,
        };
        assert_eq!(day.light([14, 1, 2]), 15);
        assert_eq!(day.light([side - 1, 1, 2]), 0);

        // 跨区块边界在 (18, 2, 3) 放置发光方块（曼哈顿距离 = 3 + 1 + 1 = 5，预期亮度 9）。
        c1.set(LocalPos::new(2, 2, 3), BlockId(2));
        terrain.chunks.insert(ChunkPos::new(1, 0, 0), c1);
        let covered = ServerGround {
            terrain: &terrain,
            flags: &flags,
            hulls: &hulls,
            penalty: 0,
        };
        assert_eq!(covered.light([side - 1, 1, 2]), 9);
        // 天空光受天气扣减为 11 时取二者较大值。
        let storm = ServerGround {
            terrain: &terrain,
            flags: &flags,
            hulls: &hulls,
            penalty: 4,
        };
        assert_eq!(storm.light([14, 1, 2]), 11);
        assert_eq!(storm.light([side - 1, 1, 2]), 9);
    }
}
