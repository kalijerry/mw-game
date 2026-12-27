//! 从接线到发电量：直接上网照旧，加逆变器多发，拆掉掉回去，好坏两种摆法有高低。

use mw_machine::*;
use mw_power::inverter::Inverter;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const MINUTE: u64 = 60_000;

/// 一排四块板接到一座电池；`extra` 是另外放下的逆变器。
fn built(extra: &[(Inverter, BlockPos)]) -> (World, Factory) {
    let mut reg = Registry::new();
    let mut id = |name: &str, i| reg.register(BlockDef::solid(name, i)).unwrap();
    let panel = id("base:solar_panel_t1", 1);
    let bank = id("base:battery", 2);
    let wire = id("base:cable", 3);
    let string = id("base:solar_inverter", 4);
    let central = id("base:central_inverter", 5);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 4,
            capacity: 10_000_000,
        },
    );
    f.cables
        .register_converter(string, ConverterBlock::Inverter(Inverter::String));
    f.cables
        .register_converter(central, ConverterBlock::Inverter(Inverter::Central));
    f.power.register_generator(
        panel,
        GeneratorKind {
            tier: 4,
            width: 1,
            max_output: 1_000,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Sun),
        },
    );
    f.power.register_storage(
        bank,
        StorageKind {
            tier: 4,
            width: 4,
            capacity: 1_000_000_000_000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 2,
        },
    );
    for x in 0..4 {
        world.set_block(BlockPos::new(x, 1, 1), panel);
        world.set_block(BlockPos::new(x, 1, 2), wire);
    }
    world.set_block(BlockPos::new(4, 1, 2), bank);
    for &(kind, pos) in extra {
        let block = match kind {
            Inverter::String => string,
            Inverter::Central => central,
        };
        world.set_block(pos, block);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    (world, f)
}

/// 一分钟内存下的电。
fn stored(extra: &[(Inverter, BlockPos)], step: u64) -> u64 {
    let (_, mut f) = built(extra);
    for now in (step..=MINUTE).step_by(step as usize) {
        f.tick_to(now).unwrap();
    }
    let store = f.power.store_at(BlockPos::new(4, 1, 2)).unwrap();
    f.plant.grid().stored(store)
}

#[test]
fn a_central_inverter_beats_one_string_inverter_and_slicing_time_changes_nothing() {
    let direct = stored(&[], 1000);
    let string = stored(&[(Inverter::String, BlockPos::new(0, 1, 0))], 1000);
    let central = [(Inverter::Central, BlockPos::new(2, 2, 2))];
    let station = stored(&central, 1000);
    assert!(direct > 0);
    assert!(
        direct < string && string < station,
        "{direct} {string} {station}"
    );
    // 逆变站拆掉（或根本没接上电缆）就和直接上网一样。
    let loose = [(Inverter::Central, BlockPos::new(9, 5, 9))];
    assert_eq!(stored(&loose, 1000), direct);
    assert_eq!(stored(&central, 100), station);
}

#[test]
fn the_readout_counts_wired_panels_and_follows_a_cut_cable() {
    let (mut world, mut f) = built(&[(Inverter::Central, BlockPos::new(3, 2, 2))]);
    let station = BlockPos::new(3, 2, 2);
    let read = |f: &Factory| {
        let c = f.cables.cooling_at(station).unwrap();
        (c.station, c.load, c.capacity)
    };
    assert_eq!(read(&f), (true, 4, 16));
    world.set_block(BlockPos::new(1, 1, 2), AIR);
    let events = world.drain_events();
    f.on_events(&world, &events);
    assert_eq!(read(&f), (true, 2, 16));
}
