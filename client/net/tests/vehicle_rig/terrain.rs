//! 联机载具测试的地形：石头平地上的小车、一条水道和一段到头的铁轨。
use super::{MILL, TRUNK};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;

pub const FLOOR: i32 = 4;
/// 铁轨在这一列。
pub const TRACK: i32 = 14;
pub const CORE: BlockPos = BlockPos { x: 8, y: 7, z: 9 };

pub fn chunks() -> Vec<ChunkPos> {
    let row = |z| (-1..=1).map(move |x| ChunkPos::new(x, 0, z));
    (-6..=5).flat_map(row).collect()
}

/// 东边是一条南北向、一格深的水道，石头平地上停着一辆朝北的小车，后半截是能站人的平板。
pub fn terrain(blocks: &Registry) -> BTreeMap<ChunkPos, Chunk> {
    let id = |name: &str| blocks.lookup(name).unwrap();
    let mut all: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for c in chunks() {
        let chunk = all.entry(c).or_default();
        for x in 0..16 {
            for z in 0..16 {
                let bed = if c.x == 1 { "base:water" } else { "base:stone" };
                chunk.set(BlockPos::new(x, coord(FLOOR), z).local(), id(bed));
                chunk.set(
                    BlockPos::new(x, coord(FLOOR - 1), z).local(),
                    id("base:stone"),
                );
            }
        }
    }
    // 往南的铁轨：起步处几格普通的，五格加速，再滑一段到 z = 18 为止。
    for z in 6..18 {
        let kind = match z {
            9..=13 => "base:rail_booster",
            _ => "base:rail",
        };
        let p = BlockPos::new(coord(TRACK), coord(FLOOR + 1), coord(z));
        all.entry(p.chunk()).or_default().set(p.local(), id(kind));
    }
    let mut put = |d: [i32; 3], block| {
        let p = CORE.offset(d);
        all.entry(p.chunk()).or_default().set(p.local(), block);
    };
    for x in -1..=1 {
        for z in -3..=3 {
            put([x, -1, z], id("base:planks"));
        }
    }
    for x in [-2, 2] {
        for z in [-3, 3] {
            put([x, -1, z], id("base:planks"));
            put([x, -2, z], id("base:vehicle_wheel"));
        }
    }
    // 车尾甲板上多放一块木板，挖下来正好掉在甲板上。
    put([1, 0, 3], id("base:planks"));
    put(TRUNK, id("base:chest"));
    put(MILL, id("base:crusher"));
    put([0, 0, -2], id("base:vehicle_engine"));
    put(
        [0, 0, 0],
        blocks.variant(id("base:vehicle_core"), 2).unwrap(),
    );
    all
}
