//! 从客户端准星落点到点击放置，薄层使用真实外形，整格替换后直接接地。
use glam::Vec3;
use mw_player::{raycast, right_click, CellVec, UseAction, VoxelView, WorldView};
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World};
use mw_worldgen::Palette;

#[test]
fn click_replaces_the_slope_at_the_hit_cell_without_a_gap() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg)
        .unwrap()
        .with_loose_layers(&mut reg)
        .unwrap();
    let mut world = World::new();
    let pos = BlockPos::new(4, 4, 4);
    world.insert_chunk(pos.chunk(), Chunk::default());
    world.set_block(BlockPos::new(4, 3, 4), p.dirt);
    let cell = CellVec::new(4, 4, 4);
    for n in 1..=7 {
        let id = reg.lookup(&format!("base:loose_snow_{n}")).unwrap();
        world.set_block(pos, id);
        let view = WorldView::new(&world, &reg);
        let hit = raycast(&view, Vec3::new(4.5, 6.0, 4.5), Vec3::NEG_Y, 4.0).unwrap();
        assert_eq!(hit.cell, cell);
        assert!((hit.distance - (2.0 - n as f32 / 8.0)).abs() < 0.001);
        assert!(view.collision_boxes(cell).is_some());
        let action = right_click(&view, &hit, false, true, None);
        assert_eq!(action, Some(UseAction::Place(cell)));
        world.set_block(pos, p.stone);
        let view = WorldView::new(&world, &reg);
        let hit = raycast(&view, Vec3::new(4.5, 6.0, 4.5), Vec3::NEG_Y, 4.0).unwrap();
        assert_eq!(
            right_click(&view, &hit, false, true, None),
            Some(UseAction::Place(cell + CellVec::Y))
        );
    }
}
