//! 底座主线世界生成集成测试共用辅助函数。

use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, Registry, AIR};
use mw_worldgen::{digest, MainlineBlocks, Palette, WorldGen};
use std::collections::BTreeMap;

/// 冻结的 9 个底座主线方块名称（末尾追加顺序）。
pub const MAINLINE_BLOCK_NAMES: [&str; 9] = [
    "base:ore_deep_crystal",
    "base:rift_stone",
    "base:cinder_portal",
    "base:sanctum_brick",
    "base:sanctum_pedestal",
    "base:sanctum_pedestal_lit",
    "base:sanctum_portal",
    "base:sanctum_crystal",
    "base:return_portal",
];

pub fn setup_with_mainline() -> (Registry, Palette, MainlineBlocks) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).expect("register palette");
    for name in MAINLINE_BLOCK_NAMES {
        reg.register(BlockDef::solid(name, 0))
            .expect("append mainline block");
    }
    let blocks = MainlineBlocks::from_registry(&reg);
    assert!(!blocks.is_empty());
    (reg, palette, blocks)
}

pub fn block_at(gen: &WorldGen, x: Coord, y: Coord, z: Coord) -> BlockId {
    let pos = BlockPos::new(x, y, z);
    gen.chunk(pos.chunk()).get(pos.local())
}

pub fn digests_in_order(gen: &WorldGen, list: &[ChunkPos]) -> BTreeMap<ChunkPos, u64> {
    list.iter()
        .copied()
        .map(|pos| (pos, digest(&gen.chunk(pos))))
        .collect()
}

pub fn assert_same_order_independent(gen: &WorldGen, list: &[ChunkPos]) {
    let fwd = digests_in_order(gen, list);
    let rev_list: Vec<ChunkPos> = list.iter().copied().rev().collect();
    let rev = digests_in_order(gen, &rev_list);
    assert_eq!(fwd, rev, "reverse chunk order must match forward order");
}

pub fn assert_safe_stand(
    reg: &Registry,
    gen: &WorldGen,
    lava: BlockId,
    pos: [Coord; 3],
    label: &str,
) {
    let [x, y, z] = pos;
    let below = block_at(gen, x, y - 1, z);
    assert!(reg.is_solid(below), "{label}: ground must be solid");
    assert_ne!(below, lava, "{label}: ground must not be lava");
    for dy in 0..2 {
        let b = block_at(gen, x, y + dy, z);
        assert_eq!(b, AIR, "{label}: headroom dy={dy} must be air");
        assert_ne!(b, lava, "{label}: headroom dy={dy} must not be lava");
    }
}
