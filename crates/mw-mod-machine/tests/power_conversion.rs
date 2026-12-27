//! 变流柜贴着设备才省电，功率模块按机器档位出合格品。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

/// 放下 `blocks` 后返回工场。
fn place(blocks: &[(BlockPos, &str)]) -> Workshop {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for &(pos, name) in blocks {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    shop
}

fn at(x: i16, z: i16) -> BlockPos {
    BlockPos::new(x.into(), 1.into(), z.into())
}

fn permille(shop: &Workshop, pos: BlockPos) -> u32 {
    shop.read_machine(pos, |m| m.demand_permille()).unwrap()
}

#[test]
fn only_machines_touching_the_right_cabinet_save_power() {
    let shop = place(&[
        (at(2, 1), "base:cable_t3"),
        (at(2, 2), "base:electrolyzer_t3"),
        (at(3, 2), "base:rectifier_sic"),
        (at(4, 2), "base:electrolyzer_t3"),
        (at(8, 2), "base:electrolyzer_t3"),
        (at(2, 6), "base:water_pump_t2"),
        (at(3, 6), "base:frequency_drive"),
        (at(6, 6), "base:water_pump_t2"),
        (at(7, 6), "base:rectifier_sic"),
    ]);
    assert_eq!(permille(&shop, at(2, 2)), 800, "一台柜带两侧两台电解机");
    assert_eq!(permille(&shop, at(4, 2)), 800);
    assert_eq!(permille(&shop, at(8, 2)), 1000, "没挨着柜子");
    assert_eq!(permille(&shop, at(2, 6)), 750);
    assert_eq!(permille(&shop, at(6, 6)), 1000, "整流柜对水泵没用");
}

/// 从硅切片做到硅功率模块：三档铸造机低一档，八件里坏一件。
#[test]
fn silicon_slices_become_modules_and_a_low_tier_foundry_spoils_one() {
    let spot = at(2, 2);
    let mut shop = place(&[
        (at(0, 2), "base:solar_panel_t3"),
        (at(1, 2), "base:cable_t3"),
        (at(1, 3), "base:solar_panel_t3"),
        (spot, "base:foundry_controller_t3"),
    ]);
    let id = |shop: &Workshop, k: &str| shop.items().id(k).unwrap().0;
    let (good, scrap) = (id(&shop, "power_module_si"), id(&shop, "power_scrap"));
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == good))
        .unwrap();
    let inputs: Vec<_> = [
        ("slice_silicon", 4),
        ("copper_plate", 4),
        ("ingot_silver", 1),
    ]
    .map(|(k, n)| (id(&shop, k), n))
    .into();
    let nitrogen = shop.fluid_id("nitrogen").unwrap();
    shop.set_recipe_choice(spot, Some(want.id)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0]
            .write()
            .unwrap()
            .fill(nitrogen, 500)
            .unwrap();
        for &(item, n) in &inputs {
            ItemIo::insert(m, item, n);
        }
    })
    .unwrap();
    shop.advance(120_000).unwrap();
    let made = shop
        .read_machine(spot, |m| (m.output.count(good), m.output.count(scrap)))
        .unwrap();
    assert_eq!(made, (7, 1));
}
