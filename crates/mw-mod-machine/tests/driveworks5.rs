//! 五档：焊接探伤和跑合分级。四档机台八件出七件合格或优级；分级规则本身在 `workshop::precision`。

use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const HOME: BlockPos = BlockPos::new(2, 1, 4);

/// 在接好同档电源的 `tool` 上投料做一批，返回各产物的件数。
fn run(tool: &str, items: &[(&str, u32)], gas: Option<&str>, outputs: [&str; 2]) -> [u32; 2] {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    // 恒定电源在发电分片里。
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::INDUSTRY_GROUPS,
    )
    .unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(HOME.chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 恒定电源接同档电缆。
    let cable = format!("base:cable_t{}", &tool[tool.len() - 1..]);
    for (pos, name) in [
        (BlockPos::new(0, 1, 4), "base:creative_source"),
        (BlockPos::new(1, 1, 4), cable.as_str()),
        (HOME, tool),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    for &(key, n) in items {
        let item = shop.items().id(key).unwrap().0;
        shop.with_machine(HOME, |m| ItemIo::insert(m, item, n))
            .unwrap();
    }
    if let Some(gas) = gas {
        let id = shop.fluid_id(gas).unwrap();
        shop.with_machine(HOME, |m| {
            m.tanks_in[0].write().unwrap().fill(id, 4000).unwrap();
        })
        .unwrap();
    }
    shop.advance(120_000).unwrap();
    outputs.map(|key| {
        let item = shop.items().id(key).unwrap().0;
        shop.read_machine(HOME, |m| m.output.count(item)).unwrap()
    })
}

#[test]
fn one_casing_in_eight_fails_inspection_on_the_fourth_tier_welder() {
    let parts = [("plate_titanium", 16), ("rod_titanium", 8)];
    let out = ["welded_case_t5", "flawed_case_t5"];
    let weld = run("base:case_welder_t4", &parts, Some("nitrogen"), out);
    assert_eq!(weld, [7, 1]);
}

#[test]
fn the_fourth_tier_bench_grades_seven_drives_in_eight_prime() {
    let parts = [("drive_blank_t5", 8), ("lubricating_grease", 2)];
    let out = ["drive_t5_prime", "drive_t5"];
    assert_eq!(run("base:run_in_bench_t4", &parts, None, out), [7, 1]);
}

/// 四档钢板焊接箱体和钛箱体一样过探伤。
#[test]
fn one_welded_housing_in_eight_fails_inspection() {
    let parts = [("plate_steel", 16), ("rod_steel", 4)];
    let out = ["housing_weldment", "flawed_weldment"];
    let weld = run("base:case_welder_t4", &parts, Some("nitrogen"), out);
    assert_eq!(weld, [7, 1]);
}
