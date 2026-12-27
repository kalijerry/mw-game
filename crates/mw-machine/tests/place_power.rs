//! Sources that depend on where they stand: the tide, steam vents and waste heat.

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Coord, Registry, World, AIR};

const SEA: Coord = 8;

struct Rig {
    world: World,
    f: Factory,
    turbine: BlockId,
    well: BlockId,
    water: BlockId,
    vent: BlockId,
    recovery: BlockId,
    press: BlockId,
    wire: BlockId,
    creative: BlockId,
}

fn source(max_output: u64, free: FreeModel) -> GeneratorKind {
    GeneratorKind {
        tier: 2,
        width: 1,
        max_output,
        priority: 1,
        fuel: None,
        free: Some(free),
    }
}

fn rig() -> Rig {
    let mut reg = Registry::new();
    let mut block = |name, n| reg.register(BlockDef::solid(name, n)).unwrap();
    let turbine = block("base:tidal_turbine_t2", 1);
    let well = block("base:geothermal_well_t1", 2);
    let water = block("base:water", 3);
    let vent = block("base:geothermal_vent", 4);
    let recovery = block("base:heat_recovery_t2", 5);
    let press = block("base:press", 6);
    let wire = block("base:wire", 7);
    let creative = block("base:creative_source", 8);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    let tide = FreeModel::Tide {
        sea: SEA as i32,
        num: 4,
        den: 1,
    };
    f.power.register_generator(turbine, source(40, tide));
    let heat = FreeModel::Heat { num: 10, den: 1 };
    f.power.register_generator(well, source(60, heat));
    f.power
        .register_generator(recovery, source(40, FreeModel::Recover));
    f.power.register_liquid(water);
    f.power.register_vent(vent);
    Rig {
        world,
        f,
        turbine,
        well,
        water,
        vent,
        recovery,
        press,
        wire,
        creative,
    }
}

impl Rig {
    fn place(&mut self, at: [Coord; 3], block: BlockId) {
        self.world
            .set_block(BlockPos::new(at[0], at[1], at[2]), block);
        let events = self.world.drain_events();
        self.f.on_events(&self.world, &events);
    }

    fn output(&self, at: [Coord; 3]) -> u64 {
        let pos = BlockPos::new(at[0], at[1], at[2]);
        let source = self.f.power.source_at(pos).unwrap();
        self.f.plant.grid().free_output(source)
    }
}

#[test]
fn a_tidal_turbine_follows_the_tide_and_needs_the_sea_level() {
    let mut r = rig();
    let at = [5, SEA, 5];
    r.place(at, r.turbine);
    for x in [4, 6] {
        for z in 4..7 {
            r.place([x, SEA, z], r.water);
        }
    }
    let high = [5, SEA + 6, 5];
    r.place(high, r.turbine);
    r.place([4, SEA + 6, 5], r.water);
    // Slack water at the start of a tide, peak flow halfway through the flood.
    r.f.tick_to(1_000).unwrap();
    r.f.tick_to(tide::TIDE_MS / 4 + 500).unwrap();
    assert_eq!(r.output(at), 24);
    assert_eq!(r.output(high), 0);
    r.f.tick_to(tide::TIDE_MS / 2 + 500).unwrap();
    assert_eq!(r.output(at), 0);
}

#[test]
fn a_vent_beats_lava_but_scales_without_reinjection_water() {
    let mut r = rig();
    let at = [5, 5, 5];
    r.place(at, r.well);
    r.place([4, 5, 5], r.vent);
    r.place([6, 5, 5], r.vent);
    assert_eq!(r.output(at), 24);
    r.place([5, 5, 6], r.water);
    assert_eq!(r.output(at), 40);
}

#[test]
fn recovery_returns_nothing_without_a_running_machine() {
    let mut r = rig();
    let unit = [5, 5, 5];
    r.place(unit, r.recovery);
    r.f.tick_to(5_000).unwrap();
    assert_eq!(r.output(unit), 0);
}

#[test]
fn recovery_returns_a_quarter_of_what_the_machine_beside_it_draws() {
    let mut r = rig();
    let kind = MachineKind {
        tier: 2,
        slots: 1,
        width: 1,
        input_cap: 100,
        output_cap: 100,
        tanks_in: vec![],
        tanks_out: vec![],
    };
    r.f.machines.register(r.press, kind);
    r.f.cables.register(
        r.wire,
        CableKind {
            rated_tier: 2,
            capacity: 200,
        },
    );
    let constant = source(90, FreeModel::Constant);
    r.f.power.register_generator(r.creative, constant);
    let (unit, press) = ([5, 5, 5], [6, 5, 5]);
    r.place(unit, r.recovery);
    r.place(press, r.press);
    r.place([7, 5, 5], r.wire);
    r.place([8, 5, 5], r.creative);
    let at = BlockPos::new(press[0], press[1], press[2]);
    let id = r.f.machines.machine_at(at).unwrap();
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 4_000,
            power: 20,
        }],
    };
    r.f.plant.machine_mut(id).insert(1, 2);
    r.f.plant.machine_mut(id).set_order(recipe, 2, 0).unwrap();
    r.f.tick_to(2_500).unwrap();
    assert_eq!(r.output(unit), 5);
    // Both batches done: nothing left to recover.
    r.f.tick_to(20_000).unwrap();
    assert_eq!(r.output(unit), 0);
}
