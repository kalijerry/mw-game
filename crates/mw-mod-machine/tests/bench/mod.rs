//! 整链测试共用的台架：通电的单台机器，和按进出料认配方。

#[allow(dead_code)] // 只有部分整链测试记账
pub mod stock;

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, Recipe};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

/// 用两块 `tier` 档光伏和电缆给一台设备供电。
pub fn powered(device: &str, tier: u8) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    let panel = format!("base:solar_panel_t{tier}");
    let cable = format!("base:cable_t{tier}");
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), panel.as_str()),
        (BlockPos::new(1, 1, 1), cable.as_str()),
        (BlockPos::new(2, 1, 1), device),
        (BlockPos::new(1, 1, 2), panel.as_str()),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    (shop, BlockPos::new(2, 1, 1))
}

/// 这条配方的产物里有没有 `key`，进料是不是正好这几样。
pub fn matches(shop: &Workshop, r: &Recipe, inputs: &[(&str, u32)], key: &str) -> bool {
    let fluid = |k: &str| shop.fluid_id(k);
    let item = |k: &str| shop.items().id(k).map(|i| i.0);
    let made = r.fluids.outputs.iter().any(|o| Some(o.0) == fluid(key))
        || r.outputs.iter().any(|o| Some(o.0) == item(key));
    made && r.fluids.inputs.len() + r.inputs.len() == inputs.len()
        && inputs.iter().all(|&(k, n)| {
            r.fluids
                .inputs
                .iter()
                .any(|&(f, m)| Some(f) == fluid(k) && m == n)
                || r.inputs.iter().any(|&(i, m)| Some(i) == item(k) && m == n)
        })
}
