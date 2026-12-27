//! 不锈钢链：从铬矿、镍矿走到不锈钢板，每一步都有工位接，不再有一步合金。

use mw_content::default_items;
/// 测试读内置的壳化工表原文。
const SHELL_CHEM_JSON: &str = include_str!("../data/shell_chem.json");

#[test]
fn stainless_plate_is_only_reached_through_every_step() {
    let (items, recipes) = default_items().unwrap();
    for (id, output) in [
        ("shardm_ferrochrome", "ferrochrome"),
        ("shardm_ferronickel", "ferronickel"),
        ("shardm_stainless_strip", "stainless_strip"),
        ("shardm_anneal_strip", "annealed_strip"),
        ("shardm_heating_element", "heating_element"),
        ("shardm_slag_chromium", "powder_chromium"),
    ] {
        let recipe = recipes.get(id).expect(id);
        assert_eq!(items.get(recipe.output.item).key, output);
    }
    for gone in ["shardm_alloy_stainless", "shardm_plate_stainless_183"] {
        assert!(recipes.get(gone).is_none(), "{gone}");
    }
    // 熔炼、脱碳、酸洗是流体配方，按键名接起来。
    let chem: serde_json::Value = serde_json::from_str(SHELL_CHEM_JSON).unwrap();
    let find = |key: &str| {
        chem["fluid_recipes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .unwrap_or_else(|| panic!("{key}"))
    };
    let melt = find("melt_crude_stainless");
    let decarb = find("decarb_stainless");
    assert_eq!(melt["outputs"][0][0], decarb["inputs"][0][0]);
    assert_eq!(decarb["item_outputs"][0][0], "refining_slag");
    assert_eq!(find("pickle_stainless")["items"][0][0], "annealed_strip");
}
