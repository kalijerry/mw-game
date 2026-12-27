//! 裂变堆芯的燃料棒必须用富集铀芯块，且从原料走得到。

use mw_content::survival::{reachable_with_fluids, HOME_RAW};
use mw_items::Kind;

#[test]
fn core_fuel_rod_is_made_from_uranium_only() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let rod = items.id("fission_fuel_rod").unwrap();
    let uranium = items.id("uranium_pellet").unwrap();
    let makers = recipes.makers(rod);
    assert!(!makers.is_empty(), "燃料棒没有配方");
    for recipe in makers {
        let Kind::Process { inputs, .. } = &recipe.kind else {
            panic!("燃料棒应由机器装配：{}", recipe.id);
        };
        assert!(
            inputs.iter().any(|s| s.item == uranium),
            "{} 不含铀",
            recipe.id
        );
    }
}

#[test]
fn core_fuel_rod_is_reachable_from_raw_resources() {
    let (items, recipes) = mw_content::default_items().unwrap();
    // 尾砂是洗矿副产物，不在单产物配方表里，当外部供料。
    let raw = HOME_RAW
        .split_whitespace()
        .chain(["tailings", "ore_uranium"]);
    let (have, _) = reachable_with_fluids(&items, &recipes, raw, |_| true).unwrap();
    for key in ["yellowcake", "uranium_pellet", "fission_fuel_rod"] {
        assert!(have.contains(key), "够不到 {key}");
    }
}

/// 泡凉的乏燃料要能溶开、分出铀回到黄饼那一步，残渣固化后才能处置。
#[test]
fn spent_fuel_goes_back_into_the_uranium_line() {
    let book = mw_content::station_book().unwrap();
    let makes = |out: &str| {
        book.fluids()
            .iter()
            .find(|r| {
                r.fluids_out
                    .iter()
                    .chain(&r.items_out)
                    .any(|(k, _)| k == out)
            })
            .unwrap()
    };
    let dissolve = makes("spent_fuel_liquor");
    assert_eq!(dissolve.items_in, [("fission_rod_cooled".to_owned(), 1)]);
    let split = makes("high_level_waste");
    assert_eq!(split.fluids_in[0].0, "spent_fuel_liquor");
    assert_eq!(split.fluids_out[0].0, "uranyl_solution");
    let glass = makes("vitrified_waste");
    assert_eq!(glass.items_in[0].0, "high_level_waste");
    let dumped = |key: &str| {
        book.fluids()
            .iter()
            .any(|r| r.station == "waste_disposer_t3" && r.items_in.iter().any(|(k, _)| k == key))
    };
    assert!(dumped("vitrified_waste"));
    assert!(!dumped("high_level_waste"), "高放残渣不能绕过固化直接处置");
}
