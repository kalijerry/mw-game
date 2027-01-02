//! 把世界方块说成物理要的地形。
use crate::catalog::Catalog;
use mw_motion::Pose;
use mw_vehicle::{Cell3, Ground};
use mw_world::{coord, delta3, BlockAccess, BlockId, BlockPos, Chunk, ChunkPos, Coord, CHUNK_SIZE};
use std::cell::Cell;

type ChunkCache<'a> = [Cell<Option<(ChunkPos, &'a Chunk)>>; 64];

/// 把泛型引用转成动态接口，让物理步主循环只编进 `mw-fleet` 一份。
pub(crate) struct WorldRef<'a, W: ?Sized>(pub &'a W);

impl<W: BlockAccess + ?Sized> BlockAccess for WorldRef<'_, W> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.0.chunk_ref(pos)
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.0.is_uniform_air(pos)
    }
}

/// 能逐块取到区块的世界都行：单机是整个世界，服务端是地形快照。
pub(crate) struct Land<'a> {
    pub world: &'a dyn BlockAccess,
    pub catalog: &'a Catalog,
    /// 物理的原点在世界哪一格。
    pub origin: [Coord; 3],
    /// 只在当前物理步内借用。沿水柱或扫描地形时不必为每格查一次区块表。
    pub chunks: ChunkCache<'a>,
}

/// 离 `origin` 这么多格的是世界哪一格。超出世界时没有。
pub(crate) fn out(origin: [Coord; 3], at: Cell3) -> Option<BlockPos> {
    let [x, y, z] = [0, 1, 2].map(|i| origin[i].checked_add(coord(at[i])));
    Some(BlockPos::new(x?, y?, z?))
}

pub(crate) fn pos([x, y, z]: Cell3) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

/// 外形里记的格子坐标。
pub(crate) fn seen_pos([x, y, z]: [Coord; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

pub(crate) fn cell(p: BlockPos) -> Cell3 {
    delta3([p.x, p.y, p.z], [0; 3])
}

impl<'a> Land<'a> {
    fn chunk(&self, pos: ChunkPos) -> Option<&'a Chunk> {
        let index = (pos.x & 3) + ((pos.y & 3) << 2) + ((pos.z & 3) << 4);
        let slot = &self.chunks[index as usize];
        if let Some((key, chunk)) = slot.get() {
            if key == pos {
                return Some(chunk);
            }
        }
        let chunk = self.world.chunk_ref(pos)?;
        slot.set(Some((pos, chunk)));
        Some(chunk)
    }

    fn block(&self, at: Cell3) -> Option<BlockId> {
        let pos = out(self.origin, at)?;
        match self.chunk(pos.chunk()) {
            Some(chunk) => Some(chunk.get(pos.local())),
            None => self.world.block(pos),
        }
    }

    /// 从相邻格起，找水柱的上沿。向下不能穿过未加载的区块。
    fn water_edge(&self, [x, mut y, z]: Cell3, wet: bool, mut left: i32) -> Option<f32> {
        let step = if wet { 1 } else { -1 };
        while left > 0 {
            let next = y + step;
            let Some(pos) = out(self.origin, [x, next, z]) else {
                return wet.then_some(y as f32 + 1.0);
            };
            let mut local = pos.local();
            let available = if wet {
                CHUNK_SIZE - i32::from(local.y)
            } else {
                i32::from(local.y) + 1
            };
            let mut n = left.min(available);
            let edge = |i| (y + step * i + i32::from(wet)) as f32;
            if let Some(chunk) = self.chunk(pos.chunk()) {
                if let Some(id) = chunk.uniform() {
                    if self.catalog.liquid(id) != wet {
                        return Some(edge(0));
                    }
                } else {
                    let start = i32::from(local.y);
                    for i in 0..n {
                        local.y = (start + step * i) as u8;
                        if self.catalog.liquid(chunk.get(local)) != wet {
                            return Some(edge(i));
                        }
                    }
                }
            } else {
                // 有些视图只提供逐格查询。
                let Some(id) = self.world.block(pos) else {
                    return wet.then_some(edge(0));
                };
                if self.catalog.liquid(id) != wet {
                    return Some(edge(0));
                }
                n = 1;
            }
            y += n * step;
            left -= n;
        }
        None
    }
}

impl Ground for Land<'_> {
    /// 没加载的地方当实心，载具不会掉出尚未生成的地面。
    fn solid(&self, at: Cell3) -> bool {
        self.block(at).is_none_or(|b| self.catalog.solid(b))
    }

    fn toughness(&self, at: Cell3) -> f32 {
        self.block(at)
            .map_or(f32::MAX, |b| self.catalog.toughness(b))
    }

    /// 自己泡在水里就往上找液面，否则往下找最近的一片水。
    fn water(&self, at: Cell3, reach: i32) -> Option<f32> {
        let wet = self.block(at).is_some_and(|b| self.catalog.liquid(b));
        self.water_edge(at, wet, if wet { 256 } else { reach })
    }

    fn water_span(&self, at: Cell3, reach: i32) -> (i32, i32, Option<f32>) {
        let wet = self.block(at).is_some_and(|b| self.catalog.liquid(b));
        let Some(level) = self.water_edge(at, wet, if wet { 256 } else { reach }) else {
            return (at[1], at[1], None);
        };
        let top = level as i32;
        if wet {
            return (at[1], (top - 1).max(at[1]), Some(level));
        }
        let water_y = top - 1;
        let mut hi = at[1];
        if let Some(pos) = out(self.origin, at) {
            if let Some(chunk) = self.chunk(pos.chunk()) {
                let mut local = pos.local();
                let start = i32::from(local.y);
                let room = (CHUNK_SIZE - 1 - start)
                    .min(water_y.saturating_add(reach).saturating_sub(at[1]));
                if room > 0 {
                    if chunk.uniform().is_some() {
                        hi = at[1].saturating_add(room);
                    } else {
                        for i in 1..=room {
                            local.y = (start + i) as u8;
                            if self.catalog.liquid(chunk.get(local)) {
                                break;
                            }
                            hi = at[1].saturating_add(i);
                        }
                    }
                }
            }
        }
        (water_y.min(at[1]), hi, Some(level))
    }

    fn empty(&self, lo: Cell3, hi: Cell3) -> bool {
        // 物理按区块大小来问，两头落在同一个区块里。
        let (Some(a), Some(b)) = (out(self.origin, lo), out(self.origin, hi)) else {
            return false;
        };
        let (a, b) = (a.chunk(), b.chunk());
        a == b && self.world.chunk_ref(a).is_some() && self.world.is_uniform_air(a)
    }
}

