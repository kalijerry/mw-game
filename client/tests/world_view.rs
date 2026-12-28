//! 不启动游戏局，直接用区块和方块表验收场景查询。
use glam::DVec3;
use mw_player::CellVec;
use mw_scene::voxel::world_view::{LightLevels, WorldView};
use mw_world::{
    Aabb, Arms, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, FluidClass, FluidSpec, PartBox,
    PartsShape, Registry, Shape, Tilt, World, AIR, CHUNK_VOLUME,
};

#[test]
fn loaded_cells_and_queries_distinguish_missing_light() {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut world = World::new();
    let at = BlockPos::new(-4_000_000_001, -1, -1);
    let chunk = at.chunk();
    let feet = CellVec::new(at.x, 0, at.z);
    let view = WorldView::new(&world, &reg);
    assert!(!view.has_blocks(chunk));
    assert!(!view.each_cell(chunk, |_, _, _| panic!("未加载的区块不应回调")));
    world.insert_chunk(chunk, Chunk::default());
    assert!(!WorldView::new(&world, &reg).has_blocks(chunk));
    world.set_block(at, stone);
    let view = WorldView::new(&world, &reg);
    assert!(view.has_blocks(chunk));
    let mut count = 0;
    assert!(view.each_cell(chunk, |i, block, light| {
        assert_eq!(i, count);
        assert_eq!(block, if i == CHUNK_VOLUME - 1 { stone } else { AIR });
        assert_eq!(light, 0xf0);
        count += 1;
    }));
    assert_eq!(count, CHUNK_VOLUME);
    assert_eq!(view.light_at(feet), None);
    assert!(view.lit_ground(feet, 0, 15).is_empty());

    let above = at.offset([0, 1, 0]).chunk();
    world.insert_chunk(above, Chunk::default());
    let mut data = Box::new([0; CHUNK_VOLUME]);
    data[255] = 0xa3;
    world.set_light_chunk(above, data);
    let view = WorldView::new(&world, &reg);
    assert_eq!(view.light_at(feet), Some(LightLevels { sky: 10, block: 3 }));
    assert_eq!(view.lit_ground(feet, 3, 3), [feet]);
    assert!(view.lit_ground(feet, 4, 15).is_empty());
    assert!(view.each_cell(above, |i, _, light| {
        assert_eq!(light, if i == 255 { 0xa3 } else { 0 });
    }));
}

#[test]
fn connections_cross_the_origin_only_when_both_chunks_are_loaded() {
    let mut reg = Registry::new();
    let core = PartBox {
        aabb: Aabb::new([12; 3], [20; 3]),
        textures: [1; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    };
    let arms = Arms {
        group: 0,
        boxes: Default::default(),
    };
    let link = reg
        .register(BlockDef {
            shape: Shape::Parts(PartsShape::new(vec![core], Some(arms)).unwrap().into()),
            ..BlockDef::solid("base:link", 1)
        })
        .unwrap();
    let mut world = World::new();
    let west = BlockPos::new(-1, 0, 0);
    let east = west.offset([1, 0, 0]);
    world.insert_chunk(west.chunk(), Chunk::default());
    world.set_block(west, link);
    assert_eq!(WorldView::new(&world, &reg).links(west), 0);
    world.insert_chunk(east.chunk(), Chunk::default());
    world.set_block(east, link);
    let view = WorldView::new(&world, &reg);
    assert_eq!(view.links(west), 1);
    assert_eq!(view.links(east), 2);
}

fn liquid(reg: &mut Registry, name: &str, class: FluidClass) -> BlockId {
    let kind = reg
        .register_fluid(FluidSpec {
            name: name.into(),
            texture: 1,
            class,
            max_flow: 7,
            tick_interval: 5,
            infinite: false,
            translucent: class == FluidClass::Water,
            emission: if class == FluidClass::Water { 0 } else { 15 },
            light_filter: 0,
        })
        .unwrap();
    reg.fluid_block(kind, 8).unwrap()
}

#[test]
fn camera_follows_water_column_and_checks_hull_only_in_water() {
    let mut reg = Registry::new();
    let water = liquid(&mut reg, "base:water", FluidClass::Water);
    let lava = liquid(&mut reg, "base:lava", FluidClass::Lava);
    let mut world = World::new();
    let eye = DVec3::new(-0.5, -0.5, -0.5);
    let bottom = BlockPos::new(-1, -1, -1);
    let top = bottom.offset([0, 1, 0]);
    for at in [bottom, top] {
        world.insert_chunk(at.chunk(), Chunk::default());
        world.set_block(at, water);
    }
    world.set_light_chunk(bottom.chunk(), Box::new([0xf3; CHUNK_VOLUME]));
    let view = WorldView::new(&world, &reg);
    assert_eq!(view.liquid_top([-1, -1, -1]), Some(0.));
    assert_eq!(view.submerged_at(eye, || true), None);
    let water = view.submerged_at(eye, || false).unwrap();
    assert_eq!((water.surface, water.sky, water.lamp), (0.875, 1., 0.2));
    assert!(!view.head_in_lava(eye));
    assert_eq!(
        view.submerged_at(eye.with_y(0.875), || unreachable!()),
        None
    );
    world.set_block(bottom, lava);
    let view = WorldView::new(&world, &reg);
    assert!(view.head_in_lava(eye));
    assert_eq!(view.submerged_at(eye, || unreachable!()), None);
}
