//! Zone breakers: a lasting shortage trips them; closing one zone at a time works.

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const PRESS_DRAW: u64 = 60;

fn at(x: i64, z: i64) -> BlockPos {
    BlockPos::new(x, 5, z)
}

/// A generator of `output` feeding two presses, each behind its own breaker.
fn town(output: u64) -> (Factory, BlockPos, BlockPos) {
    let mut reg = Registry::new();
    let mut block = |name, n| reg.register(BlockDef::solid(name, n)).unwrap();
    let burner = block("base:generator_t2", 1);
    let breaker = block("base:zone_breaker", 2);
    let wire = block("base:wire", 3);
    let press = block("base:press", 4);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    f.power.register_generator(
        burner,
        GeneratorKind {
            tier: 2,
            width: 4,
            max_output: output,
            priority: 1,
            fuel: Some(FuelSpec {
                tank: 1_000_000_000,
                values: vec![(9, 100_000_000)],
            }),
            free: None,
        },
    );
    f.machines.register(
        press,
        MachineKind {
            tier: 2,
            slots: 1,
            width: 1,
            input_cap: 100,
            output_cap: 100,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    let kind = CableKind {
        rated_tier: 2,
        capacity: 1_000,
    };
    f.cables.register(wire, kind);
    f.cables.register(breaker, kind);
    f.cables.register_breaker(breaker);
    let (a, b) = (at(6, 5), at(5, 6));
    world.set_block(at(4, 5), burner);
    world.set_block(at(5, 5), wire);
    world.set_block(a, breaker);
    world.set_block(at(7, 5), press);
    world.set_block(b, breaker);
    world.set_block(at(5, 7), press);
    let events = world.drain_events();
    f.on_events(&world, &events);
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(4, 5), 9, 1), 1);
    for p in [at(7, 5), at(5, 7)] {
        let id = f.machines.machine_at(p).unwrap();
        let recipe = Recipe {
            id: 1,
            min_tier: 0,
            inputs: vec![(1, 1)],
            outputs: vec![(2, 1)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: 1_000_000,
                power: PRESS_DRAW,
            }],
        };
        f.plant.machine_mut(id).insert(1, 1);
        f.plant.machine_mut(id).set_order(recipe, 1, 0).unwrap();
    }
    (f, a, b)
}

fn run(f: &mut Factory, from: u64, to: u64) {
    for s in from..=to {
        f.tick_to(s * 1_000).unwrap();
    }
}

#[test]
fn too_much_load_trips_every_breaker_on_that_grid() {
    let (mut f, a, b) = town(100);
    run(&mut f, 1, 20);
    assert!(f.cables.switch_open(a) && f.cables.switch_open(b));
    // One zone at a time fits the generator and stays closed.
    f.toggle_switch(a).unwrap();
    run(&mut f, 21, 40);
    assert!(!f.cables.switch_open(a));
    // Closing the second zone on top is too much again.
    f.toggle_switch(b).unwrap();
    run(&mut f, 41, 60);
    assert!(f.cables.switch_open(a) && f.cables.switch_open(b));
}

#[test]
fn enough_supply_keeps_both_zones_closed() {
    let (mut f, a, b) = town(200);
    run(&mut f, 1, 30);
    assert!(!f.cables.switch_open(a) && !f.cables.switch_open(b));
}
