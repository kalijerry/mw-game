//! 洁净室的压差指示灯和风淋门：净化中亮红灯，达标转绿，漏了又红；风淋门开着不掉洁净度。

mod hall_kit;
mod print_hall;

use hall_kit::Hall;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);
/// 芯片车间图纸上的指示灯、风淋门下半扇，相对终端。
const GAUGE: BlockPos = BlockPos::new(-2, 81, 11);
const SHOWER: BlockPos = BlockPos::new(-2, 80, 9);
/// 净化够久了，洁净度不再往上走。
const SETTLE_MS: u64 = 900_000;

/// 推进一段，把指示灯该换的外观落到世界里。
fn run(hall: &mut Hall, ms: u64) {
    hall.run(ms);
    for (at, block) in hall.state.take_block_edits(&hall.world) {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    hall.flush();
}

fn shows(hall: &Hall, name: &str) -> bool {
    hall.world.block(GAUGE) == hall.reg.lookup(&format!("base:{name}"))
}

fn clean(hall: &Hall) -> u8 {
    hall.state.plant_view(TERMINAL).unwrap().cleanliness
}

#[test]
fn the_gauge_goes_red_then_green_and_red_again_on_a_leak() {
    let (mut hall, _, _) = print_hall::raise("chip_shop");
    run(&mut hall, 100);
    assert!(clean(&hall) < 90, "一上来就干净了，看不出红灯");
    assert!(shows(&hall, "plant_gauge_ready"));
    run(&mut hall, SETTLE_MS);
    run(&mut hall, 100);
    assert!(clean(&hall) >= 90, "{}", clean(&hall));
    assert!(shows(&hall, "plant_gauge_lit"));
    // 北墙拆掉一格，漏了。
    let hole = TERMINAL.offset([8, 0, -1]);
    let wall = hall.world.block(hole).unwrap();
    hall.world.set_block_with(hole, AIR, &hall.reg);
    run(&mut hall, 5_000);
    run(&mut hall, 100);
    assert!(shows(&hall, "plant_gauge_ready"));
    hall.world.set_block_with(hole, wall, &hall.reg);
    run(&mut hall, SETTLE_MS);
    run(&mut hall, 100);
    assert!(shows(&hall, "plant_gauge_lit"));
}

#[test]
fn only_a_plain_door_left_open_lets_dust_in() {
    let settle = |door: &str| {
        let (mut hall, _, _) = print_hall::raise("chip_shop");
        hall.put(SHOWER, door);
        run(&mut hall, SETTLE_MS);
        clean(&hall)
    };
    let shut = settle("air_shower");
    assert_eq!(settle("air_shower_open"), shut);
    assert!(settle("cleanroom_door_open") < shut);
}
