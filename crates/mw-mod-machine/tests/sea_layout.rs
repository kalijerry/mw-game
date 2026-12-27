//! 取水口和排水口的摆法：排水口挨得太近抽不到海水，隔开或拆掉就恢复。

mod kit;
use kit::out_tank;
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::register_machine_blocks;
use mw_mod_machine::Workshop;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const INTAKE: BlockPos = BlockPos::new(2, 1, 1);

fn works(outfall_x: Option<i64>, water_y: i64) -> (Registry, World, Workshop) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    if reg.lookup("base:water").is_none() {
        reg.register(BlockDef::solid("base:water", 0)).unwrap();
    }
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, water_y, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    let at = |name: &str| reg.lookup(name).expect(name);
    world.set_block(BlockPos::new(0, water_y, 1), at("base:solar_panel_t3"));
    world.set_block(BlockPos::new(1, water_y, 1), at("base:cable_t3"));
    world.set_block(BlockPos::new(1, water_y, 2), at("base:solar_panel_t3"));
    world.set_block(BlockPos::new(2, water_y, 1), at("base:sea_intake"));
    world.set_block(BlockPos::new(2, water_y, 2), at("base:water"));
    if let Some(x) = outfall_x {
        world.set_block(BlockPos::new(x, water_y, 1), at("base:sea_outfall"));
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    (reg, world, shop)
}

/// 跑到 `until_ms`，返回取水口出水罐里的毫升数。
fn drawn(shop: &mut Workshop, water_y: i64, until_ms: u64) -> u32 {
    shop.advance(until_ms).unwrap();
    let at = BlockPos::new(INTAKE.x, water_y, INTAKE.z);
    out_tank(shop, at, 0).map_or(0, |(_, ml)| ml)
}

#[test]
fn an_outfall_nine_blocks_off_leaves_the_intake_drawing_and_a_close_one_stops_it() {
    let (_, _, mut apart) = works(Some(INTAKE.x + 9), 1);
    assert!(drawn(&mut apart, 1, 220_000) >= 8_000);
    let (_, mut world, mut close) = works(Some(INTAKE.x + 4), 1);
    assert_eq!(drawn(&mut close, 1, 220_000), 0);

    world.set_block(BlockPos::new(INTAKE.x + 4, 1, 1), AIR);
    let events = world.drain_events();
    close.factory.on_events(&world, &events);
    assert!(
        drawn(&mut close, 1, 240_000) >= 8_000,
        "拆掉排水口后应能取水"
    );
}

#[test]
fn water_above_sea_level_is_not_sea() {
    let (_, _, mut pond) = works(None, 70);
    assert_eq!(drawn(&mut pond, 70, 220_000), 0);
}
