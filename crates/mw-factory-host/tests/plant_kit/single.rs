//! 只有某一座厂才有的验收。

use super::cases::{Case, ALUM};
use super::works::Works;
use crate::print_hall::cells;
use mw_mod_plant::Stall;
use mw_world::AIR;

/// 四份料：64 铝土出 32 氧化铝，电解 8 批，铸 32 锭。
const RUSH: Case = Case {
    goods: &[("ore_bauxite", 64), ("lye", 8), ("coke", 8)],
    fluids: &[("water", 3_200)],
    made: ("ingot_aluminum", 32),
    ms: 300_000,
    ..ALUM
};

/// 四台电解槽满载要 1200，掐掉一路电以后供不上全厂。先开的批次先做完，后开的停着等，
/// 一批都不报废：慢一些，铝锭一锭不少。
#[test]
fn pots_wait_their_turn_when_power_runs_short() {
    let mut works = Works::open(&RUSH);
    let port = cells(RUSH.print, "port_energy")[1];
    works.hall.world.set_block(port.offset([1, 0, 0]), AIR);
    works.feed();
    let mut crowded = 0;
    for _ in 0..RUSH.ms / 1_000 {
        works.run(1_000);
        let view = works.view();
        assert_eq!(view.stall, Some(Stall::Power), "{view:?}");
        crowded += u32::from(view.busy >= 4);
    }
    assert!(crowded > 0, "得真有四批挤着用电");
    assert_eq!(works.view().busy, 0);
    assert_eq!(works.made(), RUSH.made.1);
}
