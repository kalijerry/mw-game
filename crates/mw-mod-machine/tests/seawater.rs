//! 从取海水走到食盐、石膏、镁、溴和锂卤水的整链，数量照 `mw-saltworks` 手算（暂定值）。

mod bench;

use bench::stock::{run, Stock};

fn step(s: &mut Stock, device: &str, tier: u8, inputs: &[(&str, u32)], out: &str) {
    run(s, &format!("base:{device}"), tier, inputs, out, 1);
}

/// 两批海水经盐田和结晶池，拿到石膏、食盐和苦卤。
#[test]
fn two_ponds_in_a_row_turn_sea_water_into_gypsum_salt_and_bittern() {
    let mut s = Stock::default();
    for _ in 0..2 {
        s.add("seawater", 8_000);
        step(&mut s, "salt_pan", 2, &[("seawater", 8_000)], "brine");
    }
    assert_eq!((s.has("gypsum"), s.has("salt")), (2, 0));
    step(&mut s, "crystal_pan", 2, &[("brine", 4_000)], "bittern");
    assert_eq!((s.has("salt"), s.has("bittern")), (8, 400));
}

/// 同样的苦卤两种次序：先提锂多一倍锂卤水，吸附剂要酸洗才能再用。
#[test]
fn the_order_of_lithium_and_magnesium_changes_what_comes_back() {
    let mut first = Stock::default();
    first.add("bittern", 1_000);
    first.add("li_sorbent", 1);
    first.add("distilled_water", 500);
    first.add("hydrochloric_acid", 200);
    let raw = [("li_sorbent", 1), ("bittern", 1_000)];
    step(&mut first, "lithium_column", 3, &raw, "li_free_bittern");
    let wash = [("li_sorbent_fouled", 1), ("distilled_water", 500)];
    step(&mut first, "lithium_column", 3, &wash, "lithium_brine");
    assert_eq!(
        (first.has("li_sorbent"), first.has("lithium_brine")),
        (0, 500)
    );
    let acid = [("li_sorbent_spent", 1), ("hydrochloric_acid", 200)];
    step(&mut first, "chem_controller_t3", 3, &acid, "li_sorbent");
    assert_eq!(first.has("li_sorbent"), 1);

    let mut after = Stock::default();
    after.add("bittern", 1_000);
    after.add("lime_milk", 500);
    after.add("li_sorbent", 1);
    after.add("distilled_water", 250);
    let lime = [("bittern", 1_000), ("lime_milk", 500)];
    step(&mut after, "brine_reactor", 3, &lime, "demag_bittern");
    let clean = [("li_sorbent", 1), ("demag_bittern", 1_000)];
    step(&mut after, "lithium_column", 3, &clean, "spent_bittern");
    let wash = [("li_sorbent_loaded", 1), ("distilled_water", 250)];
    step(&mut after, "lithium_column", 3, &wash, "lithium_brine");
    assert_eq!(
        (after.has("li_sorbent"), after.has("lithium_brine")),
        (1, 250)
    );
}

/// 苦卤沉镁、吹溴，最后只剩尾卤；氢氧化镁和溴接着做成现有的氯化镁和阻燃剂。
#[test]
fn bittern_ends_as_magnesium_chloride_retardant_and_a_tail() {
    let mut s = Stock::default();
    s.add("bittern", 1_000);
    s.add("lime_milk", 500);
    s.add("chlorine", 500);
    s.add("hydrochloric_acid", 500);
    s.add("alumina", 1);
    let lime = [("bittern", 1_000), ("lime_milk", 500)];
    step(&mut s, "brine_reactor", 3, &lime, "demag_bittern");
    let strip = [("demag_bittern", 1_000), ("chlorine", 100)];
    step(&mut s, "bromine_stripper", 3, &strip, "bromine");
    assert_eq!((s.has("tail_brine"), s.has("bromine")), (1_000, 100));
    let acid = [("magnesium_hydroxide", 2), ("hydrochloric_acid", 500)];
    step(&mut s, "chem_controller_t3", 3, &acid, "magnesium_chloride");
    assert_eq!(s.has("magnesium_chloride"), 2);
    s.add("bromine", 400);
    let retardant = [("alumina", 1), ("bromine", 500)];
    step(
        &mut s,
        "chem_controller_t3",
        3,
        &retardant,
        "bromine_retardant",
    );
}

/// 膜装置出软水和双倍浓度的浓水，浓水直接进盐田，省一半蒸发时间。
#[test]
fn a_membrane_rack_sends_its_reject_to_the_pans() {
    let mut s = Stock::default();
    s.add("seawater", 8_000);
    s.add("ro_cartridge", 1);
    let feed = [("ro_cartridge", 1), ("seawater", 8_000)];
    step(&mut s, "ro_unit", 3, &feed, "soft_water");
    assert_eq!((s.has("soft_water"), s.has("waste_water")), (3_600, 400));
    let reject = [("sea_concentrate", 4_000)];
    step(&mut s, "salt_pan", 2, &reject, "brine");
    assert_eq!((s.has("gypsum"), s.has("brine")), (1, 2_000));
}

/// 锂卤水用纯碱沉成现有的锂盐，接上电芯。
#[test]
fn lithium_brine_settles_into_the_salt_cells_already_use() {
    let mut s = Stock::default();
    s.add("lithium_brine", 500);
    s.add("soda_ash", 1);
    let feed = [("soda_ash", 1), ("lithium_brine", 500)];
    step(&mut s, "chem_controller_t3", 3, &feed, "lithium_salt");
    assert_eq!(s.has("lithium_salt"), 2);
}
