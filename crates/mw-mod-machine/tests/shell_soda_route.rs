//! 氨碱法：盐水加氨和石灰石出纯碱与母液，母液加生石灰要回氨。
//! 期望值由规则独立推导（数值暂定）：1000 毫升盐水、500 毫升氨、1 块石灰石出 2 份纯碱和 1000 毫升母液；
//! 母液加 1 份生石灰出 450 毫升氨。

mod kit;
use kit::{fill, out_tank, pick, place};
use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::BlockPos;

fn run(item: &str, fluids: &[(&str, u32)], want: &str) -> (Workshop, BlockPos) {
    let (mut shop, spot) = place("base:chem_controller_t3");
    let id = shop.items().id(item).unwrap().0;
    shop.with_machine(spot, |m| ItemIo::insert(m, id, 1))
        .unwrap();
    for (tank, (fluid, ml)) in fluids.iter().enumerate() {
        fill(&mut shop, spot, tank, fluid, *ml);
    }
    pick(&mut shop, spot, item, want);
    shop.advance(9_000).unwrap();
    (shop, spot)
}

#[test]
fn brine_becomes_soda_ash_and_the_liquor_gives_ammonia_back() {
    let (shop, spot) = run(
        "limestone",
        &[("brine", 1000), ("ammonia", 500)],
        "soda_ash",
    );
    assert_eq!(
        out_tank(&shop, spot, 0),
        Some(("ammonium_liquor".into(), 1000))
    );
    let ash = shop.items().id("soda_ash").unwrap().0;
    let got = shop.read_machine(spot, |m| m.output.count(ash)).unwrap();
    assert_eq!(got, 2);

    let (shop, spot) = run("quicklime", &[("ammonium_liquor", 1000)], "ammonia");
    assert_eq!(out_tank(&shop, spot, 0), Some(("ammonia".into(), 450)));
}
