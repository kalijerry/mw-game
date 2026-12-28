//! 没接传动的筛分台，窗口告诉玩家要手筛；联机客户端靠这个原因码决定空手右键是筛还是开窗。

mod kit;

use mw_factory_host::{FactoryState, WindowState, HAND_SIEVE};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

#[test]
fn an_undriven_sieve_asks_for_a_hand() {
    let reg = kit::registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let mut chests = Containers::new(&reg, 64);
    let pos = BlockPos::new(2, 1, 1);
    world.set_block(pos, reg.lookup("base:sieve").unwrap());
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);
    let gravel = state.industry.items().id("gravel").unwrap().0;
    state
        .industry
        .with_machine(pos, |m| mw_machine::ItemIo::insert(m, gravel, 4));
    state.advance(1_000).unwrap();
    let window = state.machine_window(pos, 0).unwrap();
    assert_eq!(
        (window.state, window.reason),
        (WindowState::Paused, HAND_SIEVE)
    );
    assert!(state.industry.use_block(pos));
    state.advance(1_000).unwrap();
    let window = state.machine_window(pos, 0).unwrap();
    assert_eq!(
        (window.state, window.reason, window.progress),
        (WindowState::Paused, HAND_SIEVE, (2_000, 4_000))
    );
}
