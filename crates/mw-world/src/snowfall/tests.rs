//! `snowfall` 单元测试。

use super::*;
use crate::{Aabb, BlockDef, Chunk, Registry, Shape, World};
use std::sync::Arc;

fn scene() -> (World, Registry, BlockId) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut layer = BlockDef::solid(SNOW_LAYER, 2);
    (layer.solid, layer.opaque) = (false, false);
    layer.shape = Shape::Boxes(Arc::from([Aabb::new([0, 0, 0], [32, 4, 32])]));
    let layer = reg.register(layer).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for x in 0..16 {
        for z in 0..16 {
            world.set_block(BlockPos::new(x, 3, z), stone);
        }
    }
    (world, reg, layer)
}

fn fall(world: &mut World, reg: &Registry, steps: u64, kind: Precipitation) -> usize {
    let mut placed = 0;
    for step in 0..steps {
        let cells = snowfall(world, reg, 7, step, [ChunkPos::new(0, 0, 0)], |_, _| kind);
        placed += cells.len();
        for (p, b) in cells {
            world.set_block(p, b);
        }
    }
    placed
}

#[test]
fn open_ground_in_cold_places_fills_up_slowly_with_one_layer() {
    let (mut world, reg, layer) = scene();
    let first = fall(&mut world, &reg, PERIOD, Precipitation::Snow);
    assert!((1..=BATCH as usize).contains(&first), "{first}");
    let after = fall(&mut world, &reg, 1200, Precipitation::Snow) + first;
    assert!((200..=256).contains(&after), "{after}");
    let count = |y| {
        (0..16)
            .flat_map(|x| (0..16).map(move |z| BlockPos::new(x, y, z)))
            .filter(|&p| world.block(p) == Some(layer))
            .count()
    };
    assert_eq!((count(4), count(5)), (after, 0));
}

#[test]
fn layers_melt_slowly_once_the_sky_clears() {
    let (mut world, reg, layer) = scene();
    let laid = fall(&mut world, &reg, 1200, Precipitation::Snow);
    let left = |world: &World| {
        (0..16)
            .flat_map(|x| (0..16).map(move |z| BlockPos::new(x, 4, z)))
            .filter(|&p| world.block(p) == Some(layer))
            .count()
    };
    let melt = |world: &mut World, steps| {
        for step in 0..steps {
            for (p, b) in snowmelt(world, &reg, 7, step, [ChunkPos::new(0, 0, 0)]) {
                world.set_block(p, b);
            }
        }
    };
    melt(&mut world, MELT_PERIOD);
    assert!(left(&world) >= laid - BATCH as usize);
    assert!(left(&world) < laid);
    melt(&mut world, 12_000);
    assert_eq!(left(&world), 0);
}

#[test]
fn dry_and_rainy_places_get_no_snow() {
    for kind in [Precipitation::None, Precipitation::Rain] {
        let (mut world, reg, _) = scene();
        assert_eq!(fall(&mut world, &reg, 100, kind), 0);
    }
}

#[test]
fn steps_are_counted_once_and_catch_up_is_bounded() {
    assert_eq!(snow_steps(0, 999), 1..1);
    assert_eq!(snow_steps(999, 1000), 1..2);
    assert_eq!(snow_steps(1000, 1500), 2..2);
    assert_eq!(snow_steps(0, 3000), 1..4);
    assert_eq!(snow_steps(0, 100_000).count(), 10);
}
