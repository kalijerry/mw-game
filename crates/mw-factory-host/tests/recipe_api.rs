//! 机器配方公开接口：默认配方、下发锁定、回到自动与拒绝不属于这台机器的配方。
use mw_factory_host::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const AT: BlockPos = BlockPos::new(3, 4, 3);

fn site(device: &str) -> Industry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(AT, reg.lookup(device).unwrap());
    let events = world.drain_events();
    ind.shop.factory.on_events(&world, &events);
    ind
}

#[test]
fn default_pin_auto_and_reject() {
    // 粉碎机放铁锭只有一种结果，有默认配方；成型机能做几种东西，要先选。
    let crusher = site("base:crusher");
    assert!(crusher.default_recipe(AT, "base:iron_ingot").is_some());
    let mut ind = site("base:former_t1");
    assert_eq!(ind.default_recipe(AT, "base:iron_ingot"), None);
    assert_eq!(ind.machine_recipe(AT), None);
    let pin = ind.machine_recipe_options(AT)[0];
    ind.set_machine_recipe(AT, Some(pin)).unwrap();
    assert_eq!(ind.machine_recipe(AT), Some(pin));
    ind.set_machine_recipe(AT, None).unwrap();
    assert_eq!(ind.machine_recipe(AT), None);
    assert!(ind.set_machine_recipe(AT, Some(u32::MAX)).is_err());
    assert!(ind
        .set_machine_recipe(BlockPos::new(9, 9, 9), None)
        .is_err());
    assert_eq!(ind.default_recipe(AT, "no_such_item"), None);
}
