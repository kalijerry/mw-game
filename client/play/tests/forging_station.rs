//! 单机与联机通用的锻砧工位集成测试：不接电即可把铁锭锻成铁板与铁杆。
#![cfg(feature = "factory")]

use mw_play::{default_blocks, default_items, Industry};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    reg
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 1, 1)
}

#[test]
fn anvil_forges_plates_and_rods_without_power() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let reg = registry();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let anvil = reg.lookup("base:anvil").expect("base:anvil 应已登记");
    world.set_block(at(0), anvil);
    let events = world.drain_events();
    assert!(ind.apply(&world, &events).is_empty());
    assert!(ind.is_machine(at(0)));

    let iron_ingot = items.id("iron_ingot").unwrap().0;
    let iron_plate = items.id("iron_plate").unwrap().0;
    let iron_rod = items.id("iron_rod").unwrap().0;
    let plate_recipe_id = recipes
        .all()
        .iter()
        .position(|r| r.id == "shardm_forge_iron_plate")
        .unwrap() as u32;
    let rod_recipe_id = recipes
        .all()
        .iter()
        .position(|r| r.id == "shardm_forge_iron_rod")
        .unwrap() as u32;

    // 没选配方时放料进去不动，也没有“放什么料自动做什么”。
    assert!(ind.shop.must_pick_at(at(0)));
    assert_eq!(ind.default_recipe(at(0), "iron_ingot"), None);
    assert_eq!(
        ind.with_machine(at(0), |m| mw_machine::ItemIo::insert(m, iron_ingot, 6)),
        Some(6)
    );
    ind.tick(8.0);
    assert_eq!(
        ind.with_machine(at(0), |m| m.input.count(iron_ingot)),
        Some(6)
    );
    assert_eq!(
        ind.shop.diagnose(at(0)),
        Some(mw_machine::Diagnosis::NoRecipe)
    );

    // 不接任何发电机或电缆，手动选中锻板配方：投入 6 锭，推进 8 秒，出 4 板剩 0 锭。
    ind.set_machine_recipe(at(0), Some(plate_recipe_id))
        .expect("锻砧应能选中锻板配方");
    ind.tick(8.0);
    let (plates, left_after_plate) = ind
        .with_machine(at(0), |m| {
            (m.output.count(iron_plate), m.input.count(iron_ingot))
        })
        .unwrap();
    assert_eq!((plates, left_after_plate), (4, 0));

    // 选过的配方记着，再放料直接照做。
    assert_eq!(ind.machine_recipe(at(0)), Some(plate_recipe_id));
    ind.with_machine(at(0), |m| mw_machine::ItemIo::insert(m, iron_ingot, 6));
    ind.tick(8.0);
    assert_eq!(
        ind.with_machine(at(0), |m| m.output.count(iron_plate)),
        Some(8)
    );

    // 再选中锻杆配方：投入 3 锭，推进 8 秒，出 3 杆剩 0 锭。
    assert_eq!(
        ind.with_machine(at(0), |m| mw_machine::ItemIo::insert(m, iron_ingot, 3)),
        Some(3)
    );
    ind.set_machine_recipe(at(0), Some(rod_recipe_id))
        .expect("锻砧应能选中锻杆配方");
    ind.tick(8.0);
    let (rods, left_after_rod) = ind
        .with_machine(at(0), |m| {
            (m.output.count(iron_rod), m.input.count(iron_ingot))
        })
        .unwrap();
    assert_eq!((rods, left_after_rod), (3, 0));
}

#[test]
fn anvil_block_and_item_are_present_and_usable_in_full_registry() {
    let blocks = default_blocks().unwrap();
    let id = blocks.lookup("base:anvil").expect("完整方块表应包含锻砧");
    assert!(blocks.is_usable(id), "完整方块表中的锻砧应可右键使用");
    let (items, _) = default_items().unwrap();
    assert!(items.id("anvil").is_some(), "完整物品表应包含锻砧");
}
