//! 火炬和废料处理炉：不接电也能把没人要的副产物吃掉；装满副产物的机器停下时说得出是哪一样。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::whole_machines::register_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

/// 放一台设备，旁边什么都没有。
fn alone(device: &str) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    register_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    let spot = BlockPos::new(2, 1, 1);
    world.insert_chunk(spot.chunk(), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(spot, reg.lookup(device).unwrap());
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    (shop, spot)
}

fn burn_fluid(device: &str, key: &str) {
    let (mut shop, spot) = alone(device);
    let fluid = shop.fluid_id(key).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, 2000).unwrap();
    })
    .unwrap();
    shop.advance(60_000).unwrap();
    let left = shop
        .read_machine(spot, |m| m.tanks_in[0].read().unwrap().contents())
        .unwrap();
    assert!(left.is_none_or(|c| c.1 == 0), "{key} 还剩 {left:?}");
}

#[test]
fn flare_burns_gas_and_oil_without_power() {
    burn_fluid("base:flare_t3", "light_gas");
    burn_fluid("base:flare_t3", "wax_oil");
    burn_fluid("base:flare_t3", "coal_gas");
    burn_fluid("base:flare_t3", "coal_tar");
    burn_fluid("base:flare_t3", "light_oil");
}

#[test]
fn disposer_takes_waste_acid_water_and_solids() {
    burn_fluid("base:waste_disposer_t3", "spent_acid");
    burn_fluid("base:waste_disposer_t3", "waste_water");
    let (mut shop, spot) = alone("base:waste_disposer_t3");
    let id = shop.items().id("red_mud").unwrap().0;
    assert_eq!(
        shop.with_machine(spot, |m| ItemIo::insert(m, id, 8)),
        Some(8)
    );
    shop.advance(60_000).unwrap();
    assert_eq!(shop.read_machine(spot, |m| m.input.count(id)), Some(0));
}
