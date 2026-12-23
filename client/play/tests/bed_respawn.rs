//! 床铺合成与登记。玩法验收在 `client/glue/tests/hosted/beds.rs`。

mod kit;
use kit::cfg;
use mw_items::{Grid, ItemStack};
use mw_play::{PackConfig, VoxelGame};
use mw_world::{BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

/// 只为读内容表：接一个空的区块来源。
fn content() -> VoxelGame {
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

#[test]
fn bed_is_craftable_at_workbench_and_stacks_to_one() {
    let g = content();
    let bed = g.items().id("bed").unwrap();
    assert_eq!(g.items().max_stack(bed), 1);
    let mut grid = Grid::new(3, 3);
    let fiber = g.items().id("fiber").unwrap();
    let plank = g.items().id("plank").unwrap();
    for slot in [0, 1, 2] {
        grid.cells.set(slot, Some(ItemStack::new(fiber, 1)));
    }
    for slot in [3, 4, 5] {
        grid.cells.set(slot, Some(ItemStack::new(plank, 1)));
    }
    let crafted = grid.craft_once(g.recipes()).expect("床配方应可合成");
    assert_eq!((crafted.item, crafted.count), (bed, 1));
    assert!(g.registry().lookup("base:bed").is_some());
}
