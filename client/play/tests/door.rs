//! 两格高木门的配方、放置净空与开关性质。右键、挖掉、存档和失支撑见联机台架 survival/doors、support。

mod kit;
use glam::Vec3;
use kit::cfg;
use mw_items::{Grid, ItemStack};
use mw_play::{
    default_items, place_door, toggle_door, DoorIds, PackConfig, ThreadBudget, VoxelGame,
};
use mw_player::{CellVec, Medium, VoxelView, WorldView};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, World, AIR};
use std::sync::Arc;

#[test]
fn wooden_door_crafts_in_workbench_and_not_in_hand_grid() {
    let (items, recipes) = default_items().unwrap();
    let plank = items.id("plank").unwrap();
    let door = items.id("wooden_door").unwrap();
    assert_eq!(items.get(door).name, "木门");
    assert_eq!(items.get(door).max_stack, 16);

    let mut bench = Grid::new(3, 3);
    for slot in [0, 1, 3, 4, 6, 7] {
        bench.cells.set(slot, Some(ItemStack::new(plank, 1)));
    }
    assert_eq!(
        bench.craft_once(&items, &recipes),
        Some(ItemStack::new(door, 1))
    );

    let mut hand = Grid::new(2, 2);
    for slot in 0..4 {
        hand.cells.set(slot, Some(ItemStack::new(plank, 1)));
    }
    assert_ne!(
        hand.find(&recipes).map(|r| r.id.as_str()),
        Some("wooden_door")
    );
}

#[test]
fn door_placement_checks_support_clearance_and_collision_properties() {
    struct Empty;
    impl ChunkSource for Empty {
        fn generate(&self, _: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }
    // 只借它登记好的方块表，不推进模拟。
    let game = VoxelGame::open_remote_with_budget(
        &Default::default(),
        Arc::new(Empty),
        Vec3::ZERO,
        cfg(),
        PackConfig::sandbox_only(),
        ThreadBudget {
            sim: 1,
            chunks: 1,
            reserved: 1,
        },
    )
    .unwrap();
    let reg = game.registry();
    let ids = DoorIds::lookup(reg).expect("纯沙盒也应注册木门方块");
    let stone = reg.lookup("base:stone").unwrap();

    let mut world = World::default();
    let base = BlockPos::new(0, 10, 0);
    for dy in -1..=3 {
        world.insert_chunk(base.offset([0, dy, 0]).chunk(), Chunk::filled(AIR));
    }
    assert!(!place_door(&mut world, reg, base, |_| false));
    world.set_block(base.offset([0, -1, 0]), stone);
    world.set_block(base.offset([0, 1, 0]), stone);
    assert!(!place_door(&mut world, reg, base, |_| false));
    world.set_block(base.offset([0, 1, 0]), AIR);
    assert!(!place_door(&mut world, reg, base, |p| p == base));
    assert!(!place_door(&mut world, reg, base, |p| p == base.offset([0, 1, 0])));
    assert!(place_door(&mut world, reg, base, |_| false));
    assert_eq!(world.block(base), Some(ids.lower_closed));
    assert_eq!(world.block(base.offset([0, 1, 0])), Some(ids.upper_closed));

    let view = WorldView::new(&world, reg);
    assert!(reg.is_solid(ids.lower_closed) && reg.is_solid(ids.upper_closed));
    assert_eq!(view.medium(CellVec::new(0, 10, 0)), Medium::Solid);
    assert_eq!(view.medium(CellVec::new(0, 11, 0)), Medium::Solid);
    assert!(view.usable(CellVec::new(0, 10, 0)) && view.usable(CellVec::new(0, 11, 0)));

    assert_eq!(
        toggle_door(&mut world, reg, base.offset([0, 1, 0])),
        Some(true)
    );
    assert_eq!(world.block(base), Some(ids.lower_open));
    assert_eq!(world.block(base.offset([0, 1, 0])), Some(ids.upper_open));
    let view = WorldView::new(&world, reg);
    assert!(!reg.is_solid(ids.lower_open) && !reg.is_solid(ids.upper_open));
    assert_eq!(view.medium(CellVec::new(0, 10, 0)), Medium::Air);
    assert_eq!(view.medium(CellVec::new(0, 11, 0)), Medium::Air);
    assert!(view.selectable(CellVec::new(0, 10, 0)) && view.selectable(CellVec::new(0, 11, 0)));

    assert_eq!(toggle_door(&mut world, reg, base), Some(false));
    assert_eq!(world.block(base), Some(ids.lower_closed));
    assert_eq!(world.block(base.offset([0, 1, 0])), Some(ids.upper_closed));
}
