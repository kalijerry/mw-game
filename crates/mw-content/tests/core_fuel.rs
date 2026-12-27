//! 裂变堆芯的燃料棒必须含铀，且从原料走得到。

use mw_content::survival::{reachable_from, RAW};
use mw_items::Kind;

#[test]
fn core_fuel_rod_is_made_from_uranium_only() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let rod = items.id("fission_fuel_rod").unwrap();
    let uranium = items.id("rod_uranium").unwrap();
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
    let raw = RAW.split_whitespace().chain(["tailings"]);
    let have = reachable_from(&items, &recipes, raw, |_| true).unwrap();
    assert!(have.contains("rod_uranium") && have.contains("fission_fuel_rod"));
}
