//! 雨雪应停在从上方遇到的第一个遮挡处。水能透过天光，不能透过降水。
use mw_scene::voxel::rain::{Precipitation, RainCover, SHELTERED, SIDE};
use mw_world::{
    surface_y, BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord,
    FloodLight, FluidClass, FluidSpec, LightEngine, Registry, World, AIR,
};
use std::cell::Cell;
use std::time::Instant;

/// 与地形的水相同，流体不会额外衰减天光。透明实心层托住水，下面是空气。
fn pool() -> (World, Registry, BlockId) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let support = reg
        .register(BlockDef {
            opaque: false,
            translucent: true,
            ..BlockDef::solid("base:clear_support", 2)
        })
        .unwrap();
    let kind = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 3,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 0,
        })
        .unwrap();
    let water = reg.fluid_block(kind, 8).unwrap();
    let mut world = World::new();
    for x in -1..=0 {
        for z in -1..=0 {
            for y in -1..=1 {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for x in -16..16 {
        for z in -16..16 {
            world.set_block(BlockPos::new(x, -8, z), stone);
            world.set_block(BlockPos::new(x, 4, z), support);
            world.set_block(BlockPos::new(x, 5, z), water);
        }
    }
    FloodLight.update(&mut world, &reg);
    (world, reg, water)
}

fn refresh(c: &mut RainCover, world: &World, reg: &Registry, kind: Precipitation) -> usize {
    let calls = Cell::new(0);
    c.refresh(
        [0.; 3],
        4,
        |[x, y, z]| {
            calls.set(calls.get() + 1);
            let p = BlockPos::new(x, y, z);
            let sky = world.light_chunk(p.chunk())?[p.local().index()] >> 4;
            Some(sky == 15 && surface_y(world, reg, p).is_none())
        },
        |[x, y, z]| {
            surface_y(world, reg, BlockPos::new(x, y - 1, z)).map_or(0., |top| y as f32 - top + 0.1)
        },
        |_, _| kind,
    );
    calls.get()
}

#[test]
fn pool_above_a_room() {
    let (mut world, reg, water) = pool();
    let p = BlockPos::new(0, 5, 0);
    let sky = [6, 5, 4, 0, -7, -8].map(|y| world.light(BlockPos::new(0, y, 0)).sky);
    let top = surface_y(&world, &reg, p).unwrap();
    let mut c = RainCover::default();
    let initial = refresh(&mut c, &world, &reg, Precipitation::Rain);
    let mut times = Vec::new();
    let mut calls = 0;
    for _ in 0..40 {
        let start = Instant::now();
        calls = refresh(&mut c, &world, &reg, Precipitation::Rain);
        times.push(start.elapsed().as_micros());
    }
    times.sort_unstable();
    eprintln!(
        "sky={sky:?}, surface={top}, rain={}, initial={initial}",
        c.height(0, 0)
    );
    eprintln!("4 rows: samples={calls}, median={} us", times[20]);
    assert_eq!(sky, [15, 15, 15, 15, 15, 0]);
    assert_eq!(top, 5.875);
    assert!((c.height(0, 0) - (top - 0.1)).abs() < 1e-5);
    assert_eq!(initial, 32 * 32 * 12);
    assert_eq!(calls, 4 * 32 * 12);

    for (id, height) in [(AIR, -7.), (water, 5.775)] {
        world.set_block(p, id);
        FloodLight.update(&mut world, &reg);
        for _ in 0..SIDE / 4 {
            refresh(&mut c, &world, &reg, Precipitation::Snow);
        }
        assert!((c.height(0, 0) - height).abs() < 1e-5);
        assert_eq!(c.snow()[0], u32::MAX);
    }
}

#[test]
fn first_obstacle_wins_even_if_air_opens_again() {
    let column = |[x, y, _]: [Coord; 3]| match x {
        0 => Some(y > -8 && y != 5),
        1 => Some(y > -8),
        2 => Some(y > 7),
        3 => Some(![-5, 3, 8].contains(&y)),
        4 if y == 2 => None,
        5 if y == 16 => Some(false),
        6 if y == 14 => Some(false),
        6 if y == 13 => None,
        _ => Some(true),
    };
    let mut c = RainCover::default();
    for kind in [Precipitation::Rain, Precipitation::Snow] {
        c.clear();
        c.refresh([0.; 3], 4, column, |_| 0., |_, _| kind);
        for x in -16..16 {
            let expected = match (-16..=16).rev().find(|&y| column([x, y, 0]) != Some(true)) {
                Some(y) if y == 16 || column([x, y, 0]).is_none() => SHELTERED,
                Some(y) => (y + 1) as f32,
                None => -16.,
            };
            assert_eq!(c.height(x, 0), expected);
        }
        assert_eq!(c.height(0, 0), 6.);
        assert_eq!(c.snow()[0] & 0b11_0000, 0);
    }
}
