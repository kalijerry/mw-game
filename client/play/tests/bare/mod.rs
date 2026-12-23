//! 不开世界的测试夹具：默认装配的物品表、配方表和一排刚放下的方块。
#![allow(dead_code)]

use mw_items::{ItemRegistry, RecipeRegistry};
use mw_play::{default_blocks, default_items, Industry};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

/// 游戏默认装配出的物品表与配方表。
pub fn catalog() -> (ItemRegistry, RecipeRegistry) {
    default_items().unwrap()
}

/// 把 `names` 隔一格放一个，交给工业侧登记。返回工业侧和各自的位置。
pub fn placed(names: &[&str]) -> (Industry, Vec<BlockPos>) {
    let reg = default_blocks().unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    for x in 0..=(2 * names.len() as i32 / 16) {
        world.insert_chunk(ChunkPos::new(coord(x), 0, 0), Chunk::filled(AIR));
    }
    world.drain_events();
    let at = |i: usize| BlockPos::new(coord(2 * i as i32), 1, 1);
    for (i, name) in names.iter().enumerate() {
        let id = reg.lookup(&format!("base:{name}"));
        world.set_block(at(i), id.unwrap_or_else(|| panic!("缺少方块 {name}")));
    }
    let events = world.drain_events();
    ind.apply(&world, &events);
    (ind, (0..names.len()).map(at).collect())
}
