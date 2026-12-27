//! Combined cycle: a boiler beside a fuel generator that is really working.

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn source(max_output: u64, free: Option<FreeModel>) -> GeneratorKind {
    GeneratorKind {
        tier: 2,
        width: 1,
        max_output,
        priority: 1,
        fuel: None,
        free,
    }
}

/// Generator, boiler beside it, and a press that keeps the generator working.
fn run(stages: u8, seconds: u64, fuelled: bool) -> (u64, u64) {
    let mut reg = Registry::new();
    let mut block = |name, n| reg.register(BlockDef::solid(name, n)).unwrap();
    let burner = block("base:generator_t2", 1);
    let boiler = block("base:hrsg_double_t3", 2);
    let wire = block("base:wire", 3);
    let press = block("base:press", 4);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    let fuel = FuelSpec {
        tank: 1_000_000_000,
        values: vec![(9, 100_000_000)],
    };
    let mut generator = source(100, None);
    generator.fuel = Some(fuel);
    f.power.register_generator(burner, generator);
    f.power
        .register_generator(boiler, source(200, Some(FreeModel::Hrsg { stages })));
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
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 2,
            capacity: 1_000,
        },
    );
    for (x, b) in [(4, boiler), (5, burner), (6, wire), (7, press)] {
        world.set_block(BlockPos::new(x, 5, 5), b);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    let at = |x| BlockPos::new(x, 5, 5);
    if fuelled {
        assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(5), 9, 1), 1);
    }
    let id = f.machines.machine_at(at(7)).unwrap();
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 1_000_000,
            power: 60,
        }],
    };
    f.plant.machine_mut(id).insert(1, 1);
    f.plant.machine_mut(id).set_order(recipe, 1, 0).unwrap();
    for s in 1..=seconds {
        f.tick_to(s * 1_000).unwrap();
    }
    let i = f.power.source_at(at(4)).unwrap();
    (f.plant.grid().free_output(i), f.plant.grid().fuel(i))
}

#[test]
fn a_boiler_warms_up_beside_a_working_generator() {
    let (early, _) = run(2, 10, true);
    let (hot, warmth) = run(2, 120, true);
    assert!(early > 0 && early < hot);
    // The press draws 60; a warm double-pressure boiler returns 40% of that.
    assert_eq!((hot, warmth), (24, 90));
}

#[test]
fn a_cold_stack_without_exhaust_gives_nothing() {
    assert_eq!(run(3, 60, false), (0, 0));
}
