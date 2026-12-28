//! 电压不符时，机器窗口带上要几档、接的几档。

use mw_factory_host::{FactoryState, WindowState};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const SPOT: BlockPos = BlockPos::new(2, 2, 2);
const CABLE: BlockPos = BlockPos::new(3, 2, 2);
const SOURCE: BlockPos = BlockPos::new(4, 2, 2);

/// 二档粉碎机投上铁矿石，接 `supply` 档的线缆和电源，返回窗口的原因与附注。
fn window_on(supply: u8) -> (WindowState, u8, String) {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let cable = match supply {
        1 => "base:cable".to_owned(),
        t => format!("base:cable_t{t}"),
    };
    world.set_block(SPOT, reg.lookup("base:crusher_t2").unwrap());
    world.set_block(CABLE, reg.lookup(&cable).unwrap());
    world.set_block(SOURCE, reg.lookup("base:creative_source").unwrap());
    let events = world.drain_events();
    state.on_events(&world, &events, &mut Containers::new(&reg, 64));
    let factory = &mut state.industry.shop.factory;
    factory.set_creative_tier(SOURCE, supply).unwrap();
    let ore = state.industry.items().id("iron_ore").unwrap().0;
    state
        .industry
        .with_machine(SPOT, |m| m.input.insert(ore, 8))
        .unwrap();
    for _ in 0..4 {
        state.advance(50).unwrap();
    }
    let window = state.machine_window(SPOT, 0).unwrap();
    (window.state, window.reason, window.reason_item)
}

#[test]
fn a_voltage_mismatch_says_what_is_needed_and_what_is_connected() {
    let (state, reason, note) = window_on(3);
    assert_eq!((state, reason), (WindowState::Paused, 1), "{note}");
    assert!(note.ends_with(":2:3"), "{note}");
    let (state, reason, note) = window_on(1);
    assert_eq!((state, reason), (WindowState::Paused, 2), "{note}");
    assert!(note.ends_with(":2:1"), "{note}");
}
