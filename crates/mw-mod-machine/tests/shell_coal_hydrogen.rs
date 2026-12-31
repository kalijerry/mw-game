//! 煤制氢：化工控制器上造气、变换、脱碳三步接力，前一步的出料就是后一步的进料。
//! 期望值由规则独立推导（数值暂定）：1 份焦炭加 1000 毫升水和 500 毫升氧出 3000 毫升气化气；
//! 气化气加 1000 毫升水变换成 4000 毫升变换气；变换气经 1 块碱脱碳得 3000 毫升氢和 1 份纯碱。

mod kit;
use kit::{fill, out_tank, pick, place};
use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::BlockPos;

/// 放一台三档化工控制器，按给定的料开一批，返回车间和位置。
fn run(item: Option<&str>, fluids: &[(&str, u32)], want: &str) -> (Workshop, BlockPos) {
    let (mut shop, spot) = place("base:chem_controller_t3");
    if let Some(key) = item {
        let id = shop.items().id(key).unwrap().0;
        shop.with_machine(spot, |m| ItemIo::insert(m, id, 1))
            .unwrap();
    }
    for (tank, (fluid, ml)) in fluids.iter().enumerate() {
        fill(&mut shop, spot, tank, fluid, *ml);
    }
    pick(&mut shop, spot, fluids[0].0, want);
    shop.advance(9_000).unwrap();
    (shop, spot)
}

#[test]
fn coke_becomes_hydrogen_and_soda_ash_in_three_steps() {
    let (shop, spot) = run(Some("coke"), &[("water", 1000), ("oxygen", 500)], "syngas");
    assert_eq!(out_tank(&shop, spot, 0), Some(("syngas".into(), 3000)));

    let (shop, spot) = run(None, &[("syngas", 3000), ("water", 1000)], "shifted_gas");
    assert_eq!(out_tank(&shop, spot, 0), Some(("shifted_gas".into(), 4000)));

    let (shop, spot) = run(Some("lye"), &[("shifted_gas", 4000)], "hydrogen");
    assert_eq!(out_tank(&shop, spot, 0), Some(("hydrogen".into(), 3000)));
    let ash = shop.items().id("soda_ash").unwrap().0;
    let got = shop.read_machine(spot, |m| m.output.count(ash)).unwrap();
    assert_eq!(got, 1);
}

#[test]
fn scrubbing_waits_without_lye() {
    let (shop, spot) = run(None, &[("shifted_gas", 4000)], "hydrogen");
    assert_eq!(out_tank(&shop, spot, 0), None);
}
