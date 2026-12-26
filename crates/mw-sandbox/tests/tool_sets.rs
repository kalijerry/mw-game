//! 手工具成套：每种材质的镐、斧、铲、剑、锄以及木盾都登记了，而且都有配方。

/// 走合成台的工具材质；青铜工具走砂床浇铸，不在此列。
const MATERIALS: [&str; 4] = ["wooden", "stone", "copper", "iron"];

#[test]
fn every_material_has_a_craftable_tool_set() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut missing = Vec::new();
    for material in MATERIALS {
        for tool in ["pick", "axe", "shovel", "sword", "hoe"] {
            let key = format!("{material}_{tool}");
            if items.id(&key).is_none_or(|i| recipes.makers(i).is_empty()) {
                missing.push(key);
            }
        }
    }
    if items
        .id("shield_wood")
        .is_none_or(|i| recipes.makers(i).is_empty())
    {
        missing.push("shield_wood".to_owned());
    }
    assert!(missing.is_empty(), "缺物品或配方：{missing:?}");
}
