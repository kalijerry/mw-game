//! 机床车间：从铁板磨出床身、装出滚动轴承，再比两种摆法的产量。

use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const HOME: BlockPos = BlockPos::new(2, 1, 4);

/// 电缆接着 `tool`，`next` 是紧挨着它另一侧的机床。
fn shop(tool: &str, next: Option<&str>) -> Workshop {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(HOME.chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电缆和发电板跟机床同档。
    let tier = &tool[tool.len() - 1..];
    let (panel, cable) = (
        format!("base:solar_panel_t{tier}"),
        format!("base:cable_t{tier}"),
    );
    let mut blocks = vec![
        (BlockPos::new(0, 1, 4), panel.as_str()),
        (BlockPos::new(1, 1, 3), panel.as_str()),
        (BlockPos::new(1, 2, 4), panel.as_str()),
        (BlockPos::new(1, 1, 4), cable.as_str()),
        (HOME, tool),
    ];
    blocks.extend(next.map(|b| (BlockPos::new(2, 1, 5), b)));
    for (pos, name) in blocks {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    shop
}

fn put(shop: &mut Workshop, items: &[(&str, u32)]) {
    for &(key, n) in items {
        let item = shop.items().id(key).unwrap().0;
        shop.with_machine(HOME, |m| ItemIo::insert(m, item, n))
            .unwrap();
    }
    let coolant = shop.fluid_id("cutting_coolant").unwrap();
    shop.with_machine(HOME, |m| {
        m.tanks_in[0].write().unwrap().fill(coolant, 4000).unwrap();
    })
    .unwrap();
}

fn count(shop: &mut Workshop, key: &str) -> u64 {
    let item = shop.items().id(key).unwrap().0;
    shop.read_machine(HOME, |m| u64::from(m.output.count(item)))
        .unwrap()
}

#[test]
fn iron_plate_becomes_a_ground_bed() {
    let mut mill = shop("base:mill_g1", None);
    put(&mut mill, &[("iron_plate", 4)]);
    mill.advance(12_000).unwrap();
    assert_eq!(count(&mut mill, "milled_bed"), 1);
    assert_eq!(count(&mut mill, "steel_chips"), 2);
    let mut grinder = shop("base:grinder_g1", None);
    put(&mut grinder, &[("milled_bed", 1)]);
    grinder.advance(12_000).unwrap();
    assert_eq!(count(&mut grinder, "ground_bed"), 1);
}

/// 铣一个床身要 8 秒；返回 `ms` 毫秒后出没出。
fn milled(next: Option<&str>, ms: u64) -> u64 {
    let mut mill = shop("base:mill_g1", next);
    put(&mut mill, &[("iron_plate", 4)]);
    mill.advance(ms).unwrap();
    count(&mut mill, "milled_bed")
}

#[test]
fn a_flow_line_saves_the_carrying_time() {
    assert_eq!(milled(None, 9_000), 0);
    assert_eq!(milled(Some("base:mill_g1"), 9_000), 0);
    assert_eq!(milled(Some("base:grinder_g1"), 9_000), 1);
    assert_eq!(milled(None, 11_000), 1);
}

#[test]
fn a_finer_grinder_loses_no_bearings() {
    let balls = |tool: &str| {
        let mut shop = shop(tool, None);
        put(&mut shop, &[("bearing_ring", 8), ("grinding_ball", 2)]);
        shop.advance(20_000).unwrap();
        (
            count(&mut shop, "ball_bearing"),
            count(&mut shop, "mixed_chips"),
        )
    };
    assert_eq!(balls("base:grinder_g1"), (7, 1));
    assert_eq!(balls("base:grinder_g2"), (8, 0));
}

/// 车床上的工序得真的开得了工。一级车床吃发电机和普通电缆。
#[test]
fn the_lathe_turns_its_blanks() {
    for (input, n, out) in [
        ("rod_steel", 2, "turned_screw"),
        ("plate_copper", 2, "sleeve_blank"),
        ("pipe", 2, "bearing_ring"),
        ("rod_iron", 4, "piston_blank"),
    ] {
        let mut lathe = fuelled_lathe();
        let item = lathe.items().id(input).unwrap().0;
        lathe
            .with_machine(HOME, |m| ItemIo::insert(m, item, n))
            .unwrap();
        lathe.advance(30_000).unwrap();
        assert!(count(&mut lathe, out) > 0, "{out}");
    }
}

fn fuelled_lathe() -> Workshop {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(HOME.chunk(), Chunk::filled(AIR));
    world.drain_events();
    let generator = BlockPos::new(0, 1, 4);
    for (pos, name) in [
        (generator, "base:generator"),
        (BlockPos::new(1, 1, 4), "base:cable"),
        (HOME, "base:lathe_t1"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    f.power.insert_fuel(f.plant.grid_mut(), generator, coal, 8);
    shop
}
