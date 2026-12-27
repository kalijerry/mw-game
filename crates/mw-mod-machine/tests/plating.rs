//! 挂具电镀线：从钢板到镀锌钢板走一遍，再比几种摆法的节拍和用水。

use mw_machine::{Fault, ItemIo, Rack};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const BATH: BlockPos = BlockPos::new(2, 1, 4);

/// 电缆接着镀槽，沿 z 轴摆好前道三槽和 `rinses` 级漂洗，行车架在 `hoists` 给的槽位上方。
fn line(bath: &str, rinses: i64, seal: bool, hoists: &[i64]) -> Workshop {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BATH.chunk(), Chunk::filled(AIR));
    world.drain_events();
    let at = |step: i64| BlockPos::new(2, 1, 4 + step);
    let mut blocks = vec![
        (BlockPos::new(0, 1, 4), "base:solar_panel_t3"),
        (BlockPos::new(1, 1, 4), "base:cable_t3"),
        (BATH, bath),
        (at(-3), "base:degrease_tank"),
        (at(-2), "base:pickle_tank"),
        (at(-1), "base:rinse_tank"),
    ];
    blocks.extend((1..=rinses).map(|s| (at(s), "base:rinse_tank")));
    if seal {
        blocks.push((at(rinses + 1), "base:seal_tank"));
    }
    for &s in hoists {
        blocks.push((BlockPos::new(2, 2, 4 + s), "base:rack_hoist"));
    }
    for (pos, name) in blocks {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    shop
}

fn rack(shop: &mut Workshop) -> Option<Result<Rack, Fault>> {
    shop.read_machine(BATH, |m| m.rack()).unwrap()
}

fn put(shop: &mut Workshop, items: &[(&str, u32)], water: u32) {
    for &(key, n) in items {
        let item = shop.items().id(key).unwrap().0;
        shop.with_machine(BATH, |m| ItemIo::insert(m, item, n))
            .unwrap();
    }
    let fluid = shop.fluid_id("water").unwrap();
    shop.with_machine(BATH, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, water).unwrap();
    })
    .unwrap();
}

fn count(shop: &mut Workshop, key: &str) -> u64 {
    let item = shop.items().id(key).unwrap().0;
    shop.read_machine(BATH, |m| u64::from(m.output.count(item)))
        .unwrap()
}

fn water_left(shop: &mut Workshop) -> u32 {
    shop.read_machine(BATH, |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap()
}

const ZINC: [(&str, u32); 5] = [
    ("plate_steel", 8),
    ("ingot_zinc", 1),
    ("zinc_salt", 1),
    ("lye", 1),
    ("pickle_bath", 1),
];

/// 跑 `ms` 毫秒后出了几块镀锌板、还剩多少水。
fn zinc(rinses: i64, hoists: &[i64], ms: u64) -> (u64, u32) {
    let mut shop = line("base:zinc_bath", rinses, false, hoists);
    put(&mut shop, &ZINC, 16_000);
    shop.advance(ms).unwrap();
    (count(&mut shop, "galvanized_plate"), water_left(&mut shop))
}

#[test]
fn a_complete_line_turns_steel_plate_into_galvanized_plate() {
    assert_eq!(zinc(1, &[0], 11_000), (8, 8_000));
}

#[test]
fn a_long_rinse_saves_water_but_waits_for_the_hoist() {
    // 三级漂洗只用八分之一的水，一台行车走不过来。
    assert_eq!(zinc(3, &[0], 11_000), (0, 15_000));
    assert_eq!(zinc(3, &[0], 15_000), (8, 15_000));
    assert_eq!(zinc(3, &[0, 1], 11_000), (8, 15_000));
}

#[test]
fn an_incomplete_line_does_not_start() {
    assert_eq!(zinc(0, &[0], 30_000), (0, 16_000));
    assert_eq!(zinc(1, &[], 30_000), (0, 16_000));
    let mut anodize = line("base:anodize_bath", 2, false, &[0]);
    assert_eq!(rack(&mut anodize), Some(Err(Fault::Seal)));
    let mut sealed = line("base:anodize_bath", 2, true, &[0]);
    assert!(matches!(rack(&mut sealed), Some(Ok(_))));
}
