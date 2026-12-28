//! 传动只带用电的东西：发电机只往外送电，不占水车风车的动力。

use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const WHEEL: BlockPos = BlockPos::new(5, 1, 5);
/// 面的顺序里 +X 在前，改之前水车会先认它。
const GENERATOR: BlockPos = BlockPos::new(6, 1, 5);
const PRESS: BlockPos = BlockPos::new(4, 1, 5);

#[test]
fn a_wheel_passes_a_generator_and_drives_the_machine() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(WHEEL.chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (pos, name) in [
        (WHEEL, "base:waterwheel_t0"),
        (GENERATOR, "base:generator"),
        (PRESS, "base:press"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);

    let node = |pos| shop.factory.terminal_node(pos).unwrap();
    assert_eq!(node(WHEEL), node(PRESS), "水车带动压板机");
    assert_ne!(node(WHEEL), node(GENERATOR), "发电机不接传动");
    let id = |name| reg.lookup(name).unwrap();
    assert!(shop.factory.takes_drive(id("base:press")));
    assert!(!shop.factory.takes_drive(id("base:generator")));
}
