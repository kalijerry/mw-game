//! 写在别的表的设备上的化工配方，要真能在那台机器上开出来。

mod bench;

use bench::stock::{run, Stock};
use bench::{matches, powered};

/// `device` 上有没有进料是 `inputs`、出 `key` 的配方。
fn offers(device: &str, tier: u8, inputs: &[(&str, u32)], key: &str) -> bool {
    let (shop, spot) = powered(device, tier);
    shop.recipes_at(spot)
        .iter()
        .any(|r| matches(&shop, r, inputs, key))
}

#[test]
fn borrowed_machines_run_the_chemistry_table() {
    let uranium = [("uranium_hexafluoride", 400)];
    let out = "enriched_uranium_hexafluoride";
    assert!(offers("base:centrifuge_t3", 3, &uranium, out));
    let titanium = [("crude_titanium_tetrachloride", 420)];
    let out = "titanium_tetrachloride";
    assert!(offers("base:fractionator_t3", 3, &titanium, out));
    let silicon = [("crude_trichlorosilane", 240)];
    assert!(offers(
        "base:fractionator_t3",
        3,
        &silicon,
        "trichlorosilane"
    ));
    let bauxite = [("ore_bauxite", 8), ("lye", 1), ("water", 400)];
    assert!(offers("base:mixer_t2", 2, &bauxite, "alum_liquor"));
}

/// 借设备不能把原表的配方再装一遍。
#[test]
fn borrowing_does_not_repeat_recipes() {
    for device in [
        "base:centrifuge_t2",
        "base:mixer_t2",
        "base:fractionator_t3",
    ] {
        let (shop, spot) = powered(device, 3);
        let mut ids: Vec<_> = shop.recipes_at(spot).iter().map(|r| r.id).collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all, "{device}");
    }
}

/// 不只是列得出来：投料以后真的出得来。
#[test]
fn borrowed_recipes_finish_a_batch() {
    let mut s = Stock::default();
    s.add("uranium_hexafluoride", 400);
    let gas = [("uranium_hexafluoride", 400)];
    let out = "enriched_uranium_hexafluoride";
    run(&mut s, "base:centrifuge_t3", 3, &gas, out, 1);
    assert_eq!(s.has("depleted_uranium"), 3);
    s.add("crude_trichlorosilane", 240);
    let crude = [("crude_trichlorosilane", 240)];
    run(
        &mut s,
        "base:fractionator_t3",
        3,
        &crude,
        "trichlorosilane",
        1,
    );
    s.add("ore_bauxite", 8);
    s.add("lye", 1);
    s.add("water", 400);
    let digest = [("ore_bauxite", 8), ("lye", 1), ("water", 400)];
    run(&mut s, "base:mixer_t3", 3, &digest, "alum_liquor", 1);
    assert_eq!(s.has("red_mud"), 2);
}
