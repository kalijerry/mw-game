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

#[test]
fn filters_light_when_powered_and_stop_on_outage() {
    let (mut hall, _, _) = print_hall::raise("chip_shop");
    let t3 = print_hall::cells("chip_shop", "plant_filter_t3");
    let yellow = print_hall::cells("chip_shop", "plant_filter_yellow");
    let sources = print_hall::cells("chip_shop", "port_energy_");
    assert!(!t3.is_empty() && !yellow.is_empty());
    run(&mut hall, 100);
    let is_block = |hall: &Hall, at: BlockPos, name: &str| {
        hall.world.block(at) == hall.reg.lookup(&format!("base:{name}"))
    };
    assert!(t3
        .iter()
        .all(|&p| is_block(&hall, p, "plant_filter_t3_lit")));
    assert!(yellow
        .iter()
        .all(|&p| is_block(&hall, p, "plant_filter_yellow_lit")));
    // 蓝图核对时，运转态的过滤单元仍视为已就位。
    let print = mw_factory_host::HALL_PRINTS
        .iter()
        .find(|p| p.id == "chip_shop")
        .unwrap();
    let look = |p| hall.world.block(p);
    assert_eq!(
        print
            .plan(&hall.reg, TERMINAL, 0, look)
            .unwrap()
            .gaps()
            .count(),
        0
    );
    // 断开所有电源，过滤单元切回停机外观。
    for p in &sources {
        hall.world
            .set_block_with(p.offset([2, 0, 0]), AIR, &hall.reg);
    }
    run(&mut hall, 1_000);
    run(&mut hall, 100);
    assert!(t3.iter().all(|&p| is_block(&hall, p, "plant_filter_t3")));
    assert!(yellow
        .iter()
        .all(|&p| is_block(&hall, p, "plant_filter_yellow")));
    // 恢复电源后重新点亮。
    for p in &sources {
        hall.put(p.offset([2, 0, 0]), "creative_source");
    }
    run(&mut hall, 1_000);
    run(&mut hall, 100);
    assert!(t3
        .iter()
        .all(|&p| is_block(&hall, p, "plant_filter_t3_lit")));
    assert!(yellow
        .iter()
        .all(|&p| is_block(&hall, p, "plant_filter_yellow_lit")));
}

#[test]
fn chip_fab_print_forms_cleans_and_lights_filters() {
    let (mut hall, _, _) = print_hall::raise("chip_fab");
    let filters = print_hall::cells("chip_fab", "plant_filter_t3");
    assert!(!filters.is_empty());
    run(&mut hall, SETTLE_MS);
    run(&mut hall, 100);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed, "{view:?}");
    assert!(view.missing.is_empty(), "{view:?}");
    assert!(view.cleanliness >= 90, "{view:?}");
    let lit = hall.reg.lookup("base:plant_filter_t3_lit").unwrap();
    assert!(filters.iter().all(|&p| hall.world.block(p) == Some(lit)));
}
