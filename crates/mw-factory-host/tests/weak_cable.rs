//! 电缆档位低于发电机时整段不导电：机器和发电机的窗口要说出要几档、线上几档，
//! 换成够档的电缆就开工。
mod kit;
use kit::registry;
use mw_factory_host::{FactoryState, WindowState, WEAK_CABLE_IDLE, WEAK_CABLE_WAIT};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

/// 二级发电机经三格电缆接筛分机，都装好燃料和原料；返回两张卡片的状态、原因和附注。
fn line(cable: &str) -> [(WindowState, u8, String); 2] {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let at = |x| BlockPos::new(x, 4, 8);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    let names = ["generator_t2", cable, cable, cable, "sieve_t2"];
    for (x, name) in (2..).zip(names) {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        world.set_block(at(x), id);
    }
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);
    assert_eq!(state.industry.add_fuel(at(2), "coal", 4), 4);
    let recipe = state.industry.shop.recipes_at(at(6))[0].clone();
    let (input, count) = recipe.inputs[0];
    let put = state
        .industry
        .with_machine(at(6), |m| m.input.insert(input, count * 4));
    assert!(put.unwrap() >= count);
    state.advance(1000).unwrap();
    [at(6), at(2)].map(|pos| {
        let w = state.machine_window(pos, 0).unwrap();
        (w.state, w.reason, w.reason_item)
    })
}

#[test]
fn a_cable_below_the_generator_tier_is_named_on_both_cards() {
    let [machine, generator] = line("cable_t0");
    assert_eq!(
        machine,
        (WindowState::Paused, WEAK_CABLE_WAIT, "2:0".into())
    );
    assert_eq!(
        generator,
        (WindowState::Idle, WEAK_CABLE_IDLE, "2:0".into())
    );
}

#[test]
fn a_rated_cable_runs_the_machine() {
    let [machine, generator] = line("cable_t2");
    assert_eq!(machine.0, WindowState::Running);
    assert_eq!(generator.0, WindowState::Running);
}
