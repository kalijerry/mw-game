//! 蒸汽时代工序测试共用的台架（各测试文件用到的部分不同）：蒸汽机经传动轴带动一台被测设备。

#![allow(dead_code)]

use super::kit::fill;
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

pub const SPOT: BlockPos = BlockPos::new(2, 1, 1);
const ENGINE: BlockPos = BlockPos::new(0, 1, 1);

/// 蒸汽机、传动轴、被测设备依次相邻。
pub fn place(device: &str) -> Workshop {
    place_fuelled(device, "steam")
}

/// 同 [`place`]，蒸汽机里灌指定的汽。
pub fn place_fuelled(device: &str, fuel: &str) -> Workshop {
    place_engine(device, "base:steam_engine_t1", fuel)
}

/// 同 [`place_fuelled`]，蒸汽机换成指定的一档。
pub fn place_engine(device: &str, engine: &str, fuel: &str) -> Workshop {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(1_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (pos, name) in [
        (ENGINE, engine),
        (BlockPos::new(1, 1, 1), "base:drive_shaft:x"),
        (SPOT, device),
    ] {
        world.set_block(pos, reg.lookup(name).expect(name));
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    fill(&mut shop, ENGINE, 0, fuel, 2_000);
    assert!(shop.is_machine(SPOT), "{device} 放下后应登记为机器");
    shop
}

/// 选定名为 `output` 的物品或首个流体出料、并吃下 `input` 物品的配方。
pub fn choose(shop: &mut Workshop, input: Option<&str>, output: &str) {
    let item = |k: &str| shop.items().id(k).map(|i| i.0);
    let (input, out_item) = (input.and_then(item), item(output));
    let out_fluid = shop.fluid_id(output);
    let found = shop.recipes_at(SPOT).into_iter().find(|r| {
        let takes = input.is_none_or(|i| r.inputs.iter().any(|x| x.0 == i));
        let makes = r.outputs.iter().any(|o| Some(o.0) == out_item)
            || r.fluids.outputs.iter().any(|o| Some(o.0) == out_fluid);
        takes && makes
    });
    let id = found
        .unwrap_or_else(|| panic!("缺少产出 {output} 的配方"))
        .id;
    shop.set_recipe_choice(SPOT, Some(id)).unwrap();
}

pub fn put(shop: &mut Workshop, key: &str, n: u32) {
    let id = shop.items().id(key).unwrap().0;
    shop.with_machine(SPOT, |m| ItemIo::insert(m, id, n))
        .unwrap();
}

pub fn run(shop: &mut Workshop) {
    run_fuelled(shop, "steam");
}

pub fn run_fuelled(shop: &mut Workshop, fuel: &str) {
    for second in 2..40 {
        fill(shop, ENGINE, 0, fuel, 100);
        shop.advance(second * 1_000).unwrap();
    }
}

pub fn made(shop: &Workshop, key: &str) -> u32 {
    let id = shop.items().id(key).unwrap().0;
    shop.read_machine(SPOT, |m| m.output.count(id)).unwrap()
}

pub fn tank(fluid: &str, ml: u32) -> Option<(String, u32)> {
    Some((fluid.into(), ml))
}