/// 载具外面两格以内的区块是不是都加载了。
pub(crate) fn loaded(world: &dyn BlockAccess, pose: &Pose, (lo, hi): (Cell3, Cell3)) -> bool {
    required(pose, (lo, hi)).all(|at| world.chunk_ref(at).is_some())
}

fn required(pose: &Pose, (lo, hi): (Cell3, Cell3)) -> impl Iterator<Item = ChunkPos> {
    footprint(pose, (lo.map(|v| v - 2), hi.map(|v| v + 2)))
}

impl crate::Fleet {
    /// 按当前姿态列出解除冻结所需的区块，含船体外两格。宿主仍需自行限制加载预算。
    pub fn physics_chunks(&self, key: crate::SpaceKey) -> impl Iterator<Item = ChunkPos> + '_ {
        self.berths
            .get(&key)
            .into_iter()
            .flat_map(|b| required(&self.pose_of(b), b.bounds))
    }
}

/// 一个范围摆在世界里时碰到的区块。
pub(crate) fn footprint(pose: &Pose, (lo, hi): (Cell3, Cell3)) -> impl Iterator<Item = ChunkPos> {
    let corners: [[f64; 3]; 8] = std::array::from_fn(|i| {
        let pick = |k: usize| {
            if i >> k & 1 == 0 {
                f64::from(lo[k])
            } else {
                f64::from(hi[k]) + 1.0
            }
        };
        pose.point_out([pick(0), pick(1), pick(2)])
    });
    let [x, y, z] = [0, 1, 2].map(|k| {
        let edge = |f: fn(f64, f64) -> f64| {
            let v = corners.iter().map(|c| c[k]).reduce(f).unwrap_or(0.0);
            (v.floor() as Coord).div_euclid(coord(CHUNK_SIZE))
        };
        edge(f64::min)..=edge(f64::max)
    });
    x.flat_map(move |x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| ChunkPos::new(x, y, z)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, BlockRegistry, Registry, World, AIR};

    struct ByCell<'a>(&'a World);

    impl BlockAccess for ByCell<'_> {
        fn block(&self, pos: BlockPos) -> Option<BlockId> {
            self.0.block(pos)
        }
    }

    #[test]
    fn water_column_crosses_chunk_edges_but_not_unloaded_gaps() {
        let mut registry = Registry::new();
        let mut fluid = BlockDef::solid("base:water", 0);
        (fluid.solid, fluid.liquid) = (false, true);
        let water = registry.register(fluid).unwrap();
        let catalog = Catalog::read(&registry, registry.len(), |_| false);
        let mut world = World::new();
        for y in -5..=5 {
            if y != 2 {
                let block = if y < 0 || y == 3 { water } else { AIR };
                world.insert_chunk(ChunkPos::new(-1, y, 0), Chunk::filled(block));
            }
        }
        world.set_block(BlockPos::new(-1, 7, 0), water).unwrap();
        let slow = ByCell(&world);
        for view in [&world as &dyn BlockAccess, &slow] {
            let land = Land {
                world: view,
                catalog: &catalog,
                origin: [-1, 0, 0],
                chunks: std::array::from_fn(|_| Default::default()),
            };
            for y in -84..=96 {
                let wet = |h| world.block(BlockPos::new(-1, coord(h), 0)) == Some(water);
                for reach in [0, 1, 15, 16, 17, 80] {
                    let top = if wet(y) {
                        (y..y + 256).find(|&h| !wet(h + 1))
                    } else {
                        (y - reach..y)
                            .rev()
                            .take_while(|&h| world.block(BlockPos::new(-1, coord(h), 0)).is_some())
                            .find(|&h| wet(h))
                    };
                    let expected = top.map(|h| h as f32 + 1.0);
                    assert_eq!(land.water([0, y, 0], reach), expected);
                    let (lo, hi, got) = land.water_span([0, y, 0], reach);
                    assert!(lo <= y && y <= hi && got == expected);
                    for h in lo..=hi {
                        assert_eq!(land.water([0, h, 0], reach), got);
                    }
                }
            }
        }
    }
}
