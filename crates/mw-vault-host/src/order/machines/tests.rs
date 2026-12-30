//! 自动化往要先选配方的工位下单：按卡选配方，格里还有别的做法的料就等着。

use super::*;
use mw_vault::card::{Card, CardId, CardKind};
use mw_world::{BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

#[test]
fn a_card_picks_the_recipe_on_an_anvil() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = Factory::open(&reg, items, &recipes, 1, None).unwrap();
    let catalog = mw_content::default_items().unwrap().0;

    let (port, anvil) = (BlockPos::new(1, 1, 1), BlockPos::new(2, 1, 1));
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let block = reg.lookup("base:anvil").unwrap();
    world.set_block(port, block);
    world.set_block(anvil, block);
    let events = world.drain_events();
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    state.on_events(&world, &events[1..], &mut chests);

    let mut providers = Providers::default();
    providers.insert(port, 0, vec![1]).unwrap();
    let machine = providers.get(port).unwrap().id;

    let key = |name: &str| catalog.id(name).unwrap().0;
    let card = |out: &str, n: u64| Card {
        id: CardId::default(),
        kind: CardKind::Process,
        priority: 0,
        inputs: vec![Amount::item(key("iron_ingot"), n)],
        outputs: vec![Amount::item(key(out), 1)],
        duration_ms: 1,
        machine: Some(machine),
        maybe: Vec::new(),
    };
    let (plate, rod) = (card("iron_plate", 3), card("iron_rod", 1));
    let mut ends = Machines::new(
        Some(&mut state),
        &world,
        &providers,
        &catalog,
        BTreeSet::new(),
    );
    let choice = |ends: &Machines| {
        let factory = ends.factory.as_ref().unwrap();
        factory.industry.machine_recipe(anvil)
    };

    ends.prepare(machine, &rod).unwrap();
    let rods = choice(&ends).expect("按卡点上锻杆");
    ends.feed(machine, &rod.inputs).unwrap();
    // 锻杆的料还在格里，这时不能改成锻板。
    assert_eq!(ends.prepare(machine, &plate), Err(Stall::Busy));
    assert_eq!(choice(&ends), Some(rods));
    ends.prepare(machine, &rod).unwrap();
}

#[test]
fn prepare_refuses_to_switch_recipe_while_another_order_holds_the_machine() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = Factory::open(&reg, items, &recipes, 1, None).unwrap();
    let catalog = mw_content::default_items().unwrap().0;

    let (port_a, port_b, anvil) = (
        BlockPos::new(1, 1, 1),
        BlockPos::new(3, 1, 1),
        BlockPos::new(2, 1, 1),
    );
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let block = reg.lookup("base:anvil").unwrap();
    for p in [port_a, port_b, anvil] {
        world.set_block(p, block);
    }
    let events = world.drain_events();
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    state.on_events(&world, &events[2..], &mut chests);

    let mut providers = Providers::default();
    providers.insert(port_a, 0, vec![1]).unwrap();
    providers.insert(port_b, 0, vec![1]).unwrap();
    let m_a = providers.get(port_a).unwrap().id;
    let m_b = providers.get(port_b).unwrap().id;

    let key = |name: &str| catalog.id(name).unwrap().0;
    let card = |machine, out: &str, n: u64| Card {
        id: CardId::default(),
        kind: CardKind::Process,
        priority: 0,
        inputs: vec![Amount::item(key("iron_ingot"), n)],
        outputs: vec![Amount::item(key(out), 1)],
        duration_ms: 1,
        machine: Some(machine),
        maybe: Vec::new(),
    };
    let rod = card(m_a, "iron_rod", 1);
    let plate = card(m_b, "iron_plate", 3);

    // 先由 port_a 选上锻杆（原料已被机器吃进加工中，进料格为空）。
    let mut owner = Machines::new(
        Some(&mut state),
        &world,
        &providers,
        &catalog,
        BTreeSet::new(),
    );
    owner.prepare(m_a, &rod).unwrap();
    let rods = owner
        .factory
        .as_ref()
        .unwrap()
        .industry
        .machine_recipe(anvil);
    assert!(rods.is_some());

    // 另一张订单经同机直接编号或另一供料口 port_b 调 prepare，必须立刻返回 Busy 且不改配方。
    let mut busy = BTreeSet::new();
    busy.insert(m_a);
    let mut other = Machines::new(Some(&mut state), &world, &providers, &catalog, busy);
    assert_eq!(other.prepare(m_a, &plate), Err(Stall::Busy));
    assert_eq!(other.prepare(m_b, &plate), Err(Stall::Busy));
    assert_eq!(
        other
            .factory
            .as_ref()
            .unwrap()
            .industry
            .machine_recipe(anvil),
        rods
    );
}
