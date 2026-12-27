//! 陶瓷车间：硅粉走到陶瓷轴承；球磨挨着窑炉会停。

mod hall_kit;
mod works_kit;

use mw_mod_plant::Stall;
use works_kit::{raise, Works, TERMINAL};

/// 排胶和烧结排成一条线。
const HOT: [&str; 6] = [
    "cer_nitrider",
    "plant_control",
    "plant_power",
    "plant_furnace",
    "cer_debind_ball",
    "cer_sinter_gas",
];
const PRESS: [&str; 3] = ["cer_press_iso", "plant_pump", "plant_control"];
const GRIND: [&str; 3] = ["cer_grind_ball", "plant_power", "plant_control"];
const POWDER: [&str; 4] = [
    "cer_mill_sin",
    "cer_dust_hood",
    "plant_control",
    "plant_power",
];

fn shop(row: &[&str]) -> Works {
    let items = [("powder_silicon", 16), ("resin", 2), ("diamond_grit", 4)];
    let fluids = [("nitrogen", 6_000)];
    raise("plant_terminal_ceramic", row, &items, &fluids, 1, ("", 0))
}

/// 16 份硅粉氮化、造粒、压出 16 个球坯，排胶不少，气氛烧结出 14 个毛坯（2 个变形作废），
/// 8 个毛坯磨出 4 套轴承；剩下 6 个不够一批。
#[test]
fn silicon_powder_becomes_bearings() {
    let row: Vec<&str> = [&POWDER[..], &PRESS, &HOT, &GRIND].concat();
    let mut works = shop(&row);
    works.hall.run(900_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("cer_bearing"), 4, "{view:?}");
}

/// 同样的设备，球磨挪到氮化炉旁就停。
#[test]
fn a_mill_beside_the_furnace_stops() {
    let row: Vec<&str> = [&PRESS[..], &HOT, &POWDER, &GRIND].concat();
    let mut works = shop(&row);
    works.hall.run(600_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert_eq!(view.stall, Some(Stall::Spark), "{view:?}");
    assert_eq!(works.made("cer_bearing"), 0, "{view:?}");
}
