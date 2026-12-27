//! 单晶叶片要走整条线：母合金、重熔、蜡模、型壳、定向凝固、涂层，最后装成叶轮。

const CHAIN: [&str; 8] = [
    "nickel_master_alloy",
    "superalloy_ingot",
    "wax_pattern",
    "ceramic_shell",
    "cast_blade",
    "gating_scrap",
    "turbine_blade",
    "turbine_rotor_superalloy",
];

#[test]
fn the_blade_line_is_reachable_and_needs_tungsten() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let reach = |skip: &str| {
        // 树脂在世界里用刮刀采，钢板出自钢铁厂，成品芯片出自封装厂（造钨还原炉要五档控制板），
        // 这份配方表里都没有来源。
        let raw = mw_content::survival::RAW
            .split_whitespace()
            .chain(mw_content::survival::PLANT_CHIPS.split_whitespace())
            .chain(["resin", "plate_steel"]);
        mw_content::survival::reachable_from(&items, &recipes, raw.filter(|k| *k != skip), |_| true)
            .unwrap()
    };
    let (all, no_tungsten) = (reach(""), reach("ore_tungsten"));
    for k in CHAIN {
        assert!(all.contains(k), "{k} 做不出来");
        // 蜡模和型壳只用树脂和氧化铝，其余各步都离不开钨。
        let mould = ["wax_pattern", "ceramic_shell"].contains(&k);
        assert_eq!(no_tungsten.contains(k), mould, "{k} 对钨的依赖不对");
    }
}

/// 涂层按铸造厂档位出良率：标称件数要够分档，废料能回炉。
#[test]
fn blade_coating_is_graded_and_its_scrap_goes_back_in() {
    let rule = mw_content::precision::GRADED
        .iter()
        .find(|g| g.product == "turbine_blade")
        .expect("涂层叶片登记了良率");
    assert_eq!((rule.full_tier, rule.scrap), (6, "gating_scrap"));
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/shell_chem.json")).unwrap();
    let recipes = data["fluid_recipes"].as_array().unwrap();
    let coat = recipes.iter().find(|r| r["key"] == "coat_blade").unwrap();
    assert_eq!(coat["item_outputs"][0][1], 8);
    // 五档铸造厂就能开工，少出的一件才有意义。
    assert_eq!(coat["min_tier"], 5);
    assert!(recipes.iter().any(|r| r["items"][0][0] == rule.scrap));
}
