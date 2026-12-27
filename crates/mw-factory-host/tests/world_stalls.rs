//! 缺水面、缺日光、缺余热时，窗口要说缺的是什么，不能说成“开关停机”或“没有熔岩”。

mod kit;
use kit::registry;
use mw_factory_host::{FactoryState, NO_SEA_IDLE, NO_SURFACE_IDLE, NO_TIDE_IDLE, NO_WASTE_IDLE};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

#[test]
fn a_part_on_dry_land_names_what_it_lacks() {
    let mut reg = registry();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let cases = [
        ("river_intake_t4", NO_SURFACE_IDLE),
        ("tidal_turbine_t2", NO_TIDE_IDLE),
        ("sea_intake", NO_SEA_IDLE),
        ("heat_recovery_t2", NO_WASTE_IDLE),
    ];
    let at = |i: usize| BlockPos::new(1 + 4 * i as i64, 1, 1);
    for (i, (name, _)) in cases.iter().enumerate() {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        world.set_block(at(i), id);
    }
    let events = world.drain_events();
    state.on_events(&world, &events, &mut Containers::new(&reg, 64));
    state.advance(2_000).unwrap();
    for (i, (name, reason)) in cases.iter().enumerate() {
        let window = state.machine_window(at(i), 0).unwrap();
        assert_eq!(window.reason, *reason, "{name}");
    }
}
