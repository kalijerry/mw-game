//! 增材车间：从锭和海绵钛走到叶片和补件；筛粉工位离雾化塔太近会停。

mod hall_kit;
mod works_kit;

use mw_mod_plant::Stall;
use works_kit::{raise, Works, TERMINAL};

/// 热的在西头，敞开处理粉的在东头，中间隔着打印机。
const HOT: [&str; 9] = [
    "am_atomizer_ti",
    "plant_control",
    "plant_power",
    "plant_furnace",
    "plant_pump",
    "am_atomizer_ni",
    "plant_control",
    "am_hip_blade",
    "plant_cooler",
];
const PRINTERS: [&str; 7] = [
    "plant_power",
    "am_print_blade",
    "plant_control",
    "am_scan_blade",
    "am_print_gear",
    "plant_power",
    "plant_control",
];
const SIEVES: [&str; 5] = [
    "am_sieve_ni",
    "am_inert_station",
    "plant_control",
    "am_sieve_ti",
    "plant_power",
];

/// 料给够三个叶片打印批次：没调参时一批出 3 件坯，热等静压炉一炉要 8 件。
fn shop(row: &[&str]) -> Works {
    let items = [("superalloy_ingot", 48), ("titanium_sponge", 8)];
    let fluids = [("argon", 6_000), ("argon", 6_000), ("nitrogen", 6_000)];
    raise("plant_terminal_additive", row, &items, &fluids, 0, ("", 0))
}

/// 48 锭雾化筛分得镍细粉 18，打三批得 9 件叶片坯（每批 4×7/8 取整为 3），压实扫描一炉是
/// 8 片燃机叶片；8 份海绵钛筛出的粗粉打一批钛齿轮，出 3 个。
#[test]
fn ingots_become_blades_and_spare_gears() {
    let row: Vec<&str> = [&HOT[..], &PRINTERS, &SIEVES].concat();
    let mut works = shop(&row);
    works.hall.run(600_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("turbine_blade"), 8, "{view:?}");
    assert_eq!(works.made("gear_titanium"), 3, "{view:?}");
}

/// 镍粉筛挪到雾化塔旁边：停着并报原因，叶片出不来，钛那条照做。
#[test]
fn a_sieve_beside_the_atomiser_stops() {
    let mut row: Vec<&str> = [&HOT[..], &PRINTERS, &SIEVES[1..]].concat();
    row.insert(5, "am_sieve_ni");
    let mut works = shop(&row);
    works.hall.run(600_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert_eq!(view.stall, Some(Stall::Spark), "{view:?}");
    assert_eq!(works.made("turbine_blade"), 0);
    assert_eq!(works.made("gear_titanium"), 3, "{view:?}");
}
